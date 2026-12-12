//! Prompt construction from a framework pack.
//!
//! Ported from `Sources/LiveLinguistKit/Simplification/PromptBuilder.swift`.
//! The fast-path is byte-compatible with the Python training renderer; the
//! golden tests pin both the lean and few-shot prompts.

use crate::pack::FrameworkPack;
use crate::validation::Violation;

/// Qwen3's soft switch that the model card puts at the end of the system
/// prompt (`docs/qa/2026-11-23-easylanguage-prompt-contract.md`).
pub const NO_THINK_SWITCH: &str = " /no_think";

/// The pre-filled empty think block that opens the assistant turn.
pub const EMPTY_THINK_BLOCK: &str = "<think>\n\n</think>\n\n";

/// Renders the exact prompt contract of the Qwen3 EasyLanguage GGUF.
/// No few-shot examples, no previous segments.
///
/// Template copied from the model card at revision
/// `658db5ad6a05e3f549990b10e8d8c59a78866695`; `{SYSTEM_PROMPT}` is the
/// pack's `systemPrompt` unchanged plus [`NO_THINK_SWITCH`].
pub fn render_easylanguage_prompt(pack: &FrameworkPack, sentence: &str) -> String {
    format!(
        "<|im_start|>system\n{system}{switch}<|im_end|>\n\
         <|im_start|>user\nOriginal: {sentence}\nRewritten:<|im_end|>\n\
         <|im_start|>assistant\n{think}",
        system = pack.system_prompt,
        switch = NO_THINK_SWITCH,
        think = EMPTY_THINK_BLOCK,
    )
}

/// Experimental A-only variant: one previous sentence as context.
///
/// **Not the shipped contract.** The fine-tune was trained on the bare
/// `Original:/Rewritten:` turn and the model card warns that prior segments
/// are out of distribution (`docs/qa/2026-11-23-easylanguage-prompt-contract.md`).
/// This renderer exists for the context A/B probe; the sentence to rewrite
/// stays last, adjacent to `Rewritten:`.
pub fn render_easylanguage_prompt_with_previous(
    pack: &FrameworkPack,
    previous: &str,
    sentence: &str,
) -> String {
    format!(
        "<|im_start|>system\n{system}{switch}<|im_end|>\n\
         <|im_start|>user\nPrevious: {previous}\nOriginal: {sentence}\nRewritten:<|im_end|>\n\
         <|im_start|>assistant\n{think}",
        system = pack.system_prompt,
        switch = NO_THINK_SWITCH,
        previous = previous.trim(),
        sentence = sentence,
        think = EMPTY_THINK_BLOCK,
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimplificationRequest {
    pub system_prompt: String,
    pub user_prompt: String,
    pub sentence: String,
}

#[derive(Debug, Clone)]
pub struct PromptBuilder {
    pack: FrameworkPack,
}

impl PromptBuilder {
    pub fn new(pack: &FrameworkPack) -> Self {
        Self { pack: pack.clone() }
    }

    pub fn pack(&self) -> &FrameworkPack {
        &self.pack
    }

    pub fn make_request(
        &self,
        sentence: &str,
        previous_segments: &[String],
    ) -> SimplificationRequest {
        SimplificationRequest {
            system_prompt: self.pack.system_prompt.clone(),
            user_prompt: self.body(sentence, previous_segments),
            sentence: sentence.to_string(),
        }
    }

    /// The one constrained retry, naming the violations (PRD §5.6 step 3).
    pub fn make_retry_request(
        &self,
        sentence: &str,
        previous_segments: &[String],
        failed_output: &str,
        violations: &[Violation],
    ) -> SimplificationRequest {
        let named = violations
            .iter()
            .map(|violation| violation.detail.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        let retry_instruction = self
            .pack
            .retry_prompt_template
            .replace("{violations}", &named);
        let user_prompt = format!(
            "{}\n\nYour previous attempt was:\n{}\n\n{}",
            self.body(sentence, previous_segments),
            failed_output,
            retry_instruction
        );
        SimplificationRequest {
            system_prompt: self.pack.system_prompt.clone(),
            user_prompt,
            sentence: sentence.to_string(),
        }
    }

    fn body(&self, sentence: &str, previous_segments: &[String]) -> String {
        // A fine-tuned pack has no few-shots: render the trained, example-free
        // prompt, and never inject a rolling-context block it never saw.
        if self.pack.few_shots.is_empty() {
            return format!("Original: {sentence}\nRewritten:");
        }

        let mut sections = vec!["Examples:".to_string()];
        for shot in &self.pack.few_shots {
            sections.push(format!(
                "Original: {}\nRewritten: {}",
                shot.source, shot.simplified
            ));
        }
        let context = previous_segments
            .iter()
            .rev()
            .take(2)
            .rev()
            .cloned()
            .collect::<Vec<_>>();
        if !context.is_empty() {
            sections.push(format!(
                "Earlier in the conversation (context only, do not rewrite):\n{}",
                context
                    .iter()
                    .map(|segment| format!("- {segment}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            ));
        }
        sections.push(format!("Original: {sentence}\nRewritten:"));
        sections.join("\n\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Framework;
    use crate::pack::{FewShot, Thresholds};

    fn pack(few_shots: Vec<FewShot>) -> FrameworkPack {
        FrameworkPack {
            framework: Framework::LeichteSprache,
            language: "de".to_string(),
            display_name: "Test".to_string(),
            system_prompt: "SYS".to_string(),
            retry_prompt_template: "{violations}".to_string(),
            thresholds: Thresholds {
                max_words_hard: 12,
                max_words_soft: 10,
            },
            few_shots,
            base_lang: None,
            stopwords: None,
            length_unit: None,
        }
    }

    #[test]
    fn lean_render_matches_golden() {
        let builder = PromptBuilder::new(&pack(vec![]));
        let request = builder.make_request("Dies ist ein Test.", &[]);
        assert_eq!(
            request.user_prompt,
            "Original: Dies ist ein Test.\nRewritten:"
        );
    }

    #[test]
    fn previous_render_keeps_the_sentence_last() {
        let builder = PromptBuilder::new(&pack(vec![]));
        let rendered = super::render_easylanguage_prompt_with_previous(
            builder.pack(),
            "The river rose.",
            "The bank was under water.",
        );
        assert!(rendered.contains(
            "Previous: The river rose.\nOriginal: The bank was under water.\nRewritten:"
        ));
        assert!(rendered.ends_with(EMPTY_THINK_BLOCK));
    }

    #[test]
    fn lean_render_ignores_rolling_context() {
        let builder = PromptBuilder::new(&pack(vec![]));
        let request = builder.make_request(
            "Dies ist ein Test.",
            &[
                "Vorheriger Satz eins.".to_string(),
                "Vorheriger Satz zwei.".to_string(),
            ],
        );
        assert_eq!(
            request.user_prompt,
            "Original: Dies ist ein Test.\nRewritten:"
        );
        assert!(!request.user_prompt.contains("Vorheriger Satz"));
        assert!(!request.user_prompt.contains("Earlier in the conversation"));
    }

    #[test]
    fn few_shot_render_matches_golden() {
        let builder = PromptBuilder::new(&pack(vec![FewShot {
            source: "A".to_string(),
            simplified: "B".to_string(),
        }]));
        let request = builder.make_request("C", &[]);
        assert_eq!(
            request.user_prompt,
            "Examples:\n\nOriginal: A\nRewritten: B\n\nOriginal: C\nRewritten:"
        );
    }

    #[test]
    fn context_is_limited_to_last_two_segments() {
        let builder = PromptBuilder::new(&pack(vec![FewShot {
            source: "A".to_string(),
            simplified: "B".to_string(),
        }]));
        let request = builder.make_request(
            "Phrase actuelle.",
            &[
                "Une.".to_string(),
                "Deux.".to_string(),
                "Trois.".to_string(),
                "Quatre.".to_string(),
            ],
        );
        assert!(!request.user_prompt.contains("Une."));
        assert!(!request.user_prompt.contains("Deux."));
        assert!(request.user_prompt.contains("Trois."));
        assert!(request.user_prompt.contains("Quatre."));
    }

    #[test]
    fn retry_request_names_violations() {
        let builder = PromptBuilder::new(&pack(vec![]));
        let violation = Violation::hard("sentence_length", "18 words (max 15)");
        let request = builder.make_retry_request(
            "Une phrase beaucoup trop longue.",
            &[],
            "sortie ratée",
            &[violation],
        );
        assert!(request.user_prompt.contains("18 words (max 15)"));
        assert!(request
            .user_prompt
            .contains("Une phrase beaucoup trop longue."));
        assert!(request.user_prompt.contains("sortie ratée"));
    }

    #[test]
    fn real_falc_pack_includes_few_shots_and_context() {
        let pack = FrameworkPack::load_framework(Framework::Falc).unwrap();
        let builder = PromptBuilder::new(&pack);
        let request = builder.make_request(
            "Il faudrait qu'on se voie prochainement.",
            &[
                "On a parlé du projet.".to_string(),
                "C'était intéressant.".to_string(),
            ],
        );
        assert_eq!(request.system_prompt, pack.system_prompt);
        assert!(request
            .user_prompt
            .contains(pack.few_shots[0].source.as_str()));
        assert!(request.user_prompt.contains("On a parlé du projet."));
    }
}

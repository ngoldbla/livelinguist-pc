//! A/B probe: lean prompt vs one previous sentence as context (A-only).
//!
//! Usage: `context_probe <gguf> <locale> <cases.json> [--threads N] [--json-out PATH]`
//!
//! Prints each arm's output and the guardrail metrics to the terminal. This is
//! a local experiment, not part of the shipped pipeline: the renderer it uses
//! is explicitly out of the fine-tune's trained contract.

use ll_core::fidelity::content_tokens;
use ll_core::language::Language;
use ll_core::pack::FrameworkPack;
use ll_core::text_analysis::tokens;
use ll_core::validation::{Severity, ValidatorSuite};
use ll_llm::llama::LlamaBackend;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, Deserialize)]
struct Case {
    id: String,
    previous: String,
    sentence: String,
    #[serde(default)]
    expect: String,
    #[serde(default)]
    include: Vec<String>,
    #[serde(default)]
    exclude: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Cases {
    cases: Vec<Case>,
}

#[derive(Debug, Clone, Serialize)]
struct Arm {
    text: String,
    words: usize,
    lines: usize,
    b_kept: f64,
    copied_4grams: usize,
    prev_only_content: Vec<String>,
    numbers_from_prev: Vec<String>,
    hard: usize,
    soft: usize,
    resolved: bool,
    leaked: bool,
    prompt_tokens: usize,
    ttft_ms: f64,
    total_ms: f64,
}

#[derive(Debug, Serialize)]
struct Row {
    id: String,
    expect: String,
    baseline: Arm,
    context: Arm,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let threads = flag_value(&args, "--threads")
        .and_then(|value| value.parse().ok())
        .unwrap_or(3);
    let json_out = flag_value(&args, "--json-out").map(PathBuf::from);
    let positional = positional_args(&args);
    if positional.len() < 3 {
        eprintln!(
            "usage: context_probe <gguf> <locale> <cases.json> [--threads N] [--json-out PATH]"
        );
        std::process::exit(64);
    }
    let language = Language::from_locale(positional[1]).unwrap_or_else(|| {
        eprintln!("unknown locale");
        std::process::exit(64);
    });
    let pack = FrameworkPack::for_language(language).expect("pack");
    let lean = pack.lean_variant();
    let suite = ValidatorSuite::new(&lean);
    let base = lean.base_code();
    let raw = std::fs::read_to_string(positional[2]).unwrap_or_else(|error| {
        eprintln!("cases: {error}");
        std::process::exit(2);
    });
    let cases: Cases = serde_json::from_str(&raw).unwrap_or_else(|error| {
        eprintln!("cases json: {error}");
        std::process::exit(2);
    });

    let started = Instant::now();
    let mut backend = LlamaBackend::load(std::path::Path::new(positional[0]), threads)
        .unwrap_or_else(|error| {
            eprintln!("error: {}", error.message);
            std::process::exit(2);
        })
        .with_pack(&pack);
    eprintln!(
        "loaded in {:.0} ms, threads={threads}, cases={}",
        started.elapsed().as_secs_f64() * 1000.0,
        cases.cases.len()
    );

    let mut rows = Vec::new();
    for case in &cases.cases {
        let (baseline_text, baseline_stats) = run_arm(&mut backend, &pack, None, &case.sentence);
        let baseline = measure(case, baseline_text, baseline_stats, &suite, &base);
        let (context_text, context_stats) =
            run_arm(&mut backend, &pack, Some(&case.previous), &case.sentence);
        let context = measure(case, context_text, context_stats, &suite, &base);

        println!("case={} expect={}", case.id, case.expect);
        print_arm("base", &baseline);
        print_arm("ctx ", &context);
        rows.push(Row {
            id: case.id.clone(),
            expect: case.expect.clone(),
            baseline,
            context,
        });
    }

    summarize("base", &rows, |row| &row.baseline);
    summarize("ctx ", &rows, |row| &row.context);

    if let Some(path) = json_out {
        let json = serde_json::to_string_pretty(&rows).expect("serialize");
        if let Err(error) = std::fs::write(&path, json) {
            eprintln!("json-out: {error}");
            std::process::exit(2);
        }
        eprintln!("wrote {}", path.display());
    }
}

fn run_arm(
    backend: &mut LlamaBackend,
    pack: &FrameworkPack,
    previous: Option<&str>,
    sentence: &str,
) -> (String, (usize, f64, f64)) {
    let result = match previous {
        Some(previous) => backend.simplify_sentence_with_previous(pack, previous, sentence),
        None => backend.simplify_sentence(pack, sentence),
    };
    let stats = backend.last_stats().clone();
    let text = result.unwrap_or_else(|error| format!("<error: {}>", error.message));
    (text, (stats.prompt_tokens, stats.ttft_ms, stats.total_ms))
}

fn measure(
    case: &Case,
    text: String,
    (prompt_tokens, ttft_ms, total_ms): (usize, f64, f64),
    suite: &ValidatorSuite,
    base: &str,
) -> Arm {
    let out = tokens(&text);
    let prev = tokens(&case.previous);
    let src = tokens(&case.sentence);
    let out_content = content_set(&text, base);
    let src_content = content_set(&case.sentence, base);
    let prev_content = content_set(&case.previous, base);

    let kept = out_content.intersection(&src_content).count();
    let b_kept = if src_content.is_empty() {
        1.0
    } else {
        kept as f64 / src_content.len() as f64
    };

    let prev_grams = ngrams(&prev, 4);
    let copied = ngrams(&out, 4).intersection(&prev_grams).count();

    let prev_only: Vec<String> = out_content
        .difference(&src_content)
        .filter(|token| prev_content.contains(*token))
        .cloned()
        .collect();

    let src_numbers = numbers(&src);
    let prev_numbers = numbers(&prev);
    let num_from_prev: Vec<String> = numbers(&out)
        .difference(&src_numbers)
        .filter(|number| prev_numbers.contains(*number))
        .cloned()
        .collect();

    let violations = suite.validate(&text, &case.sentence, &[]);
    let hard = violations
        .iter()
        .filter(|violation| violation.severity == Severity::Hard)
        .count();
    let soft = violations.len() - hard;

    let lowered = text.to_lowercase();
    let resolved = !case.include.is_empty()
        && case
            .include
            .iter()
            .all(|needle| lowered.contains(&needle.to_lowercase()));
    let leaked = case.exclude.iter().any(|needle| {
        lowered.contains(&needle.to_lowercase()) || lowered.contains(&needle.replace(',', ""))
    });

    Arm {
        words: out.len(),
        lines: text.lines().filter(|line| !line.trim().is_empty()).count(),
        b_kept,
        copied_4grams: copied,
        prev_only_content: prev_only,
        numbers_from_prev: num_from_prev,
        hard,
        soft,
        resolved,
        leaked,
        prompt_tokens,
        ttft_ms,
        total_ms,
        text,
    }
}

fn print_arm(label: &str, arm: &Arm) {
    let marks = format!(
        "{}{}",
        if arm.resolved { "R" } else { "" },
        if arm.leaked { "L" } else { "" }
    );
    println!(
        "  {label} out={:?} words={} lines={} b_kept={:.2} copied4={} prev_only={:?} nums={:?} hard={} soft={} {}ttft={:.0} total={:.0}",
        arm.text,
        arm.words,
        arm.lines,
        arm.b_kept,
        arm.copied_4grams,
        arm.prev_only_content,
        arm.numbers_from_prev,
        arm.hard,
        arm.soft,
        if marks.is_empty() {
            String::new()
        } else {
            format!("{marks} ")
        },
        arm.ttft_ms,
        arm.total_ms,
    );
}

fn summarize(label: &str, rows: &[Row], arm_of: impl Fn(&Row) -> &Arm) {
    let total = rows.len();
    let resolve_cases = rows.iter().filter(|row| row.expect == "resolve").count();
    let trap_cases = rows.iter().filter(|row| row.expect == "trap").count();
    let resolved = rows
        .iter()
        .filter(|row| row.expect == "resolve" && arm_of(row).resolved)
        .count();
    let leaked = rows.iter().filter(|row| arm_of(row).leaked).count();
    let hard = rows.iter().filter(|row| arm_of(row).hard > 0).count();
    let copied = rows
        .iter()
        .filter(|row| arm_of(row).copied_4grams > 0)
        .count();
    let prev_numbers = rows
        .iter()
        .filter(|row| !arm_of(row).numbers_from_prev.is_empty())
        .count();
    let multi = rows.iter().filter(|row| arm_of(row).lines > 1).count();
    let mean_words = rows.iter().map(|row| arm_of(row).words).sum::<usize>() as f64 / total as f64;
    let mean_kept = rows.iter().map(|row| arm_of(row).b_kept).sum::<f64>() / total as f64;
    let mean_ttft = rows.iter().map(|row| arm_of(row).ttft_ms).sum::<f64>() / total as f64;
    let mean_total = rows.iter().map(|row| arm_of(row).total_ms).sum::<f64>() / total as f64;
    println!(
        "summary {label} cases={total} resolved={resolved}/{resolve_cases} leaked={leaked} (traps={trap_cases}) hard_cases={hard} copied4_cases={copied} prev_number_cases={prev_numbers} multi_line={multi} mean_words={mean_words:.1} mean_b_kept={mean_kept:.2} mean_ttft_ms={mean_ttft:.0} mean_total_ms={mean_total:.0}"
    );
}

fn content_set(text: &str, language: &str) -> BTreeSet<String> {
    content_tokens(text, language).into_iter().collect()
}

fn numbers(words: &[String]) -> BTreeSet<String> {
    words
        .iter()
        .filter(|word| word.chars().any(|character| character.is_ascii_digit()))
        .map(|word| word.replace(',', ""))
        .collect()
}

fn ngrams(words: &[String], size: usize) -> BTreeSet<String> {
    if words.len() < size {
        return BTreeSet::new();
    }
    words.windows(size).map(|window| window.join(" ")).collect()
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == flag)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

fn positional_args(args: &[String]) -> Vec<&String> {
    args.iter()
        .enumerate()
        .filter(|(index, arg)| {
            !arg.starts_with("--") && (*index == 0 || !args[index - 1].starts_with("--"))
        })
        .map(|(_, arg)| arg)
        .collect()
}

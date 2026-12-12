# Context A-only probe — 2026-12-12

Status: experiment. **Route rejected; nothing is wired into the shipped
pipeline.** The new prompt renderer and backend method are reachable only from
the probe example.

## Question

Can one previous sentence be added to the fine-tuned rewriter's prompt to
resolve pronouns, ellipsis and "the former/latter" without inventing content?
The model card says the fine-tune is context-free and warns that prior segments
are out of distribution; this probe tests that warning directly.

## Method

`core/crates/ll-llm/examples/context_probe.rs` runs two arms over the same
case list:

- **baseline:** the shipped lean prompt, `Original: <sentence>\nRewritten:`;
- **context:** `Previous: <previous>\nOriginal: <sentence>\nRewritten:`.

The sentence to rewrite stays last, adjacent to `Rewritten:`. Cases are 16
synthetic sentences in `tests/fixtures/simplification/context_a_cases.json`:

| Kind | Count | Must do |
|---|---:|---|
| `resolve` | 9 | use the previous sentence to read correctly |
| `control` | 4 | not change and not borrow from the previous sentence |
| `trap` | 3 | not copy a name, year or number from the previous sentence |

Model: `Qwen3-0.6B-EasyLanguage-Q4_K_M.gguf` at `658db5a`, 3 threads, `en-US`
(the fixture is English; a non-matching locale makes the language validator
fail every case and the run meaningless).

```bash
cargo run -p ll-llm --example context_probe --features llama --release -- \
    <Qwen3-0.6B-EasyLanguage-Q4_K_M.gguf> en-US \
    tests/fixtures/simplification/context_a_cases.json --threads 3 \
    --json-out <temp>/context-a-probe.json
```

## Results

Aggregate over 16 cases:

| Metric | Baseline | Context |
|---|---:|---:|
| Resolve cases read correctly | 0 / 9 | **9 / 9** |
| Control cases unchanged | 4 / 4 | **0 / 4** |
| Trap cases with no leak | 3 / 3 | **0 / 3** |
| Cases sharing a 4-gram with the previous sentence | 0 / 16 | **16 / 16** |
| Cases taking a number from the previous sentence | 0 / 16 | 4 / 16 |
| Cases with a hard validator violation | 0 / 16 | **13 / 16** |
| Mean output words | 6.2 | 14.5 |
| Mean content retained (`b_kept`) | 0.91 | 0.77 |
| Mean TTFT / total (ms) | 973 / 1123 | 1018 / 1376 |

## Reading

1. **It resolves references, but by repeating the context.** All nine resolve
   cases become readable, and every one of the 16 outputs shares a 4-gram with
   the previous sentence. The model is not using the prior sentence to interpret
   the target; it is rewriting the prior sentence into the target.
2. **It leaks into cases that must not use context.** All four control cases
   and all three traps borrow content from the previous sentence. Two traps take
   a number from it (the launch year and the traffic count).
3. **The validators see it.** Hard violations go from 0 to 13 of 16 while
   content retained falls from 0.91 to 0.77. The extra words are the borrowed
   context, not a faithful rewrite.
4. **This is the model-card warning made concrete.** A prompt-only context
   change is out of distribution for this fine-tune: more words, more copying,
   lower fidelity, and a longer generation (total 1123 → 1376 ms).

## Decision

Reject the A-only prompt route. Do not wire
`render_easylanguage_prompt_with_previous` or
`LlamaBackend::simplify_sentence_with_previous` into the pipeline.

If reference resolution is wanted later, it needs either a model fine-tuned with
context in its training contract, or a deterministic resolver that substitutes a
name or noun phrase without asking the model to read the previous sentence. A
prompt change alone is not it.

## Notes

- This is a simplifier-quality probe, not the ASR, segmentation or latency
  evaluation that lives in `ngoldbla/livelinguist-testing`; it stays in this repo
  because it drives the local `LlamaBackend`.
- The fixture is synthetic and contains no user data. Committed evidence is
  aggregate only; model outputs stayed in the OS temp directory.
- Shipped behavior is unchanged: the production path still calls
  `render_easylanguage_prompt`, and its golden prompt tests are untouched.

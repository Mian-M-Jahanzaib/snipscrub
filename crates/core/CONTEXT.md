# crates/core - the redaction pipeline

One job: turn a screenshot into a safe one. The app and the command-line tool both call this library; it never touches the clipboard, the network or the UI.

## The pipeline

| Order | Step | Module | Status |
|---|---|---|---|
| 1 | read: OCR every word, with its box, in two passes: the whole image, then the areas the first pass skipped (`src/ink.rs` finds them) | `src/read.rs`, `src/ink.rs` | done ([0008](../../docs/decisions/0008-windows-ocr-with-second-pass.md)) |
| 2 | detect: rules mark words that are sensitive | `src/detect/` | not started |
| 3 | burn: solid-fill the boxes, encode a fresh PNG | `src/burn.rs` | not started |
| 4 | verify: read the output again, confirm nothing covered is readable | `src/verify.rs` | not started |

Rust module names can't start with a digit, so order lives in this table instead of numbered folders.

## Inputs

- An image's RGBA pixels (`image::RgbaImage`). Decoding files or reading the clipboard is the caller's job.
- Reference: [docs/decisions/0004](../../docs/decisions/0004-v0-1-detects-a-short-list.md) (what to detect), [0005](../../docs/decisions/0005-solid-fill-redaction.md) (how to redact).

Do NOT load: `crates/cli/`, `eval/`.

## Outputs

- From the read step, a `Reading`: lines of `Word { text, rect }`, each marked with the pass that found it, plus the areas the second pass re-read and those still unreadable (for the user to review). Later, a redacted image plus the list of what was covered.

## Check

`cargo test -p snipscrub-core` passes, and `cargo run --release -p snipscrub-eval -- ocr --data <sample>` shows no drop in the numbers last recorded in `docs/plan.md`.

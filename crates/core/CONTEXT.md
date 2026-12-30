# crates/core - the redaction pipeline

One job: turn a screenshot into a safe one. The app and the command-line tool both call this library; it never touches the clipboard, the network or the UI.

## The pipeline

| Order | Step | Module | Status |
|---|---|---|---|
| 1 | read: OCR every word, with its box, in two passes. Windows OCR reads the whole image; then the line model reads again the parts of lines that may hold secrets, and the areas no word covers (`src/ink.rs` finds them), with Windows OCR enlarged as a fallback | `src/read.rs`, `src/ink.rs`, `src/model.rs` | done ([0008](../../docs/decisions/0008-windows-ocr-with-second-pass.md), [0009](../../docs/decisions/0009-line-model-for-code-text.md)) |
| 2 | detect: rules mark words that are sensitive | `src/detect/` | not started |
| 3 | burn: solid-fill the boxes, encode a fresh PNG | `src/burn.rs` | not started |
| 4 | verify: read the output again, confirm nothing covered is readable | `src/verify.rs` | not started |

Rust module names can't start with a digit, so order lives in this table instead of numbered folders.

## Inputs

- An image's RGBA pixels (`image::RgbaImage`). Decoding files or reading the clipboard is the caller's job.
- The line model, built into the library from [models/](models/CONTEXT.md) at compile time.
- `onnxruntime.dll`, ONNX Runtime 1.17 or later, which runs the line model. It's loaded from next to the program, or from the full path in the `SNIPSCRUB_ONNXRUNTIME` environment variable, never by bare name: Windows keeps its own copy in System32 (1.17 on Windows 11), which Windows Update can change. For development, take `lib\onnxruntime.dll` from Microsoft's `onnxruntime-win-x64-<version>.zip` ([releases](https://github.com/microsoft/onnxruntime/releases)), or `onnxruntime\capi\onnxruntime.dll` from the `onnxruntime` Python package, and copy it into `target\release` and `target\debug`. `Reader::windows_only()` reads without it.
- Reference: [docs/decisions/0004](../../docs/decisions/0004-v0-1-detects-a-short-list.md) (what to detect), [0005](../../docs/decisions/0005-solid-fill-redaction.md) (how to redact).

Do NOT load: `crates/cli/`, `eval/`.

## Outputs

- From the read step, a `Reading`: lines of `Word { text, rect }`, each marked with what found it (`Pass::First`, `Second`, `Model` or `CodeLine`), plus the areas the second pass re-read and those still unreadable (for the user to review). Later, a redacted image plus the list of what was covered.

## Check

`cargo test -p snipscrub-core` passes; with `SNIPSCRUB_ONNXRUNTIME` set, `cargo test -p snipscrub-core -- --include-ignored` passes too, which loads the line model. `cargo run --release -p snipscrub-eval -- ocr --data <sample>` shows no drop in the numbers last recorded in `docs/plan.md`.

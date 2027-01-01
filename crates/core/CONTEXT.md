# crates/core - the redaction pipeline

One job: turn a screenshot into a safe one. The app and the command-line tool both call this library; it never touches the clipboard, the network or the UI.

## The pipeline

| Order | Step | Module | Status |
|---|---|---|---|
| 1 | read: OCR every word, with its box, in two passes. Windows OCR reads the whole image; then the line model reads again the parts of lines that may hold secrets, lines that name a secret the rules don't find (`src/detect/again.rs`), and the lines of text no word covers (`src/ink.rs` finds them), with Windows OCR enlarged as a fallback | `src/read.rs`, `src/ink.rs`, `src/model.rs` | done ([0008](../../docs/decisions/0008-windows-ocr-with-second-pass.md), [0009](../../docs/decisions/0009-line-model-for-code-text.md), [0014](../../docs/decisions/0014-look-for-skipped-text-line-by-line.md), [0030](../../docs/decisions/0030-icons-arent-taken-for-text.md), [0031](../../docs/decisions/0031-lines-that-lack-their-value-are-read-again.md)) |
| 2 | detect: rules mark sensitive text in the words read, and the boxes to cover. Words are joined into runs of text, look-alikes cleaned, and each rule matches a value's shape | `src/detect/` | emails, keys of known formats and private keys ([0010](../../docs/decisions/0010-rules-match-shapes-in-joined-text.md), [0018](../../docs/decisions/0018-known-formats-are-a-table.md)); IP addresses, card and phone numbers ([0012](../../docs/decisions/0012-numbers-count-by-shape-and-context.md)); bank account numbers, recovery keys and codes for signing in ([0042](../../docs/decisions/0042-account-numbers-and-codes-are-hidden-too.md)); ID numbers of some countries ([0043](../../docs/decisions/0043-id-numbers-with-a-shape-of-their-own.md)); passwords and other named secrets, logins in URLs, the user's own words ([0013](../../docs/decisions/0013-names-give-secrets-away.md)); cells of tables, by their column ([0016](../../docs/decisions/0016-a-column-tells-what-its-cells-hold.md)); values that go on in the next row ([0019](../../docs/decisions/0019-rows-that-wrap-are-read-together.md)); secrets in commands, links, code and SQL, and passwords that only their looks and the rest of their line give away ([0020](../../docs/decisions/0020-a-line-can-say-theres-a-password.md)) |
| 3 | burn: paint the boxes on a copy in one solid color, each with some room around the text but not into the words next to it, and encode a fresh PNG | `src/room.rs`, `src/burn.rs` | done ([0005](../../docs/decisions/0005-solid-fill-redaction.md), [0015](../../docs/decisions/0015-look-again-until-nothing-shows.md), [0034](../../docs/decisions/0034-boxes-stop-before-the-words-next-to-them.md)) |
| 4 | verify: read the painted image again, run the rules on what still shows, and check that every box is one color. What's found is painted over too, until nothing is | `src/verify.rs` | done ([0015](../../docs/decisions/0015-look-again-until-nothing-shows.md)) |

`clean` in `src/clean.rs` runs all four. A program that calls it for somebody who waits also asks for full speed (`src/speed.rs`), as Windows slows down programs in the background on battery ([0026](../../docs/decisions/0026-pictures-are-checked-at-full-speed.md)).

Rust module names can't start with a digit, so order lives in this table instead of numbered folders.

## Inputs

- An image's RGBA pixels (`image::RgbaImage`). Decoding files or reading the clipboard is the caller's job.
- The line model, built into the library from [models/](models/CONTEXT.md) at compile time.
- `onnxruntime.dll`, ONNX Runtime 1.17 or later, which runs the line model. It's loaded from next to the program, or from the full path in the `SNIPSCRUB_ONNXRUNTIME` environment variable, never by bare name: Windows keeps its own copy in System32 (1.17 on Windows 11), which Windows Update can change. For development, take `lib\onnxruntime.dll` from Microsoft's `onnxruntime-win-x64-<version>.zip` ([releases](https://github.com/microsoft/onnxruntime/releases)), or `onnxruntime\capi\onnxruntime.dll` from the `onnxruntime` Python package, and copy it into `target\release` and `target\debug`. `Reader::windows_only()` reads without it.
- The user's own words, as a `WordList` (empty if there are none). Where they're kept is the caller's job.
- Reference: [docs/decisions/0004](../../docs/decisions/0004-v0-1-detects-a-short-list.md) (what to detect), [0005](../../docs/decisions/0005-solid-fill-redaction.md) (how to redact).

Do NOT load: `crates/cli/`, `eval/`.

## Outputs

- From the read step, a `Reading`: lines of `Word { text, rect }`, each marked with what found it (`Pass::First`, `Second`, `Model` or `CodeLine`), plus the areas the second pass re-read and those still unreadable (for the user to review).
- From the detect step, a `Finding { rule, text, rects }` for each value found: the rule's name, the text it matched, and the boxes to cover.
- From `clean`, a `Cleaned { image, findings, unreadable }`: the painted image, what was painted over (`rects` are the boxes painted), and the areas nobody could read, which are left as they are for the caller to decide about (`hide_unreadable` paints them too). An error means there's no image that's safe to share. `burn::to_png` turns the image into the file to save. `clean_and_warn` does the same, and calls a function of the caller's as soon as a first quick look finds something ([0021](../../docs/decisions/0021-copied-pictures-are-swapped.md)).

## Adding a rule

1. Copy [_templates/detector.rs](../../_templates/detector.rs) to `src/detect/`. Its `find` sees one run of text, as `email.rs` and `keys.rs` do. `number.rs` reads digits the way the OCR returns them. A rule for values that span lines, or that depend on where they are on the screen, takes every run and returns `Hit`s, as `private_key.rs` and `table.rs` do. A new key format is one more entry in `FORMATS` in `formats.rs` (and in `LENGTHS`, if its keys all have the same length), a new name for a secret one in `NAMES` in `named.rs`, and a command, setting or function that takes a password one in `OPTIONS`, `PLACES` or `CALLS` in `command.rs`.
2. Add it to `RULES` in `src/detect/mod.rs`, and list it in the module's doc comment. `wrap.rs` gives every rule there rows that wrap as one text, too. If the rule's values can have spaces in them, also add it to `WITH_SPACES` in that file.
3. Test it with lines built by the `testing` helpers in `mod.rs`. Build anything shaped like a secret at run time (`testing::key`), so no secret scanner flags the source. Also add the words it looks for to `PARTS` in `mod.rs`: `no_text_makes_the_rules_panic` tries all rules on random pages, as one that panics would leave a screenshot uncleaned.
4. Add the label it covers to `RULED` in `eval/src/detect.rs`, run `snipscrub-eval detect` on both test sets and record the numbers in `docs/plan.md`.
5. Run `snipscrub-eval text` on code and text that holds nothing sensitive, before and after, and look at what the rule marks there ([0017](../../docs/decisions/0017-test-rules-on-what-they-werent-made-for.md)).

## Check

`cargo test -p snipscrub-core` passes; with `SNIPSCRUB_ONNXRUNTIME` set, `cargo test -p snipscrub-core -- --include-ignored` passes too, which loads the line model. `cargo run --release -p snipscrub-eval -- ocr --data <sample>` and then `-- detect --data <sample>` show no drop in the numbers last recorded in `docs/plan.md`.

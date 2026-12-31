# crates/cli - the snipscrub command

One job: expose the core pipeline on the command line. No logic of its own beyond reading files and printing results.

## Inputs

- Image files named on the command line.
- Reference: [crates/core/CONTEXT.md](../core/CONTEXT.md) for what each step returns.

Do NOT load: `eval/`, `docs/decisions/`.

## Commands

| Command | What it does | Status |
|---|---|---|
| `snipscrub ocr <image> [--boxes] [--crop x,y,w,h] [--scale N] [--no-model]` | prints the text both read passes found, optionally with word boxes. Lines the second pass found start with `+` (Windows OCR) or `*` (the line model), lines the line model read parts of again start with `~`, and text that couldn't be read is listed with `?`. `--no-model` reads with Windows OCR alone, to compare | done |
| `snipscrub scan <image> [--words <file>] [--scale N] [--no-model] [--reveal]` | lists what the rules found, with the rule's name and the boxes that would be covered, then the areas that couldn't be read (`?`), which would go to the user for review. `--words` is a text file with the user's own words to look for, one per line. Found text shows only its first characters unless `--reveal` is given, so secrets don't end up in a terminal's scrollback | done |
| `snipscrub clean <image> -o <out.png> [--words <file>] [--keep-unreadable]` | paints solid boxes over what `scan` finds, checks that nothing private still shows, and only then writes a new PNG. Areas that couldn't be read are painted over too, unless `--keep-unreadable` is given. The image itself is never changed: `--out` has to be another file | done |

Reading needs `onnxruntime.dll` next to the program unless `--no-model` is given: see [crates/core/CONTEXT.md](../core/CONTEXT.md).

## Check

`cargo run --release -p snipscrub -- ocr <a sample screenshot>` prints its text, `-- scan <the same screenshot>` lists what it found, `-- clean <the same screenshot> -o <a new file>.png` writes it with that painted over, and `cargo clippy -p snipscrub -- -D warnings` is clean.

# crates/cli - the snipscrub command

One job: expose the core pipeline on the command line. No logic of its own beyond reading files and printing results.

## Inputs

- Image files named on the command line.
- Reference: [crates/core/CONTEXT.md](../core/CONTEXT.md) for what each step returns.

Do NOT load: `eval/`, `docs/decisions/`.

## Commands

| Command | What it does | Status |
|---|---|---|
| `snipscrub ocr <image> [--boxes] [--crop x,y,w,h] [--scale N]` | prints the text both read passes found, optionally with word boxes. Lines from the second pass start with `+`; text that couldn't be read is listed with `?` | done |
| `snipscrub scan <image>` | lists what would be covered | planned (M2) |
| `snipscrub clean <image> -o <out>` | writes the redacted image | planned (M2) |

## Check

`cargo run --release -p snipscrub -- ocr <a sample screenshot>` prints its text, and `cargo clippy -p snipscrub -- -D warnings` is clean.

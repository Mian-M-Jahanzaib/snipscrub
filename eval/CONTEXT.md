# eval - accuracy checks

One job: measure how well SnipScrub does on labeled screenshots, so every change can be judged by numbers instead of impressions.

## Inputs

- Working: a data folder in the ScreenLeak image-bench layout, kept **outside** this repo: one `*.jsonl` label file plus an `images/` folder. The 30-image ScreenLeak sample works as is ([github.com/screenpipe/screenleak](https://github.com/screenpipe/screenleak), `image/corpus/sample`, data licensed CC BY 4.0).
- Reference: [crates/core/CONTEXT.md](../crates/core/CONTEXT.md).

Do NOT load: the images themselves into the repo, or reports and drawings into commits (`eval/output/` is git-ignored).

## Process

1. Run `cargo run --release -p snipscrub-eval -- ocr --data <folder>`. Add `--scale 2` to enlarge images before the first pass, or `--draw` to also save every image with what was read drawn on it.
2. It reads every image with both passes, looks for each labeled sensitive text in what was read, and scores it twice: against the first pass alone and against both passes.

| File | What it does |
|---|---|
| `src/main.rs` | command line, loading the labels |
| `src/ocr.rs` | runs the read step and writes the report |
| `src/fuzzy.rs` | approximate text matching for scoring |
| `src/draw.rs` | the `--draw` pictures |

## Outputs

- `output/ocr-scale-<N>.md`: per-label scores after both passes, the first pass alone for comparison, how many areas the second pass re-read and how many stayed unreadable, timing, every span not read exactly, and a per-image table of what the second pass did.
- `output/draw/<image>.png` with `--draw`: word boxes and areas drawn on a copy of each test image (colors listed in the report).

## Check

A person reads the "all v0.1 labels" row, the skipped count and the misses list, then records the result in `docs/plan.md`. Published numbers must credit ScreenLeak.

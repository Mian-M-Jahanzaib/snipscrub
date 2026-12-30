# eval - accuracy checks

One job: measure how well SnipScrub does on labeled screenshots, so every change can be judged by numbers instead of impressions.

## Inputs

- Working: a data folder in the ScreenLeak image-bench layout, kept **outside** this repo: one `*.jsonl` label file plus an `images/` folder. The 30-image ScreenLeak sample works as is ([github.com/screenpipe/screenleak](https://github.com/screenpipe/screenleak), `image/corpus/sample`, data licensed CC BY 4.0).
- Reference: [crates/core/CONTEXT.md](../crates/core/CONTEXT.md).

Do NOT load: the images themselves into the repo, or reports into commits (`eval/output/` is git-ignored).

## Process

1. Run `cargo run --release -p snipscrub-eval -- ocr --data <folder> --scale 1` (and `--scale 2` to compare).
2. It reads every image, looks for each labeled sensitive text in what OCR read, and scores exact and near matches per label.

## Outputs

- `output/ocr-scale-<N>.md`: per-label scores, timing, and every span OCR didn't read exactly.

## Check

A person reads the "all v0.1 labels" row and the misses list, then records the result in `docs/plan.md`. Published numbers must credit ScreenLeak.

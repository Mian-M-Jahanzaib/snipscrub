# eval - accuracy checks

One job: measure how well SnipScrub does on labeled screenshots, so every change can be judged by numbers instead of impressions.

## Inputs

- Working: a data folder in the ScreenLeak image-bench layout, kept **outside** this repo: one `*.jsonl` label file plus an `images/` folder. Two kinds work as is:
  - the 30-image ScreenLeak sample ([github.com/screenpipe/screenleak](https://github.com/screenpipe/screenleak), `image/corpus/sample`, data licensed CC BY 4.0)
  - a generated set of Windows-style screenshots (`generate`, below): editors, terminals, mail, chat, browser pages, spreadsheets, Notepad, and tools such as database viewers and password managers, filled with fake data
- `onnxruntime.dll` next to the built eval program, as for the read step: see [crates/core/CONTEXT.md](../crates/core/CONTEXT.md).
- Reference: [crates/core/CONTEXT.md](../crates/core/CONTEXT.md).

Do NOT load: the images themselves into the repo, or reports and drawings into commits (`eval/output/` is git-ignored). Do NOT write fake secrets into source files: secret scanners flag them, so the generator builds every value at run time.

## Process

1. To make a generated set, run `cargo run --release -p snipscrub-eval -- generate --out <folder>` (200 screenshots, `--count` and `--seed` to change). It writes each page as HTML, screenshots it with headless Microsoft Edge at 1x, 1.25x, 1.5x and 2x, and records where every fake value landed. The same seed gives the same set, until the pages themselves are changed. `--only <part of a name>` makes just some kinds of pages, such as `--only terminal`.
2. Run `cargo run --release -p snipscrub-eval -- ocr --data <folder>`. Add `--scale 2` to enlarge images before the first pass, `--draw` to also save every image with what was read drawn on it, or `--no-model` to read with Windows OCR alone and see what the line model adds.
3. It reads every image with both passes, looks for each labeled sensitive text in what was read, and scores it twice: against the first pass alone and against both passes. Look-alikes (labels starting `decoy_`, such as version numbers, UUIDs and masked keys) are left out: they test the rules, not reading. So is text cut off by an edge (`"cut": true` in the labels), which can't be read whole. It saves what it read for the next step.
4. Run `cargo run --release -p snipscrub-eval -- detect --data <folder>`, with the same `--out`, `--scale` and `--no-model` as the `ocr` run. It runs the rules on the saved readings, which takes seconds, and scores them: how much of each labeled value the boxes cover, and whether each mark lies on labeled text, on a look-alike, or elsewhere. Values no rule is meant to find (names, companies, projects) are given to it as each image's own word list, scored apart. `--show <image id>` prints instead what the rules read and marked in one image, and what's labeled there.

5. Run `cargo run --release -p snipscrub-eval -- clean --data <folder>`. It cleans every image as `snipscrub clean` does, and looks at the pixels of the result: how much of each labeled value's ink still shows. That takes a few minutes for 200 images; `--only <part of an id>` cleans just some, such as `--only mail`. `--save` keeps the cleaned images, to look at.

6. Run `cargo run --release -p snipscrub-eval -- text <files or folders>` to see what the rules mark in text that holds nothing sensitive, such as the source code of libraries: what they find there is mostly a false alarm. It lays the text out as a code font on screens of 40 lines, so no OCR is needed, and writes every mark with its file and line. Two million lines take less than a minute. `--wrap 100` breaks longer lines after 100 characters, as a terminal does. Do NOT run it on personal files: the report quotes them.

A set tells what the rules miss only until they're fixed for it. To know how they do on screenshots they weren't made for, generate another set with a `--seed` that wasn't used yet ([0017](../docs/decisions/0017-test-rules-on-what-they-werent-made-for.md)).

To check a change to how skipped text is found (`crates/core/src/ink.rs`), run `cargo run --release -p snipscrub-eval -- areas --data <folder>` first. It needs no OCR and takes seconds: it tells which labeled values the second pass would still notice if the OCR had skipped them.

| File | What it does |
|---|---|
| `src/main.rs` | command line, loading the labels |
| `src/areas.rs` | `areas`: looks for text in the plain images, and prints what it wouldn't notice |
| `src/ocr.rs` | runs the read step and writes the report |
| `src/saved.rs` | the readings `ocr` saves and `detect` loads |
| `src/detect.rs` | runs the detect step on saved readings and writes the report |
| `src/clean.rs` | `clean`: runs the whole pipeline and writes the report |
| `src/text.rs` | `text`: runs the rules on text files and lists what they mark |
| `src/generate.rs` | `generate`: renders the pages with Edge and writes the labels |
| `src/pages/` | the page templates: `code.rs` (editor, terminal, Notepad), `office.rs` (mail, chat, browser, spreadsheet, settings), `tools.rs` (shared logins, API client, database, developer tools, router, build log, new key, password manager, invitation); `files.rs` and `commands.rs` hold more files for the editor and commands for the terminal, and `lines.rs` the many ways a password is written down: in commands, code, settings, SQL and messages |
| `src/fake.rs` | fake values that look real: reserved example domains, documentation IP ranges, test card numbers, key formats with random bodies |
| `src/fuzzy.rs` | approximate text matching for scoring |
| `src/draw.rs` | the `--draw` pictures |

## Outputs

- `output/ocr-<data folder>-scale-<N>.md` (`-no-model` added to the name with `--no-model`): per-label scores after both passes, the first pass alone for comparison, how many areas the second pass re-read and how many stayed unreadable, how many lines the line model read, timing, v0.1 scores split by app, theme, scale and font where the labels say, every span not read exactly, and a per-image table of what the second pass did.
- `output/readings-<data folder>-scale-<N>.jsonl`: what `ocr` read, one line per image.
- `output/detect-<data folder>-scale-<N>.md`: per-label coverage, marks per rule and where they lie, timing, and lists of the values not covered (with what was read there, and whether the area was flagged for review), marks on look-alikes, marks where nothing is labeled, and marks reaching past labeled text.
- `output/clean-<data folder>-scale-1.md`: per label, how many values are hidden, half hidden or still show, how many look-alikes were hidden for nothing, timing, images it gave up on, and a list of the values that show. With `--save`, the cleaned images in `output/clean/`.
- `output/text-marks.tsv`: what `text` marked, one per line: the rule, the text, the file, the line's number and the line.
- From `generate`: `images/`, `pages/` (the HTML behind each image), `labels.jsonl` and a `README.txt` saying how the set was made. A labeled value cut off by an edge is labeled `"cut": true`, with the box of the part shown. One that wraps has a label for each row it's on, with that row's part of the text and `"row"` counting from 1.
- `output/draw/<image>.png` with `--draw`: word boxes and areas drawn on a copy of each test image (colors listed in the report).

## Check

A person reads the "all v0.1 labels" row, the skipped count and the misses list of the `ocr` report, and the "all with a rule" row, the marks not on labeled text and the misses list of the `detect` report, and the values that show in the `clean` report, then records the results in `docs/plan.md`. Published numbers must credit ScreenLeak.

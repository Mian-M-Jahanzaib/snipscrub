# 0009 - Read code text with PaddleOCR's line model

- Status: accepted
- Date: 2026-12-31

## Context

The generated test set (200 Windows-style screenshots, `snipscrub-eval generate`) showed what the 30-image ScreenLeak sample couldn't. With both passes of [0008](0008-windows-ocr-with-second-pass.md), Windows OCR read 58% of the 1,760 v0.1 labeled spans exactly and 79% exactly or nearly, and skipped 112; editors and terminals did worst. The cause is code fonts. In Cascadia Mono and Lucida Console, Windows OCR returns nothing for text glued together like `DB_PASSWORD=letmein_2026`, while `DB_PASSWORD = letmein_2026` reads fine. Enlarging, separating the text from its background, spacing the letters out and squeezing the crop don't help. Where it does return text, it often garbles it: none of the 47 JWTs came back exactly, and a log timestamp came back as `2026-06-IUTII : 54:51. ougz`.

PaddleOCR's PP-OCRv5 English text-line recognizer (`en_PP-OCRv5_mobile_rec`, 7.8 MB, Apache-2.0) read 78 of 86 rows of code-font text exactly, against 11 for Windows OCR. It only reads a line it's given: it doesn't find lines or words. Like everything else, it has to ship inside the program ([0007](0007-no-network-access.md)).

## Decision

- Windows OCR stays the first reader. It finds the lines and words, and it reads app text well.
- The line model reads:
  - every area the second pass finds (ink that no word covers). Its reading is used when its average confidence is at least 0.6; otherwise Windows OCR re-reads the area enlarged, as in 0008.
  - the parts of first-pass lines that may hold secrets. A line is split into runs of words with no real space between them: a gap under half the line's height, or one with ink no word covers. A run is read again when Windows OCR skipped text inside it, or when it may hold a secret: a word in it looks like a key or token (12 or more characters, with a digit and at least 4 letters); `=`, `:` or `@` sits between two other characters, even across words Windows OCR split apart (`KEY=` `"value"`), but not between two digits as in `10:42`; or it has a character Windows OCR puts in place of one in code (`ø`, `—`). Reading only these runs, not whole lines, keeps long log lines cheap. The model's reading replaces Windows OCR's when the model is at least 0.8 sure of it and it keeps at least 80% of the characters.
- The model only says roughly where along the line each character is, so each word it reads gets the box of the ink between its neighbors, the line's full height.
- The model files ship unmodified, exactly as PaddlePaddle publishes them ([PaddlePaddle/en_PP-OCRv5_mobile_rec_onnx](https://huggingface.co/PaddlePaddle/en_PP-OCRv5_mobile_rec_onnx)), built into the program. Checksums are in `crates/core/models/CONTEXT.md` and the credit is in NOTICE.
- ONNX Runtime runs the model, through the `ort` crate (pinned to 2.0.0-rc.15) with its default features off, so nothing is downloaded while building. `onnxruntime.dll` is loaded by full path from next to the program, never by bare name: Windows keeps its own copy in System32, which Windows Update can change. ONNX Runtime's telemetry is switched off, and so is its memory planning per input shape: every crop has a width of its own, and planning made each read about three times slower (73 ms instead of 23 in a benchmark).
- Releases ship Microsoft's official `onnxruntime.dll` (MIT license) next to the program.

## Results

Measured with `snipscrub-eval ocr`, first pass at 1x, on a four-core laptop (Intel Core i7-1185G7):

| | Windows OCR alone (0008) | with the line model |
|---|---|---|
| generated set, 1,760 v0.1 spans: read exactly | 58% | 84% |
| exactly or with a few wrong characters | 79% | 95% |
| skipped (mostly missing) | 112 | 20 |
| areas left unreadable | 316 | 22 |
| ScreenLeak sample, 48 v0.1 spans: read exactly | 75% | 90% |
| exactly or with a few wrong characters | 98% | 100% |
| time per image, generated set (median / slowest) | 86 / 843 ms | 304 / 2504 ms |
| time per image, ScreenLeak sample | 110 / 194 ms | 197 / 454 ms |

Exactly or nearly, code fonts went from 48–71% to 90–97% (Courier New from 48% to 92%, Cascadia Mono from 69% to 90%) and UI fonts from 91–94% to 96–98%; editors from 53% to 92%, terminals from 72% to 93%. Two of the 1,760 values that Windows OCR alone read exactly came out one character off (an `O` read as `0` in a database URL, an `l` as `i` in an email), and one of the 48 in the ScreenLeak sample (`O` as `0` in a key).

How much of the first pass to read again was the main cost question:

| What the line model read again on first-pass lines | exactly | exactly or nearly | slowest image |
|---|---|---|---|
| every line with a symbol code uses (`=`, `_`, `{`, `;` and so on) | 84% | 94% | 6.2 s |
| whole lines with a word that may hold a secret | 84% | 93% | 3.4 s |
| only the runs that may hold one (chosen) | 84% | 95% | 2.5 s |

Nine of the ten slowest images are screens of terminal logs (1.6 to 2.5 s each). Windows OCR garbles many of the timestamps there (digits come back as letters, so they look like keys) and skips pieces of the lines, so up to 50 lines per screen are partly read again, besides the areas it skipped. In a benchmark, reading on several threads side by side was slower on this laptop than one read at a time on four threads.

## Consequences

- Reading takes longer: a median of about 0.3 s per screenshot instead of 0.1 s, and up to 2.5 s for a screen full of terminal logs. A fast paste will need the delayed clipboard rendering planned for M3, or something like it.
- Loading the model takes about 0.15 s (0.45 s from a cold disk) and memory peaks at about 100 MB instead of 30 MB, so the tray app should load it once, at start.
- The installer grows by the model (7.8 MB) and `onnxruntime.dll` (22.7 MB for the copy used in development).
- A missing `onnxruntime.dll` is an error, not a quiet fallback: Windows OCR alone misses most code text. `Reader::windows_only()` and `--no-model` exist only to measure the difference.
- Tests that load the model are ignored by default and run with `SNIPSCRUB_ONNXRUNTIME` set ([crates/core/CONTEXT.md](../../crates/core/CONTEXT.md)).
- The model's confidence is an average over the characters it output, so it can't see one it dropped: it read the timestamp `2026-06-07` as `20260607` and was sure of it. Requiring 80% of Windows OCR's characters limits how much can go missing, and the word boxes are fitted to the ink, so a dropped character's ink still lies inside a box.
- The rules that pick what to read again were tuned on generated screenshots. Real ones may need changes; the eval's slowest-images table and misses list show where.
- Not tried yet: Windows' built-in Windows ML (`Windows.AI.MachineLearning`) might run this model, which uses ONNX opset 7, with nothing extra to ship. Smaller or newer PaddleOCR recognizers might also be faster.

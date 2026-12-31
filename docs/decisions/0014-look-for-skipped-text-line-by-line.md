# 0014 - Look for skipped text line by line

- Status: accepted
- Date: 2026-12-31

## Context

The second pass ([0008](0008-windows-ocr-with-second-pass.md)) looks for ink that no word covers, so that text the OCR skips is read again or at least flagged. It grouped the ink in cells of 4 x 4 pixels, and some skipped text got lost without a trace. Where lines sit close together, as in a terminal, a whole screen of them became one shape: too tall, or too full of holes, to pass for text. Small digits failed the test for vertical strokes.

One question measures this without any OCR: if the OCR had skipped a labeled value, would the second pass have noticed? For 172 of the generated set's 1,760 values it wouldn't have; in screens of logs, for 4 in 10.

## Decision

- **Lines, not shapes.** Ink is grouped only in the pixel rows that letters have their bodies in: those with at least a quarter as many sides of vertical strokes as the strongest row within 10 pixels. The rows between two lines hold a few ascenders and descenders at most, so lines come apart however close they are. Each area is then the box of one line, ascenders and descenders included, with the words of large text, whose spaces are wide, joined into one.
- **Text lies on something flat.** At least 28% of an area's pixels must be about equally bright. Without this, leaves and grass in a photo passed for lines of text.
- **A reading must fill its area.** The line model may read only the initials on an avatar out of a whole chat line, and be sure of them. Its reading of an area counts only with at least 0.6 characters for each stretch as wide as the line is tall; real text has 0.65 or more. Otherwise Windows OCR tries.
- **More of a line is read again.** The parts of first-pass lines the line model reads again ([0009](0009-line-model-for-code-text.md)) now include text skipped right before or after a line's words, an underscore just below them, and anything that ends like an internet address, as Windows OCR reads some `@` in code fonts as `a`.
- **What nobody could read stays flagged**, even when erasing the lines read around it takes away most of its ink.

## Results

Measured with `snipscrub-eval ocr` on the same images as 0009.

| generated set, 1,760 v0.1 spans | before | after |
|---|---|---|
| noticed if the OCR had skipped them | 89% | 99% |
| not noticed at all | 172 | 0 |
| read exactly | 84% | 88% |
| exactly or with a few wrong characters | 95% | 99% |
| skipped (mostly missing) | 20 | 1 |
| areas left unreadable | 22 | 24 |
| time per image (median / slowest) | 304 / 2504 ms | 313 / 2121 ms |

The ScreenLeak sample stays at 90% exactly and 100% exactly or nearly. The 1% not counted as noticed is almost all IP addresses whose label is wider than their text.

In 20 of the 36 pictures that come with Windows, the finder sees nothing, and at worst 26 small areas (0.7% of the picture), in a photo of a forest.

## Consequences

- With text read better, the rules cover more, too: 99% of the generated set's values, up from 97%.
- An avatar beside two lines of text still ties them together into one area. Windows OCR reads those, as it finds lines by itself.
- Two descenders right at the start of a line can still tie it to the line below.
- Text over a photo has nothing flat behind it, so if the OCR skips it, nothing notices.
- The thresholds come from generated screenshots and 30 public ones. `snipscrub-eval areas` answers the question above for the whole set in a few seconds, so it's a quick check for any change here.

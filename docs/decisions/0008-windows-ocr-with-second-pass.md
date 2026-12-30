# 0008 - Read with Windows OCR at 1x, plus a second pass for skipped text

- Status: accepted
- Date: 2026-12-30

## Context

The plan had a fallback ready (PaddleOCR models) in case the built-in Windows OCR engine was too weak or couldn't be called from a normal, unpackaged program. Measured on the 30-image ScreenLeak sample (`snipscrub-eval ocr`):

| | 1x | 2x enlarged |
|---|---|---|
| v0.1 labels read exactly | 75% | 75% |
| exactly or with a few wrong characters | 98% | 94% |
| time per image (median / slowest) | 224 / 423 ms | 4658 / 13244 ms |

It runs fine from a plain `.exe`. Most errors are look-alike characters: `-` read as `—`, `0` read as `Ø`, `l` read as `1`. One real failure: in a chat message, the engine silently skipped the word `rk_live_…` (a Stripe key) while reading the words around it. The same strip, cropped out and enlarged 2x, reads correctly.

## Decision

- Windows OCR is the reader, at 1x. Enlarging the whole image costs 20 times the time for no gain.
- Before rules run, OCR text is cleaned of look-alike characters (`—` and `–` to `-`, `Ø` to `0`). Rules match on a secret's shape (prefix, length, character set), so misread characters inside a secret don't stop it being found and covered.
- A second pass (`crates/core/src/ink.rs`, `read.rs`) finds areas that look like text but got no words back: it marks sharp brightness changes, erases those inside the words already read, drops long straight edges (separators, underlines, the outline of a button or highlighted row), and keeps what's left that is shaped like a line of text. Each area is cropped out and re-read at 2x. Whatever is still unread is tried once more with the text separated from its background (light text on a colored chip, then dark text).
- Anything still unreadable and at least about five characters wide is flagged for the user's review. Shorter areas (avatar initials, "...") can't hold an email, phone number or key.
- PaddleOCR stays off the table unless the second pass can't fix skipped words. (It can't in code fonts, so [0009](0009-line-model-for-code-text.md) adds PaddleOCR's line model.)

## Results

Same sample, first pass at 1x:

| | first pass alone | both passes |
|---|---|---|
| v0.1 labeled spans skipped (mostly missing) | 1 | 0 |
| v0.1 average similarity | 0.971 | 0.984 |
| areas flagged unreadable | - | 0 |

The second pass re-read 15 areas in 10 of the 30 images. Besides the Stripe key, it recovered text the first pass had skipped in terminal prompts (`~/code/riverstone-bank`, `renata@dev-laptop`), GitHub label chips, a selected Slack channel, avatar initials and `aws_access_key_id` names. It costs a median of 35–42 ms per image (slowest about 70 ms), against 75–85 ms for the first pass in the same runs. Timing swings with machine load: the first run above measured 224 ms for the same first pass.

## Consequences

- No model files to ship for reading (until [0009](0009-line-model-for-code-text.md)); both passes leave plenty of time before a typical paste.
- Text recovered by the second pass can still be misread: the Stripe key came back as `rk live NGGOYEIR…`, underscores lost. Rules have to allow for that.
- The second pass's thresholds were tuned on 30 images. The eval's per-image table shows what it re-read, so new kinds of screenshots can be checked against it.
- A skipped word is the most dangerous kind of miss, because nothing downstream ever sees it, so the eval keeps counting them.

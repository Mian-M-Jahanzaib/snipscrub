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
- A second pass finds areas that contain text but got no words back, crops each one and re-reads it at 2x. Anything still unreadable is flagged for the user's review.
- PaddleOCR stays off the table unless the second pass can't fix skipped words.

## Consequences

- No model files to ship for reading; the first pass leaves plenty of time before a typical paste.
- The second pass is new work in M1/M2, and its speed has to be measured.
- A skipped word is the most dangerous kind of miss, because nothing downstream ever sees it, so the eval must keep counting them.

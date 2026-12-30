# 0005 - Redact with a solid fill, re-encode, then verify

- Status: accepted
- Date: 2026-12-30

## Context

Blurred and pixelated text can sometimes be recovered (the Depix project demonstrates this on pixelated screenshots). Editing an image file in place can leave the old data inside it: in 2023, Windows' own Snipping Tool kept the cropped-out part of edited screenshots at the end of the file (CVE-2023-28303, "aCropalypse").

## Decision

1. Every pixel inside a redaction box, plus a few pixels of padding, is set to one solid color.
2. The output is a brand-new PNG encoded from the pixel buffer, with no metadata. The original file is never edited in place.
3. Before the result is handed over, it is read again with OCR to confirm that none of the covered text can be read, and each box is checked to hold one color only.

## Consequences

- Output can't be un-blurred, and old data can't hide in the file.
- Verification adds time to every redaction; it must stay fast enough for the paste race described in [0003](0003-auto-hide-by-default.md).

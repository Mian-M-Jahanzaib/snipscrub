# Plan

Milestones run in order; each ends at its check. Target: v0.1 by the end of March 2027. Why things are the way they are: [decisions/](decisions/).

## M1 - Prove the risky parts (weeks 1-2)

status: in progress

- [x] Read text with the built-in Windows OCR from Rust (`crates/core`, read step)
- [x] `snipscrub ocr` prints what was read, with word boxes (`--crop` reads part of an image)
- [x] Measure how much sensitive text the OCR reads correctly on the 30-image sample (`eval`)
- [x] Decide whether Windows OCR is good enough or PaddleOCR is needed: [0008](decisions/0008-windows-ocr-with-second-pass.md)
- [x] Second read pass: find text areas the first pass skipped, re-read them cropped at 2x ([0008](decisions/0008-windows-ocr-with-second-pass.md))
- [x] Generated test set: 200 Windows-style screenshots (editors, terminals, mail, chat, browser pages, spreadsheets, Notepad) with fake data, light and dark themes, 1x to 2x scaling (`eval`, `generate`)
- [ ] Code fonts: Windows OCR skips glued `KEY=value` text in Cascadia Mono and Lucida Console, the Windows Terminal and console fonts; enlarging and separating the text don't fix it
- [ ] First rules: emails and a handful of known key formats, after look-alike cleanup (`—` to `-`, `Ø` to `0`)
- [ ] A minimal Tauri tray app builds and runs
- [ ] Test screenshots of real Windows apps with fake card numbers and IP addresses (the sample has none)

Check: decision 0008 is accepted, and the first rules find most emails and keys in the sample.

Last measured (2026-12-30, ScreenLeak sample, 1x, both passes): 98% of v0.1 labeled text read exactly or with a few wrong characters (75% exactly), average similarity 0.984; no labeled text skipped and no area flagged unreadable; median about 120 ms per image for both passes.

Last measured (2026-12-31, generated set, seed 1, 1x, both passes): 79% of 1,760 v0.1 labeled spans read exactly or with a few wrong characters (58% exactly), average similarity 0.907, 112 skipped. Mail 98%, spreadsheets 96%, browser pages 83%, terminals 72%, editors 53%; UI fonts (Segoe UI, Calibri, Arial) 91-94%, code fonts 48-71%. Median 86 ms per image for both passes.

## M2 - Core library and command-line tool (weeks 3-6)

status: not started

- [ ] All v0.1 detectors ([0004](decisions/0004-v0-1-detects-a-short-list.md)), one file each, copied from a template
- [ ] Burn: solid fill plus fresh PNG ([0005](decisions/0005-solid-fill-redaction.md))
- [ ] Verify: read the output again and confirm nothing covered is readable
- [ ] `snipscrub scan` and `snipscrub clean`
- [ ] Eval reports detection accuracy and false alarms
- [ ] CI on GitHub Actions: tests, clippy, and a check that no networking library is in the build ([0007](decisions/0007-no-network-access.md))

Check: eval numbers meet the bar set in M1, and CI is green.

## M3 - Tray app (weeks 7-10)

status: not started

- [ ] Clipboard listener and Screenshots-folder watcher
- [ ] Auto-hide with a Review / Undo notification ([0003](decisions/0003-auto-hide-by-default.md))
- [ ] Review window (React): a toggle per item, draw your own box, copy or save
- [ ] Settings: "Ask me first" mode, the personal word list
- [ ] Warning about original copies ([0006](decisions/0006-warn-about-original-copies.md))
- [ ] Experiment: delayed clipboard rendering, so a fast paste waits for the redacted image

Check: a screenshot taken with Win+Shift+S and pasted within one second arrives redacted.

## M4 - v0.1 release (weeks 11-12)

status: not started

- [ ] Installer, plus an application for free open-source code signing (SignPath Foundation)
- [ ] README with a demo GIF and published accuracy numbers (crediting the ScreenLeak benchmark)
- [ ] Release on GitHub, then winget
- [ ] Launch posts

Check: a fresh Windows PC installs it and the demo works without reading any docs.

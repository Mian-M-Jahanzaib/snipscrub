# Plan

Milestones run in order; each ends at its check. Target: v0.1 by the end of March 2027. Why things are the way they are: [decisions/](decisions/).

## M1 - Prove the risky parts (weeks 1-2)

status: done

- [x] Read text with the built-in Windows OCR from Rust (`crates/core`, read step)
- [x] `snipscrub ocr` prints what was read, with word boxes (`--crop` reads part of an image)
- [x] Measure how much sensitive text the OCR reads correctly on the 30-image sample (`eval`)
- [x] Decide whether Windows OCR is good enough or PaddleOCR is needed: [0008](decisions/0008-windows-ocr-with-second-pass.md)
- [x] Second read pass: find text areas the first pass skipped, re-read them cropped at 2x ([0008](decisions/0008-windows-ocr-with-second-pass.md))
- [x] Generated test set: 200 Windows-style screenshots (editors, terminals, mail, chat, browser pages, spreadsheets, Notepad) with fake data, light and dark themes, 1x to 2x scaling (`eval`, `generate`)
- [x] Code fonts: Windows OCR skips or garbles glued `KEY=value` text in Cascadia Mono and Lucida Console, so PaddleOCR's line model reads what it skipped and the parts of lines that may hold secrets ([0009](decisions/0009-line-model-for-code-text.md))
- [x] First rules: emails, keys of known formats and private keys, matched by shape after look-alike cleanup (`—` to `-`, `Ø` to `0`) ([0010](decisions/0010-rules-match-shapes-in-joined-text.md)); `snipscrub scan` lists what they find
- [x] A minimal Tauri tray app builds and runs (`app`), and its web view makes no connection of its own ([0011](decisions/0011-the-window-is-local-and-leaves-nothing-behind.md))
- [x] Test screenshots of real Windows apps with fake card numbers and IP addresses (the sample has none)

Check: decisions 0008 and 0009 are accepted, and the first rules find most emails and keys in the sample.

Last measured: with the rest of the pipeline, under M2.

## M2 - Core library and command-line tool (weeks 3-6)

status: done

- [x] All v0.1 detectors ([0004](decisions/0004-v0-1-detects-a-short-list.md)), one file each, copied from a template: more key formats ([0018](decisions/0018-known-formats-are-a-table.md)); IP addresses, card and phone numbers ([0012](decisions/0012-numbers-count-by-shape-and-context.md)); passwords, logins in URLs and the user's own words ([0013](decisions/0013-names-give-secrets-away.md)); cells of tables ([0016](decisions/0016-a-column-tells-what-its-cells-hold.md))
- [x] Find the rest of a value that wraps onto the next row ([0019](decisions/0019-rows-that-wrap-are-read-together.md))
- [x] Find secrets in commands, links, code and sentences, not only by their name ([0020](decisions/0020-a-line-can-say-theres-a-password.md))
- [x] Burn: solid fill plus fresh PNG ([0005](decisions/0005-solid-fill-redaction.md))
- [x] Verify: read the output again and confirm nothing covered is readable ([0015](decisions/0015-look-again-until-nothing-shows.md))
- [x] `snipscrub clean` (`scan` came with the first rules)
- [x] Eval reports detection accuracy and false alarms (`snipscrub-eval detect`), and false alarms in plain text (`text`, [0017](decisions/0017-test-rules-on-what-they-werent-made-for.md))
- [x] CI on GitHub Actions (`.github/`): tests, clippy, and a check that no networking library is in the build ([0007](decisions/0007-no-network-access.md)); since M3 also the finished app on a real desktop, and since M4 the installer on Windows 10

Check: eval numbers meet the bar set in M1, and CI is green.

Last measured (2027-01-01, 1x, both passes with the line model):

| | ScreenLeak sample | generated set 1 | generated set 9 |
|---|---|---|---|
| screenshots | 30 | 200 | 400 |
| labeled v0.1 values | 48 | 1,760 | 3,368 |
| read exactly | 90% | 88% | 90% |
| read exactly or with a few wrong characters | 100% | 99% | 98% |
| average similarity | 0.996 | 0.993 | 0.993 |
| skipped | 0 | 1 | 0 |
| covered by the rules | 100% of 39 | 99% | 99% |
| look-alikes the rules mark | none labeled | 1 of 908 | 1 of 1,411 |
| look-alikes hidden by `clean` | none labeled | 1 of 908 | 1 of 1,411 |
| still show after `clean` | 0 | 0 | 29 |
| half hidden after `clean` | 0 | 2 | 14 |
| time to read an image (median / slowest) | 160 / 366 ms | 295 / 2013 ms | 271 / 1626 ms |
| time to clean an image (median / slowest) | 339 / 800 ms | 416 / 2594 ms | 386 / 2199 ms |

- The rules have been fixed for what they missed in the sample and in set 1, but not in set 9. Only set 9 says how they do on screenshots they haven't seen.
- What still shows and the look-alikes were counted again after lines that lack their value got a second reading ([0031](decisions/0031-lines-that-lack-their-value-are-read-again.md)). The other rows are from just before that.
- Set 9 (`generate --seed 9 --count 400`) also has the newer kinds of screens, with values that wrap and with many ways to write a password down ([0020](decisions/0020-a-line-can-say-theres-a-password.md)). Each row of a value that wraps counts as a value, and they're 18 of the 46 the rules miss there.
- Set 1 was made before those (`--seed 1`), and the same seed gives other pages now.
- On battery, the same laptop takes about three times as long: 971 / 7294 ms to read an image of set 1, and 1367 / 8616 ms to clean one.

## M3 - Tray app (weeks 7-10)

status: done

- [x] Clipboard listener: a copied picture with something private in it is swapped for a clean one, and the tray menu brings the original back ([0021](decisions/0021-copied-pictures-are-swapped.md), [0029](decisions/0029-other-programs-finish-copying-first.md))
- [x] A notification with Review and Undo ([0003](decisions/0003-auto-hide-by-default.md), [0027](decisions/0027-the-notice-is-a-window-of-its-own.md))
- [x] Screenshots-folder watcher: one that's only saved, and not copied, is checked too ([0028](decisions/0028-saved-screenshots-are-checked-too.md))
- [x] A saved screenshot is replaced with the clean one, and the user chooses what becomes of the original ([0032](decisions/0032-a-saved-screenshot-shows-what-the-clipboard-shows.md))
- [x] Review window (React): a toggle per item, draw your own box, copy or save ([0022](decisions/0022-the-window-only-gets-painted-pixels.md))
- [x] Keep the web view's crash reports on the PC and delete them, before the review window shows a screenshot ([0011](decisions/0011-the-window-is-local-and-leaves-nothing-behind.md))
- [x] Only one copy of the app runs at a time: starting it again opens the window of the first
- [x] Settings: "Ask me first" mode, the personal word list ([0023](decisions/0023-settings-are-a-file-on-this-pc.md), [0033](decisions/0033-each-of-the-users-words-has-a-field.md))
- [x] Warning about original copies ([0006](decisions/0006-warn-about-original-copies.md), [0024](decisions/0024-the-window-says-where-else-the-original-is.md))
- [x] Experiment: delayed clipboard rendering, so a fast paste waits for the redacted image. It works, so the app does that ([0025](decisions/0025-a-quick-paste-waits-for-the-clean-picture.md))
- [x] Screenshots of the whole desktop: icons aren't painted over as text nobody could read ([0030](decisions/0030-icons-arent-taken-for-text.md))
- [x] Boxes that stop before the words next to them ([0034](decisions/0034-boxes-stop-before-the-words-next-to-them.md))

Check: a screenshot taken with Win+Shift+S and pasted within one second arrives redacted.

Last measured (2026-12-31, GitHub's Windows machine, by pressing the real keys): screenshots taken with PrtScn, Alt+PrtScn and Win+PrtScn arrive redacted if they're pasted 0.4 seconds later or after that. Pasted after 0.15 seconds, one of three was still the original. Win+Shift+S needs somebody who draws the box: tried by hand on a laptop, and pasted right away, it arrived redacted too.

## M4 - v0.1 release (weeks 11-12)

status: in progress

- [x] Start with Windows, with a switch for it in the settings ([0035](decisions/0035-it-starts-with-windows.md))
- [x] The first start opens the window, which says that SnipScrub is on ([0035](decisions/0035-it-starts-with-windows.md))
- [x] An example to try in that window ([0038](decisions/0038-the-first-window-has-an-example.md))
- [x] Installer, with Microsoft's `onnxruntime.dll` next to the program and the licenses of everything in it ([0036](decisions/0036-one-installer-with-everything-in-it.md))
- [x] Package for the Microsoft Store ([0037](decisions/0037-a-package-for-the-microsoft-store.md))
- [x] Tried on other kinds of Windows: Windows 10, ARM processors ([0039](decisions/0039-an-installer-waits-for-the-files.md)), and eight languages ([0040](decisions/0040-letters-that-look-latin-count-as-latin.md))
- [x] README with a demo GIF and published accuracy numbers (crediting the ScreenLeak benchmark)
- [x] A screenshot whose file is deleted goes off the clipboard and out of the window too ([0041](decisions/0041-a-deleted-screenshot-is-forgotten.md))
- [x] Bank account numbers, recovery keys of encrypted drives and codes for signing in are hidden too ([0042](decisions/0042-account-numbers-and-codes-are-hidden-too.md)), and ID numbers of three countries ([0043](decisions/0043-id-numbers-with-a-shape-of-their-own.md))
- [x] A logo that says what the app does
- [x] Newer versions without going online ([0044](decisions/0044-newer-versions-come-from-the-store.md)), and a guide to report mistakes ([report-a-mistake.md](report-a-mistake.md))
- [x] Release on GitHub: [0.1.0](https://github.com/Mian-M-Jahanzaib/snipscrub/releases/tag/v0.1.0), [0.1.1](https://github.com/Mian-M-Jahanzaib/snipscrub/releases/tag/v0.1.1)
- [ ] winget
- [ ] Application for free open-source code signing (SignPath Foundation), which asks for a release first
- [ ] Microsoft Store: the name is reserved, and GitHub makes the package with it. Left are the app's page there and the first version
- [ ] Launch posts

Check: a fresh Windows PC installs it and the demo works without reading any docs.

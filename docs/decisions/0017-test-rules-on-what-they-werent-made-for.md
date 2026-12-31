# 0017 - Test the rules on what they weren't made for

- Status: accepted
- Date: 2026-12-31

## Context

Until now the rules were tried on one generated set of 200 screenshots and on the 30 of the ScreenLeak sample, and fixed for what they missed there. Two things these can't tell:

- **How the rules do on other screenshots.** Once a set's misses are fixed, its score only says that the fixes work.
- **What they mark by mistake.** The generated pages hold look-alikes, but only those someone thought of. Real screens are full of other lines: code about tokens, constants, sums, dates.

## Decision

- **A new seed for every round.** `snipscrub-eval generate --seed <n>`, with a number not used before, gives screenshots nobody has looked at. They're scored before any rule is changed for them, and only that score says how the rules do on new screenshots. Looking at the misses turns the set into one more known one.
- **Public text against false alarms.** `snipscrub-eval text` lays text files out as screens and lists what the rules mark, without any OCR. In the source code and docs of libraries, most phone numbers, passwords and secrets it lists are mistakes, while the emails and addresses are mostly real ones or examples.
- **What gets fixed:** kinds of false alarms that turn up in many files, and misses that are more than a reading error. One odd line in one file isn't worth a rule.

## What the first round changed

These refine [0010](0010-rules-match-shapes-in-joined-text.md), [0012](0012-numbers-count-by-shape-and-context.md) and [0013](0013-names-give-secrets-away.md). [0016](0016-a-column-tells-what-its-cells-hold.md) is from this round too.

- **Emails** cut in two by a gap too narrow for a space are one. One whose `@` was read as a letter is found if it ends in the name of a common mail provider, such as `gmail.com`.
- **Cards:** up to four words after `card`, `visa` and the like, the check digit may be wrong, as one misread digit makes it so.
- **IP addresses:** one of the numbers may be read as letters (`198.51.lee.77`), and a public address that starts with three digits may have lost a dot.
- **Phone numbers:** dates, sums, decimals and digits grouped by `_` aren't one. Nor is `+` with digits that start with a code no country has, such as `+2147483647`.
- **Passwords and secrets:** more of what follows `token =` in code is told from a value: references, fields, types, constants, numbers with a type (`1024u32`). After `==`, which only compares, a value has to look more like a secret.
- **Private keys** may have a line missing, and an editor's line numbers beside them.
- **Pieces of a row** also join when they're less than 1.6 letters apart, since some code fonts have wide letters.

## Results

Set 1 is the one the rules were first made with. The misses of set 2 were fixed in this round. Set 3 was generated after that, and nothing was changed for it.

| Values not covered by the rules | before | after |
|---|---|---|
| set 2, of 1,675 | 41 | 6 |
| set 3, of 1,778 | 39 | 24 |

| Values that still show after `clean` | before | after |
|---|---|---|
| set 2 | 28 | 1 |
| set 3 | 17 | 8 |

Of the 24 in set 3, 12 are covered except for the padding their label includes. Most of the others were misread or read in pieces. No look-alike in either set was hidden.

| Marks in public text | before | after |
|---|---|---|
| passwords and secrets | 9,115 | 333 |
| phone numbers | 444 | 95 |
| emails | 8,408 | 7,870 |
| the rest: IP addresses, card numbers, logins in URLs, keys | 1,231 | 1,253 |

That's 9.8 million lines in 30,738 files: the Rust and npm packages this repo builds with, and the libraries and docs that come with Python, Git, Perl, Vim and npm.

## Consequences

- The rules did worse on set 3 than on the set they had just been fixed for. A score on a known set should always say so.
- `text` can't show what a misread word is taken for. Only images can.
- Every generated set comes from the same page templates. A new seed changes the values, fonts, sizes and colors, not the kinds of screens. Those need new templates, and in the end screenshots of real apps.
- A change to a template changes what a seed gives, so scores from before and after one can't be compared, unless the older set was kept.

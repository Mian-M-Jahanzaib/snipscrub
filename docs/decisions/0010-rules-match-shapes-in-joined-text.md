# 0010 - Rules match shapes in cleaned, joined-up text

- Status: accepted
- Date: 2026-12-31

## Context

The detect step gets the read step's lines of words ([0008](0008-windows-ocr-with-second-pass.md), [0009](0009-line-model-for-code-text.md)) and marks what to hide; v0.1 starts with emails and keys of known formats ([0004](0004-v0-1-detects-a-short-list.md)). 0008 settled that rules match a secret's shape after look-alike cleanup; this says how. The words aren't tidy text. Windows OCR splits glued code into words at its symbols (`KEY` `=` `value`) and long codes at narrow letters (`sk_l` `i` `ve_...`), yet a UI font's real spaces leave gaps just as small. Passes read one row in pieces (`...KEY=SG` from one, `.ZRr9...` from the other), and a piece can start with the edge of the letter before it, read again (`i.ZRr9`). Characters come back as look-alikes (`—` or `¯` for `-`, `Ø` for `0`, `l` for `I`), and `_` gets lost or read as a space.

## Decision

- Rules read runs of text: a line's words, joined with the pieces other passes read right beside them on the same row. Two words join with no space when OCR split glued text (a gap under 0.15 line heights, or under 0.5 with a symbol at the split); with a soft space when the gap is under 0.5 with letters or digits on both sides; with a space otherwise. The line model's own spaces stay, and so does the space around a dash standing alone (`Inbox - Mail`): in the generated set, a lone dash never fell inside a value.
- Look-alikes are cleaned one character for one, so every character still maps back to its word and box.
- Rules match a value's shape, not exact text: a known prefix, matched loosely (a letter in either case or as its look-alike, `_` and `-` as either or a space), then a run of the characters such a key is made of, with a length a few under the usual. Key rules read across soft spaces unless an ordinary word follows, skip a thin letter where two pieces of a row meet, and read across one space where `_` was lost if the key is too short without what follows. The email rule takes a soft space as a space.
- The formats: AWS access key IDs, GitHub, GitLab, Stripe, Slack tokens and webhooks, `sk-` keys, Google API keys, SendGrid, npm and Shopify tokens, JSON web tokens, SSH key fingerprints (the ScreenLeak sample labels them as secrets), and private keys in PEM form. Publishable and masked keys (`pk_live_`, `sk_live_...4242`) don't have the shape, so they stay.
- A private key's body is covered as one block, from its first line down to its last and as wide as the widest, so lines the OCR missed or half-read in the middle are covered too. Its left edge is five characters before `BEGIN`, as OCR often drops some of the dashes.
- The rules are matchers written by hand, one file each in `crates/core/src/detect/`, not regular expressions: they work on soft spaces, look-alike classes and characters that map back to boxes, and need no new dependency.

## Results

Measured with `snipscrub-eval detect` on the readings saved by `snipscrub-eval ocr` (first pass at 1x, both passes with the line model). A value counts as covered when the boxes cover 90% of its width or more.

| | generated set | ScreenLeak sample |
|---|---|---|
| values of the kinds these rules find | 719 | 33 |
| covered | 98% | 97% |
| marks on look-alikes (versions, hashes, masked keys...) | 0 | 0 |
| marks where nothing is labeled | 0 | 0 |
| time for the rules per image (median / slowest) | 0.5 / 2.4 ms | 0.3 / 0.8 ms |

In the generated set, emails 98% of 413, keys 97% of 131, JSON web tokens 96% of 47, private key lines 100% of 128. In the ScreenLeak sample, emails 22 of 22 and secrets 10 of 11; the one left has no known format. Of the 15 values the rules miss in the generated set, 10 lie in areas the read step flags for review; the rest were read too wrongly to undo (`@` read as `a`), and one wasn't read at all.

## Consequences

- A key with no known format isn't found, nor is a secret only its name gives away (`PASSWORD=...`): those come with the rest of the v0.1 detectors in M2.
- In a narrow font, a key rule may also cover a short word after the key; a word too many covered is the cheaper mistake.
- A value wrapped onto a second row is found only as far as the first row goes.
- An email whose `@` OCR read as another character isn't found. Guessing the `@` back would mark ordinary words.
- The rules were tuned on these two sets. Screenshots of real apps (planned for M1) may need changes; the detect report lists every miss and every mark that isn't on labeled text.
- The eval now also labels text cut off by an edge (a truncated email in a mail list, the last line of a key at the bottom of an editor) with the part shown. Marks there count as on labeled text, but such text isn't scored.

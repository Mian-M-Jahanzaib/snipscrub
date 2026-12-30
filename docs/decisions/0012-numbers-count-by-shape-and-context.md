# 0012 - Numbers count by their shape and what's around them

- Status: accepted
- Date: 2026-12-31

## Context

v0.1 also hides IP addresses, card numbers and phone numbers ([0004](0004-v0-1-detects-a-short-list.md)). Unlike keys, these have no prefix that gives them away, and a screen is full of numbers that look like them: versions (`5.12.4.169` could be an address), order numbers, dates, prices, ids. The OCR makes it harder: a zero with a slash or a dot in it comes back as `e`, `o`, `@`, `6` or `8`, dots get lost in small fonts (`192168.4.17`), and long numbers come back in pieces.

## Decision

- **Cards** need three things: the first digits of a card network, the length of its cards, and the right check digit (Luhn). They may be split only where cards are (4-4-4-4, or 4-6-5).
- **IP addresses** are four numbers with dots between them. What tells them from versions:
  - Starting with 10 or more, it's an address, unless a word like `version` or `release` is right before it or letters touch it (`v10.4.2.1`, `15.2.0.1-beta`).
  - Starting with 1 to 9, it's a version, unless something says address: a word like `ip`, `host` or `from` right before it, `user@`, `//`, a port or a prefix length.
  - `127.0.0.1`, `0.0.0.0`, netmasks and whole networks (`10.0.0.0`) stay, as they say nothing about anyone.
  - An address whose dots were lost counts only in the ranges of private networks (`10.`, `172.16.` to `172.31.`, `192.168.`).
  - IPv6 addresses count when they start like one in use (`2`, `3`, `fe80`, `fd`), as `a::b` is also how code writes names.
- **Phone numbers** count in the shapes people write them: with `+` or `00` and a country code, North American with brackets, dashes or dots, and national ones with a leading 0 in groups. Any other row of seven digits or more counts only right after a word like `phone` or `mobile`.
- Look-alike letters count as digits, as long as most of the number was read as digits.
- Pieces of a row that different passes read join up when they're less than one line height apart, up from half: a space between two groups of digits is wider than that half. Columns are further apart.

## Results

Measured with `snipscrub-eval detect` on the saved readings, as in [0010](0010-rules-match-shapes-in-joined-text.md).

| | generated set | ScreenLeak sample |
|---|---|---|
| IP addresses found | 98% of 433 | none labeled |
| card numbers found | 99% of 148 | none labeled |
| phone numbers found | 100% of 246 | 100% of 6 |
| marks on look-alikes | 1 | 0 |
| marks where nothing is labeled | 1 | 0 |

The two cards missed weren't read at all, nor were five of the seven addresses. The mark on a look-alike is `127.0.0.1`, which the OCR read as `$27.0.0.i`. The one where nothing is labeled is right: an IPv6 address the generated page shows without a label. All rules together take about 0.3 ms per image, 2 ms at most.

Another 12 addresses, in the generated console pages, count as found but not covered (75 to 80%). Their labels include the padding of the chip around the text; the boxes cover all of the digits.

## Consequences

- The generated set can't judge the rule for versions: its versions always start with 1 to 9 and its addresses never do. That rests on unit tests until there are screenshots of real apps.
- A public address that starts with 1 to 9, alone in a table, isn't found. A version that starts with 10 or more, with nothing to say so (`Oracle 12.2.0.1`), is hidden: the cheaper mistake.
- A phone number in a shape not listed here, with no word before it, isn't found.
- Bank account numbers, tax and passport numbers aren't in v0.1. International bank account numbers would be the easiest to add, as they have a checksum too.

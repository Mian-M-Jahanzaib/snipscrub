# 0019 - Rows that wrap are read together

- Status: accepted
- Date: 2026-12-31

## Context

A key is often longer than the window is wide. A terminal breaks it where the row is full, in the middle of a word if need be. An editor or a mail breaks a row at a space or after a dash.

The rules read one row at a time ([0010](0010-rules-match-shapes-in-joined-text.md)). They hid the first part of such a value and left the rest, or missed both, when neither part looked like anything by itself. On the generated screens that have such values (set 4), they covered 84 of 116 first rows and 7 of the 140 rows after them.

## Decision

- **Which rows go together.** A row goes on in the one below if it ends at the window's edge: if the next row's first word wouldn't have fit there. The edge is where the longest row above or below it ends. The next row starts where this one does, or further left where the window's text does.
- **The same rules read them as one text**, in `crates/core/src/detect/wrap.rs`: once with nothing in between, for a word broken in the middle, and once with a space.
- **This only adds.** Each row is still read by itself, and what's found there stays.
- **A value goes on only in what looks like its rest.** An image doesn't say which rows go on: one may only look full because no other is longer. So the value ends before a row that starts like a new line (a date, a prompt, `NAME=value`, a quote) or with ordinary words.
- **Addresses and numbers** are one across two rows if the first part isn't one by itself, or if the rest can only be more of it, like `m.au` after `lena@example.co`. A phone or card number also needs words around it, and no other number beside it, as in a table of numbers.
- **Names.** A value on the next row belongs to the name that ends this one, as before ([0013](0013-names-give-secrets-away.md)), and may now go on itself. Where a secret shows up again without its name, it's found across rows too.
- **In the painted image** ([0015](0015-look-again-until-nothing-shows.md)), rows are read together too, so what's left of a value on the next row is found. But a name at the end of a row takes nothing from the next one there, as its own value may be painted over.

## Results

The rules were made with sets 1 to 4 at hand. Set 5 (`generate --seed 5 --count 340`) is new, and nothing was changed for it. A value that wraps counts once for each of its rows.

| Values not covered by the rules | before | after |
|---|---|---|
| set 4, of 3,027 | 213 | 65 |
| set 5, of 3,080 | 248 | 87 |

| Rows of values that wrap, covered | before | after |
|---|---|---|
| set 4, first rows, of 116 | 84 | 113 |
| set 4, rows after them, of 140 | 7 | 125 |
| set 5, first rows, of 147 | 114 | 143 |
| set 5, rows after them, of 168 | 5 | 137 |

| Values that still show after `clean` | before | after |
|---|---|---|
| set 4 | 198 | 50 |
| set 5 | 239 | 75 |

In none of the sets do the rules mark anything by mistake that they didn't mark before. In 9.8 million lines of public text ([0017](0017-test-rules-on-what-they-werent-made-for.md)), they mark 9,571 things instead of 9,561.

## Consequences

- The last few letters of a value stay if they could be a word, as in a key that ends in `tics`. So does the rest of a password that goes on in plain words, unless it's in quotes.
- Two rows that don't belong together may be taken for one text, and a word too many hidden. That's the cheaper mistake.
- A new rule gets this without doing anything. Only one whose values can have a space in them has to be added to `WITH_SPACES`.
- This closes two gaps: a value was found only as far as its first row goes ([0010](0010-rules-match-shapes-in-joined-text.md)), and an own word on two rows wasn't found ([0013](0013-names-give-secrets-away.md)).
- The rules take about 1.4 times as long. That's still under a hundredth of the time it takes to read an image.

# 0034 - Boxes stop before the words next to them

- Status: accepted
- Date: 2027-01-01

## Context

Each box gets some room on every side, as the soft edges of letters stick out of the OCR's boxes ([0015](0015-look-again-until-nothing-shows.md)). Where lines are close to each other, that room is where the next line is. In six generated sets, boxes cut into 2,992 of the 3,760 words that stood in their room, and took a tenth of the letters or more from 1,165 of them. Two hidden lines cut into each other too: whoever shows one of them again gets it with its edge missing.

Less room for all boxes is no way out: bits of hidden values stick out then.

## Decision

A box still takes the room of [0015](0015-look-again-until-nothing-shows.md), but no more than half of the gap to a word next to it (`crates/core/src/room.rs`). It needs to be sure that what it leaves out is that word's, and not the hidden text's:

- Something was read there: a word of its own, beside the hidden text or in the line above or below.
- There's a gap between the two: rows or columns of pixels with nothing but the color behind the text in them. It's looked for from the word back to the hidden text, so whatever comes before the gap is covered, like the tail of a `g`.
- Beside the text, the gap is at least a fifth as wide as the word is tall. A narrower one may be between two letters of the hidden text, if its box is a bit off.

In all other cases the box takes all the room, as before: on a photo, where letters touch, or next to something nobody read.

Ending in the middle leaves the same air on both sides. Right at the next word, it looked squeezed.

A box around an area nobody could read is made the same way.

## Results

In six generated sets with 14,188 values that are hidden:

| | before | now |
|---|---|---|
| words in the room of a box that it cuts into | 2,992 of 3,760 | 124 |
| of these, a tenth of the letters or more | 1,165 | 36 |
| words next to a box that it cuts into or leaves one pixel | 5,204 of 7,942 | 176 |

- In four of the values, more pixels show than before. All of them belong to the line above, which isn't hidden and was cut before.
- With all boxes moved by 15% of a line's height, or made narrower by 20% of it on both sides, 3 to 10 values have more pixels showing than before.
- Finding the gaps takes less than a millisecond per screenshot.

## Consequences

- The words still cut are mostly a quote or a colon right at the hidden text, without a gap.
- Where lines are close, a box is lower than before, so it tells a little more about how tall the letters are. How long the text is, it has always told.

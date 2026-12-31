# 0015 - Look at the painted image again until nothing shows

- Status: accepted
- Date: 2026-12-31

## Context

Every redacted image is read again before it's handed over ([0005](0005-solid-fill-redaction.md)). That left open how much to paint around a value, what happens when the second reading finds something, and how to keep reading twice from taking twice as long.

## Decision

**Painting**

- Each box gets 20% of its height and 2 more pixels of room on every side. The OCR's boxes fit the text so tightly that the soft edges of letters stick out.
- Boxes are a mid gray (`#6E7681`), which stands out on light and dark windows alike.
- It happens on a copy of the screenshot, laid on white first: text can hide in the colors of see-through pixels.
- The new PNG holds the colors and nothing else.

**Looking again**

- The painted image is read again and the rules run on it. What they find is painted over too, and it's looked at again, up to four times. If something still shows after that, there's no image, only an error. So the rules find nothing in any image that comes out.
- One rule stays out of it, the one that finds a value beside or below its name ([0013](0013-names-give-secrets-away.md)). Its values are painted over by then, so it would take whatever comes next for them.
- Every painted box must hold one color.

**Finding more the first time**

- A password or other secret found by its name is looked for in the rest of the screenshot too, where it may stand without the name, as in a log. It has to have 6 characters or more, with a letter and a digit or sign among them, so an ordinary word such as `postgres` isn't hidden everywhere.

**Areas nobody could read**

- They may hold anything. `clean` in the library returns them, so the app can ask. The command can't ask, so it paints them over unless told not to (`--keep-unreadable`).

**Time**

- While one screenshot is cleaned, the line model's reading of every strip of it is kept, by the strip's size and a hash of its pixels, so it isn't read twice. Painted boxes count as known. All of that is dropped with the screenshot.

## Results

Measured with `snipscrub-eval clean`, which cleans every image and looks at the pixels of the result.

| | generated set, 200 images | ScreenLeak sample, 30 images |
|---|---|---|
| labeled values | 1,760 | 39 |
| hidden | 1,758 | 39 |
| half hidden | 2 | 0 |
| still show | 0 | 0 |
| look-alikes hidden for nothing | 1 of 908 | none labeled |
| areas nobody could read, painted over | 25 | 2 |
| time per image (median / slowest) | 408 / 2694 ms | 275 / 585 ms |

- The two half hidden values can't be read either: what's left there is the green frame around a selected cell.
- The second reading found one value the first had missed, a card number that the OCR had stuck to the next word. The rule has learned that since. No image needed a third reading.
- With less room around the boxes, or none, bits of 12 to 57 values stuck out. More room changed nothing.

## Consequences

- What no rule knows still shows: an ordinary word used as a password in a sentence, or a name that isn't on the user's list.
- A box is about as wide as the text under it, so it gives away how long that was. This says nothing about a random key, but it could help someone guess a name from a short list.
- Four looks are more than any image needed so far. The limit is there to end the loop, not to be reached.

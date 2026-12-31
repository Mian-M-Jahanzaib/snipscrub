# 0030 - Icons aren't taken for text nobody could read

- Status: accepted
- Date: 2027-01-01

## Context

What looks like a line of text but can't be read may be a secret. So the read step flags it ([0008](0008-windows-ocr-with-second-pass.md), [0014](0014-look-for-skipped-text-line-by-line.md)), and the app paints over it if there's something private in the same picture ([0021](0021-copied-pictures-are-swapped.md)).

Icons have sharp edges too, as letters do. A row of them, like the ones by the clock, looks like a line of text. So do the desktop's icons, the arrows on them, and grass on the wallpaper. The generated test sets show single windows, which have few icons. On GitHub's Windows machine, the app checked its first screenshots of a whole desktop: it hid the five secrets, and four rows of icons with them. The notice said "9 things".

## Decision

An area nobody could read is flagged only if one of these is true:

- **It has letters in it.** The line model makes out at least four letters or digits, however unsure it is of them. In an icon it sees one or two.
- **It has a long piece in it** with no gap wider than a space, at least five times as wide as the area is tall. Icons are further apart than words. This is for lines of a chat beside somebody's picture: they can be one area, and then the model may see nothing but the initials in the picture. One such line had a card number in it.

Areas that are too short to hold anything private still don't count, as in [0008](0008-windows-ocr-with-second-pass.md).

## Results

| areas flagged | before | now |
|---|---|---|
| 60 made-up desktops, with the icons and wallpapers that come with Windows | 400 | 25 |
| 110 made-up desktops with a window open, after `clean` | 632 | 62 |
| 24 screenshots of GitHub's desktop | 74 | 0 |
| generated set 1, 200 windows, after `clean` | 25 | 1 |
| generated sets 8 and 9, 800 windows, after `clean` | 110 | 15 |

- The one in set 1 is the line with the card number.
- Of 1,476 made-up secrets that are hard to read (small, pale, blurred, struck through), 29 were flagged before, and 28 are now.
- After `clean`, one more thing shows in set 8, and one on the desktops with a window: a `=` on a row of its own, the end of a key.

## Consequences

- Most of what's still flagged for nothing is reeds and treetops in photos.
- Each area the model hasn't read yet is read once more, which takes a few milliseconds.
- Short lines in an alphabet the line model doesn't know are flagged less often: 64 of 192 made-up lines, down from 101.

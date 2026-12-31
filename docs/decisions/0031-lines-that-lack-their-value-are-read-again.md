# 0031 - Lines that lack their value are read again

- Status: accepted
- Date: 2027-01-01

## Context

The line model reads again the parts of a line that look like a key, a setting or an address ([0009](0009-line-model-for-code-text.md)). A short password looks like none of these, and neither does a card number, so there Windows OCR had the last word.

In the terminal's own font at its usual size, `Card: 4242 4242 4242 4242` became `Card: u2U2 4202 0202 0242`. In small code fonts, `Password: Kettle-4711` can turn into `Passinrd: Kettle-4711`, and no rule knows that name. Other lines went wrong in the same way: `Dolphin77` was read as `Dolphin"`, `API key:` as `API key.`, and `PASSWORD=Harbor!529` as `PASSWORD-Harbor ! 529`.

## Decision

A line lacks its value if no rule finds anything on it, but one of these is true:

- It has the name of a secret, or says that a card number, a phone number or an IP address follows, and then a sign and more text. For the three numbers, there has to be a digit in it.
- A word on it is much like a long name of a secret: `password`, `passwort`, `passcode`, `passphrase`, `secret` or `token`, with at most two in five of the letters changed, left out or put in. The value may be on another line, so nothing has to come after such a word. If something does, it has to start with a sign or have a digit in it.
- Four words in a row have four characters each, and at least 10 of the 16 are digits.

The line model reads the whole line again. Its reading only counts if it's as sure of it as [0009](0009-line-model-for-code-text.md) asks for, and if a rule then finds something on the line, or if the name is right now. So this can add to what's found, but never take anything away.

A line that goes on in something painted over isn't read again: what it lacked is hidden already.

## Results

- 2,880 made-up values: twelve ways to write a password or key down, in eight fonts, ten sizes and three color schemes. 7 still show after `clean`, instead of 45.
- Seven private values in the two code fonts, drawn by Windows as Notepad and the terminal show them, at 100% to 200% (30 pictures): none is missed. Before, the card number was in two of them.
- Generated set 9: 29 of 3,368 values still show, instead of 33. In set 1 and the ScreenLeak sample, there was nothing left to find. In none of the three is another look-alike hidden.
- 30 screenshots of set 1 take as long as before, 15 seconds in all.

## Consequences

- The read step now asks the rules about a line. Until now, it didn't know them.
- If another name is misread (`pwd`, `API key`), that isn't noticed. Short names are too much like ordinary words.

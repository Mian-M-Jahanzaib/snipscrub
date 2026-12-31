# 0016 - A table's column tells what its cells hold

- Status: accepted
- Date: 2026-12-31

## Context

The rules look at one run of text, or at a value and the name beside or above it ([0012](0012-numbers-count-by-shape-and-context.md), [0013](0013-names-give-secrets-away.md)). Tables break that in two ways:

- The name is a header, often many rows up, and what's under it may have no shape of its own: `k2h8#Qx9` under `Password`, `2125550142` under `Mobile`.
- When the OCR garbles one cell, nothing in it says what it was, although the cells above and below do: `10217 4592` between `10.86.250.15` and `10.4.0.7`.

## Decision

- **Garbled cells.** Three values or more of one kind (emails, IP addresses, card or phone numbers) with the same left edge are a column. A cell between them, or up to one and a half rows beyond them, that no rule marked is marked too if it looks like them: about as many digits, or for emails a word with a dot in it.
- **Headers.** What's under a header that names a secret, a phone or card number or an IP address is marked, however far down, if it's in a table: there are other headers on the row, and something under them beside the value.
  - Numbers often line up on the right. So what's alone on its row between the header and the next one counts, too.
  - Phone and card numbers need about the right number of digits, but no shape and no check digit.
  - Under a name for secrets, at least half of the cells must look made up (letters with digits or signs). A column called `Password` may also say `expired` or `never`.
- Only the places of the words count. No lines, borders or apps are recognized.
- The second look at a painted image ([0015](0015-look-again-until-nothing-shows.md)) leaves this out, as it does names beside values: once the values are painted over, a header would take the next text for them.

## Consequences

- A table without headers is only covered where the values have a shape.
- A column of passwords that are all ordinary words stays, as does one whose header isn't on the screenshot.
- A cell under `Phone` that holds an order number of 7 to 15 digits is hidden: the cheaper mistake.

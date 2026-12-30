# 0004 - v0.1 detects a short list of types, with rules only

- Status: accepted
- Date: 2026-12-30

## Context

"Everything sensitive" is not a buildable target for a first release. The types developers leak most often in screenshots have exact formats that pattern rules catch reliably, while names, addresses and faces need machine-learning models.

## Decision

v0.1 detects only:

- API keys and tokens with known formats, private keys, JWTs
- password lines in `.env`-style text, database URLs containing a password
- emails, phone numbers, card numbers (checked with the Luhn checksum), IP addresses
- the user's own word list

All of these use rules (patterns plus checksums): no machine-learning model decides what is sensitive. (Reading the text does use one, since [0009](0009-line-model-for-code-text.md).)

## Consequences

- Smaller, faster, easier to test; nothing to download besides the app.
- Names, addresses, faces and notifications wait for a later release, which will add local models.

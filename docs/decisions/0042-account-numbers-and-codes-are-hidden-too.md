# 0042 - Account numbers and codes are hidden too

- Status: accepted (adds to [0004](0004-v0-1-detects-a-short-list.md))
- Date: 2027-01-01

## Context

v0.1 promised a short list. Some things that aren't on it are just as private, have a shape of their own, and are in screenshots of bank pages, messages and settings: bank account numbers (IBAN), the keys BitLocker gives out to recover an encrypted drive, codes for signing in, and the code on the back of a card.

## Decision

Rules look for those too, in the same way as for everything else:

- **Bank account numbers** start with a country and two check digits, and each country has a length of its own. The whole number adds up, so one look is enough to tell it from an order number or an ID. If a digit was misread, it doesn't. Then it still counts if a word like `IBAN` or `account` is in front, or if it's written in groups of four.
- **Recovery keys** are groups of six digits with dashes between them. Four groups are enough, as the rest may be in the next line.
- **Codes for signing in** only count with their name: `Backup code: ...`, `482913 is your verification code`, `Your ... code is 4829`. A number by itself doesn't say what it is.
- **The code of a card** counts right after `CVC` or `CVV`.

## Consequences

- On 48 drawn pictures with made-up ones, in eight fonts and three sizes, the whole chain found 186 of 192 bank account numbers, all 24 recovery keys, 204 of 216 codes for signing in, and 41 of 48 card codes. Most of those it missed are in small letters that the OCR misreads.
- Nothing else is hidden that wasn't before: not in the test sets with their look-alikes, and close to nothing in thousands of files of public code and docs.
- A code in an authenticator app stays, as there's no word next to it that says what it is.
- Account numbers of countries without an IBAN, such as the US, aren't looked for.

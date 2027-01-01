# 0043 - ID numbers with a shape of their own are hidden

- Status: accepted (adds to [0004](0004-v0-1-detects-a-short-list.md))
- Date: 2027-01-01

## Context

The number on an ID card stands for one person for life, and is asked for in forms, chats and letters. Every country writes its own in another way. Many are just a row of digits, like an order number.

## Decision

Three of them are hidden now, as hardly anything else is written like them:

- Pakistan's CNIC: `35202-1234567-1`
- the Social Security number of the US: `219-09-9999`, except for those that nobody can have
- Brazil's CPF: `123.456.789-09`, if its last two digits fit the rest

Without the signs, they count after their name: `CNIC 3520212345671`. More countries go into the same table (`crates/core/src/detect/id_number.rs`), if theirs has such a shape or adds up.

## Consequences

- In 18 drawn pictures with made-up ones, the whole chain found 85 of 90. Nothing else was hidden in those, in the test sets, or in thousands of files of public code and docs.
- ID numbers of other countries still show, and so does a passport number. Somebody can put their own on their list of words.

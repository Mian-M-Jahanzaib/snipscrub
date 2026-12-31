# 0020 - A line can say there's a password without naming it

- Status: accepted
- Date: 2026-12-31

## Context

The rules know a secret by its format ([0018](0018-known-formats-are-a-table.md)) or by the name before it ([0013](0013-names-give-secrets-away.md)). Much of what developers have on their screens has neither: `mysql -u root -phunter2`, `net use Z: \\nas\files /user:dana hunter2`, `server.login("dana", "hunter2")`, a link that resets a password, a row of values in SQL. In a list of 178 such secrets, written from what other tools take, the rules missed 90.

There are too many tools, functions and languages to know them all.

## Decision

- **Tables for what's common.** `command.rs` holds one line for each option (`mysql -p...`), each place (`net user dana ...`) and each function (`login("dana", ...)`) that takes a password. Nothing has to look like one there: even a plain word counts.
- **Links.** Whoever has a signed link, or one that resets a password, can use it. `link.rs` knows such parameters (`sig=`, `code=`) and paths (`/reset-password/...`), and hides the long random part after them. It also hides a token in a user's place, where Git often keeps one (`https://<token>@git.example.com/...`). The rest of the link stays, to show where it goes.
- **SQL.** In `INSERT INTO users (name, password) VALUES (...)`, the column's name says which values are secrets (`insert.rs`).
- **Logins noted down.** `noted.rs` finds the password in `admin / Winter2026!`, `creds: dana:...` and `dana@example.com / ...`, and `login.rs` the one in a line of `.pgpass` or in the text of a Wi-Fi code.
- **More sentences.** A password now also comes after `the password was`, `is now` and `should be`, not only after `is`. A PIN or a passcode may be all digits. Words that only describe a password stay: `Base64-encoded`, `12-digit`.
- **More languages.** The names for a password now include those in Dutch, Swedish, Polish, Czech, Turkish, Russian, Chinese, Japanese and others, and what Windows calls a Wi-Fi password (`Key Content`) in a dozen languages.
- **For the rest, how a value looks and what its line speaks of.** `near.rs` runs last, and only on what no other rule knows. The less a value looks like a password by itself, the more the line has to say:

  | The value looks like | for example | What the line needs |
  |---|---|---|
  | nothing but a password | `Falcon#28indigo`, `wL56?w6clRm` | nothing |
  | a password | `Winter2026!`, `S3cure!Pass`, `Fjord30Meadow` | a word such as `password`, `login`, `user`, `server`, `key` or `wifi` |
  | an id or a version | `kQ4xPz81Lm`, `amber81-timber` | a word for a password or a login right before it, or one of the words above anywhere before it, and quotes |
  | a project's ticket | `Willow.Canyon#63` | a word for a password right before it, or one of the words above anywhere before it, and quotes |
  | a server's name | `willow-canyon-63` | a word for a password before it, and quotes |
  | a user's name | `BlueFalcon77` | a word for a password or a login before it, and quotes |

- **Rows that wrap, and rows in pieces.** What one row says counts for the next one too, if the text goes on there ([0019](0019-rows-that-wrap-are-read-together.md)): `getConnection(url,` and then `"dana", "hunter2-prod")`, or `I set your new password to` and then `Winter2026!`. The same goes for two pieces of one row that the OCR read apart. A label may say who the value below it is for: `password for Grace:`.
- **Narrow spaces.** In the fonts of windows and messages, the space after a sign can be so narrow that it was taken for none ([0010](0010-rules-match-shapes-in-joined-text.md)): `Password for Mei: hunter2` became `Password for Mei:hunter2`. So the rules read a row once more, with a space wherever the gap is at least 0.7 times as wide as the row's usual one. This only adds to what's found.
- **Passwords in pieces.** The OCR may also put a space inside a password. It's still one if the whole looks like one and no piece is a word: `Rapi dFa1 con5834*`.
- **What only looks like a value.** After `sudo passwd`, the next row's prompt isn't the password. In a column of passwords ([0016](0016-a-column-tells-what-its-cells-hold.md)), `Expires in 14 days` isn't one either. But if two cells there can be nothing else, the plain words around them count too.
- **After painting,** the second look ([0015](0015-look-again-until-nothing-shows.md)) knows what's hidden already. A name whose value is painted over right behind it doesn't take the next word for its value.

## Results

Before anyone had looked at what's missed in them, as [0017](0017-test-rules-on-what-they-werent-made-for.md) asks for:

| not found | before | after |
|---|---|---|
| secrets in a list of 178 commands, links, calls and sentences | 90 | 49 |
| the same in a second list of 171, from the manuals of other tools | 70 | 19 |
| values on 400 new generated screenshots, set 7, with many ways to write a password down | 262 of 3,474 | 87 of 3,474 |

On set 7, 93% of the passwords are covered, up from 66%, and 23 marks are where nothing is labeled, down from 31.

What the first look at each of these showed is fixed since, and so is what set 8 (`generate --seed 8 --count 400`) showed after them. Set 9 (`--seed 9`) was made last, and nothing was changed for it: the rules miss 46 of its 3,368 values, instead of 220, and cover 97% of the passwords, up from 69%. 6 marks are where nothing is labeled, down from 16.

In 9.8 million lines of public text, the rules mark 9,604 things instead of 9,560. Most of the new ones are passwords in manuals and tests, or random text in test data. In return, 62 numbers of constants such as `ERROR_WRONG_PASSWORD = 1323` aren't marked any more.

## Consequences

- A new tool or function is one more line in a table in `command.rs`.
- An ordinary word stays if only an unknown command says it's a password: `sometool dana swordfish`. So does a short one, such as `B@$1l88`.
- On a line that speaks of a login, a name with a number in it may be hidden for nothing. That's the cheaper mistake.
- The rules take about twice as long, 2 ms for most images. Reading an image takes about a hundred times that.
- Codes for logging in with a second factor, and the keys behind them, aren't looked for yet. v0.1 doesn't promise them ([0004](0004-v0-1-detects-a-short-list.md)).

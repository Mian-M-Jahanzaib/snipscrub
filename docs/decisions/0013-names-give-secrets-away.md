# 0013 - A name gives a secret away; how it's written says how sure

- Status: accepted
- Date: 2026-12-31

## Context

v0.1 also hides password lines, database URLs with a password in them, and the user's own words ([0004](0004-v0-1-detects-a-short-list.md)). A password has no shape of its own: `Winter2026!` and `postgres` are both one, and only what's written next to them says so. But most words that come after `password` or `token` on a screen are not secrets: `password reset`, `Password: required`, `token expired`, `password: string`.

## Decision

- **Names.** A secret's name ends in one of a short list of words: `password`, `pass`, `pw`, `secret`, `token`, `api key` and the like. `DB_PASSWORD`, `clientSecret` and `wifi password` all do. Look-alikes and an `_` read as a space don't stop it. The value is covered, the name isn't.
- **How much the value must look like a secret** depends on how it's written:

  | Written as | What counts |
  |---|---|
  | `DB_PASSWORD=value`, or in quotes after `:` or `=` | almost anything |
  | `password: value`, no quotes | it has a digit or a sign, or the line holds nothing else |
  | `the password is value` | it has a digit, or signs no word has (`P@ss`) |
  | `pass value`, `admin 10.0.0.1 / value` | the same, and it's long or mixed |

- **What stays:** masks (`****`), variables (`${DB_PASSWORD}`), places to fill in (`<password>`), code (`config.password`, `getpass()`), paths, and a short list of words such as `required` and `string`.
- **`key` alone** (`partnerKey`, `the staging key, rotate it: ...`) most often names no secret. After it, only a value that looks random counts: 20 mixed characters or more, or 32 hex digits, up to eight words later. Words such as `public`, `hash` and `cache` rule it out.
- **Name and value apart.** Where the OCR lost what's between them, or the text wraps, the value is looked for further right on the row and at the start of the next line.
- **Logins in URLs.** A database URL or connection string with a password is covered whole, as it also says where the server is and who logs in. In a web address only the user name and password are.
- **The user's own words** match in any case and as whole words: `Acme` hides `ACME_URL` and `AcmeClient`, `Ann` leaves `annual` alone. The parts of a phrase may be joined by spaces, dashes, dots, underscores or nothing. `detect` takes the list as an argument, so no caller can forget it; the app's settings will hold it, and `snipscrub scan --words <file>` reads one from a file, as words given on the command line would stay in its history.

## Results

Measured with `snipscrub-eval detect` on the saved readings, as in [0010](0010-rules-match-shapes-in-joined-text.md).

| | generated set | ScreenLeak sample |
|---|---|---|
| passwords covered | 96% of 77 | 1 of 1 |
| named secrets covered | 98% of 44 | none labeled |
| database URLs covered | 95% of 93 | none labeled |
| marks these rules make on look-alikes, or where nothing is labeled | 0 | 0 |
| own words found | none to look for | 83 of 85 |

The nine values missed were read wrong or not at all, and the read step flagged five of them for review. The own words are the sample's names, companies, repositories, channels and addresses, given as each image's word list; the two missed are cut short on screen (`Granite A...`).

All v0.1 rules together now cover 97% of the generated set's 1,760 labeled values and all 39 in the sample, in about 0.4 ms per image (2.5 ms at most).

## Consequences

- An ordinary word used as a password isn't found in a sentence (`the password is swordfish`), only where it's alone after a name.
- Known defaults and test passwords (`postgres`, `changeme`) are covered like any other. Nothing tells the harmless ones apart.
- The lists of names and of words that aren't secrets will need additions as real screenshots turn up new ones. They're the first place to look at when something is missed or marked by mistake.
- The names are English, with the word for `password` in German, Spanish, Portuguese and French.
- An own word that wraps onto a second line isn't found.

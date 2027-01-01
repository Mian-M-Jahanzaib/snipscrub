# 0040 - Letters that look Latin count as Latin

- Status: accepted
- Date: 2027-01-01

## Context

Windows reads pictures in the user's language. If that isn't written in Latin letters, letters and signs of its own script come back for Latin ones: `2Θ3.Θ.113.68` on a Windows in Greek, `ехатр1е.сот` in Russian for `example.com`, and `192．168．20．158` in Chinese, with dots as wide as a character. Passwords, keys, addresses and links are the same in all languages, so the rules look for Latin letters, digits and signs. On a Windows in Chinese, they missed one value in five.

Some languages Windows can't read at all, such as Ukrainian and Hindi. If the user had no other one, SnipScrub didn't start.

## Decision

- Before the rules see a row, what looks Latin is taken for Latin (`crates/core/src/detect/clean.rs`): wide signs always, and Cyrillic and Greek letters in every word that is Latin from end to end then. Words in those languages nearly always have a letter that looks like no Latin one, so they stay, and so do the names of secrets, such as `пароль`.
- A few Chinese and Japanese characters look like a sign, such as `一` like a dash. They're taken for it only between Latin letters or digits.
- The user's own words are compared both ways, as their own name may be in one of these scripts.
- If Windows can't read any of the user's languages, it reads in another one it has, English if possible (`read.rs`).

Of 409 made-up values in 48 new screenshots, SnipScrub hides this many when Windows reads in

| | before | now |
|---|---|---|
| German | 99% | 99% |
| Korean | 98% | 99% |
| English | 98% | 98% |
| Russian | 95% | 98% |
| Greek | 94% | 98% |
| Japanese | 97% | 97% |
| Chinese | 82% | 96% |
| Arabic | 94% | 94% |

On the 2,050 English screenshots of the other sets, the rules find exactly what they did before.

## Consequences

- No second reading in English, which would take twice as long and need an English Windows.
- Arabic is written from right to left, and signs next to numbers and commands change sides: `1+` for `+1`, `p-` for `-p`. That's still missed.
- With a language that Windows can't read, the user's own words are only found if they're in Latin letters.
- These are single characters that look alike, no matter why. A new one is one more line in a list.

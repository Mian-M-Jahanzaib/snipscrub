//! Secrets that only their name gives away: `DB_PASSWORD=...`,
//! `"client_secret": "..."`, `the wifi password is ...`, `admin / ...`. The
//! value after the name is hidden, not the name. How much the value has to
//! look like a secret depends on how it's written: in quotes or in a `.env`
//! line almost anything counts, while in a sentence most words after
//! `password` are just words. After `key` or `cookie` alone, only what looks
//! random is hidden.

use std::ops::Range;

use super::keys::{look_alike, word_at};
use super::number::{self, space, words_before};
use super::{Hit, Match, SOFT, THIN, Text, WordList, Wraps};
use crate::Rect;

pub(super) const PASSWORD: &str = "password";
pub(super) const SECRET: &str = "secret";
/// What a site knows a visitor by: whoever has it is logged in.
pub(super) const SESSION: &str = "session";

/// Names of secrets, as the words they end in. `API_KEY`, `apiKey` and
/// `api key` all end in `api`, `key`.
const NAMES: &[(&str, &[&str])] = &[
    (PASSWORD, &["password"]),
    (PASSWORD, &["passwd"]),
    (PASSWORD, &["passphrase"]),
    (PASSWORD, &["passcode"]),
    (PASSWORD, &["pwd"]),
    (PASSWORD, &["pass"]),
    (PASSWORD, &["pw"]),
    (PASSWORD, &["psk"]),
    (PASSWORD, &["passwort"]),
    (PASSWORD, &["kennwort"]),
    (PASSWORD, &["contrasena"]),
    (PASSWORD, &["senha"]),
    (PASSWORD, &["mot", "de", "passe"]),
    (PASSWORD, &["identified", "by"]),
    (PASSWORD, &["security", "key"]),
    // `ConvertTo-SecureString "..."` in PowerShell
    (PASSWORD, &["secure", "string"]),
    // How `netsh wlan show profile` shows a Wi-Fi password.
    (PASSWORD, &["key", "content"]),
    (SECRET, &["secret"]),
    (SECRET, &["token"]),
    (SECRET, &["bearer"]),
    (SECRET, &["api", "key"]),
    (SECRET, &["secret", "key"]),
    (SECRET, &["access", "key"]),
    (SECRET, &["private", "key"]),
    (SECRET, &["account", "key"]),
    (SECRET, &["auth", "key"]),
    (SECRET, &["encryption", "key"]),
    (SECRET, &["signing", "key"]),
    (SECRET, &["master", "key"]),
    (SECRET, &["license", "key"]),
    (SECRET, &["app", "key"]),
    // What WordPress signs its cookies with, besides `AUTH_KEY`
    (SECRET, &["logged", "in", "key"]),
    (SECRET, &["nonce", "key"]),
    (SECRET, &["auth", "salt"]),
    (SECRET, &["logged", "in", "salt"]),
    (SECRET, &["nonce", "salt"]),
    (SESSION, &["session", "id"]),
    (SESSION, &["sessid"]),
];
/// Shorter words than this need something in front that isn't a letter:
/// `sessionsecret` ends in a name, `compass` doesn't.
const LONG_WORD: usize = 5;
/// Words that make a random-looking value a secret, up to `NEAR` words
/// before it: `the staging key, rotate it after the demo: ...`.
const HINTS: &[&str] = &[
    "key",
    "keys",
    "secret",
    "token",
    "password",
    "credential",
    "credentials",
    "session",
    "cookie",
];
/// Words that say it isn't one, but a hash or a public key.
const OTHER_KEYS: &[&str] = &[
    "public",
    "publishable",
    "cache",
    "hash",
    "sha1",
    "sha256",
    "sha512",
    "checksum",
    "digest",
    "integrity",
    "etag",
    "fingerprint",
    "commit",
    "gpg",
    "rsa",
];
const NEAR: usize = 8;
/// The most characters between a name and its value.
const SIGNS: usize = 12;
/// The shortest secret looked for in the rest of the image.
const AGAIN: usize = 6;
/// The shortest random-looking value, the shortest without both small letters
/// and capitals, and the shortest made of hex digits.
const RANDOM: usize = 20;
const RANDOM_ONE_CASE: usize = 24;
const RANDOM_HEX: usize = 32;
/// Values that say something about the secret and aren't one.
const PLAIN_WORDS: &[&str] = &[
    "true",
    "false",
    "null",
    "none",
    "undefined",
    "string",
    "str",
    "text",
    "char",
    "varchar",
    "bool",
    "boolean",
    "integer",
    "int",
    "number",
    "bytes",
    "object",
    "any",
    "unknown",
    "read",
    "write",
    "required",
    "optional",
    "missing",
    "present",
    "absent",
    "invalid",
    "incorrect",
    "wrong",
    "expired",
    "changed",
    "hidden",
    "enabled",
    "disabled",
    "default",
    "empty",
    "unset",
    "never",
    "pass",
    "passed",
    "fail",
    "failed",
    "weak",
    "strong",
    "password",
    "secret",
    "token",
    "auto",
    "prompt",
    "base64",
    "sha256",
    "sha-256",
    "argon2",
    "argon2id",
    "pbkdf2",
];
/// Words that make `... / value` a user and a password.
const LOGIN_WORDS: &[&str] = &[
    "admin", "root", "user", "username", "login", "account", "router", "wifi", "creds",
];
const QUOTES: &str = "\"'`";
/// How far to the right of a name its value may be, in line heights, when
/// the OCR read them apart.
const RIGHT: f32 = 20.0;
/// How far below the name's line, and how far left or right of where that
/// line starts: further right if there's a box around the value.
const BELOW: f32 = 1.8;
const ALIGN: f32 = 1.0;
const IN_BOX: f32 = 1.6;

/// What stands between a name and its value.
#[derive(Clone, Copy, PartialEq)]
enum Sign {
    /// `=` with nothing around it, after a name in capitals: a `.env` line.
    Env,
    /// `=` or `:`, with or without spaces.
    Set,
    /// The word `is`, or `==` in code, where a value is only looked at.
    Is,
    /// Only a space, or the `/` in `admin / ...`.
    Space,
}

/// Names and values in one run of text.
pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let mut found: Vec<Match> = Vec::new();
    let mut k = 0;
    while k < c.len() {
        let hit = named_at(c, k)
            .or_else(|| after_slash(c, k))
            .or_else(|| option(c, k))
            .or_else(|| net_use(c, k));
        k = match hit {
            Some((rule, chars)) => {
                let end = chars.end;
                found.push(Match { rule, chars });
                end
            }
            None => k + 1,
        };
    }
    let named = found.len();
    for value in random_values(text) {
        let known = found[..named]
            .iter()
            .any(|m| m.chars.start < value.end && value.start < m.chars.end);
        // `secret+Yc7yKIdqo...`: the OCR lost the space between the two.
        let hint = HINTS
            .iter()
            .filter(|hint| starts_with(&c[value.clone()], hint));
        let hint = hint.map(|hint| hint.len()).max().unwrap_or(0);
        if !known && (hint > 0 || hinted(&words_before(c, value.start, NEAR))) {
            found.push(Match {
                rule: SECRET,
                chars: value.start + hint..value.end,
            });
        }
    }
    found
}

/// Names that end one run of text and whose value starts another: to the
/// right on the same row, where the OCR lost what's between them, or on the
/// line below, where the text wraps or a form puts it.
pub(super) fn find_apart(texts: &[Text], wraps: &Wraps) -> Vec<Hit> {
    let boxes: Vec<Option<Rect>> = texts.iter().map(Text::bounds).collect();
    let mut hits = Vec::new();
    for (text, name_box) in texts.iter().zip(&boxes) {
        let (Some((rule, signed)), Some(name_box)) = (ends_in_name(&text.chars), name_box) else {
            continue;
        };
        let nearest = |far: &dyn Fn(&Rect, &Text) -> Option<f32>| {
            boxes
                .iter()
                .enumerate()
                .filter_map(|(i, b)| Some((i, far(b.as_ref()?, &texts[i])?)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        };
        let right = nearest(&|b, _| to_the_right(name_box, b));
        let below = nearest(&|b, text| line_below(name_box, b, text));
        // The value may go on in the rows after it.
        let value = [right, below].into_iter().flatten().find_map(|run| {
            let line = wraps.from(texts, run);
            let wrapped = line.and_then(|line| {
                let value = starts_with_value(rule, &line.text, signed)?;
                Some(line.parts(&line.value(rule.unwrap_or(SECRET), value)?))
            });
            wrapped.or_else(|| {
                let value = starts_with_value(rule, &texts[run], signed)?;
                Some(vec![(run, value)])
            })
        });
        if let Some(parts) = value {
            hits.push(Hit {
                rule: rule.unwrap_or(SECRET),
                parts,
                boxes: None,
            });
        }
    }
    hits
}

/// The secrets among `hits` that show up again without their name, as in a
/// log line or a command's output.
pub(super) fn find_again(texts: &[Text], wraps: &Wraps, hits: &[Hit]) -> Vec<Hit> {
    let mut again = Vec::new();
    let lines = wraps.lines(texts);
    for rule in [PASSWORD, SECRET, SESSION] {
        let values = hits
            .iter()
            .filter(|hit| hit.rule == rule)
            .flat_map(|hit| {
                // All of it, and what each row has.
                let rows = hit.parts.iter();
                let mut values: Vec<String> = rows
                    .map(|(run, chars)| texts[*run].string(chars.clone()))
                    .collect();
                if values.len() > 1 {
                    values.push(values.concat());
                }
                values
            })
            .filter(|value| stands_out(value));
        let values = WordList::new(values);
        for (run, text) in texts.iter().enumerate() {
            again.extend(values.find(text).into_iter().map(|found| Hit {
                rule,
                parts: vec![(run, found.chars)],
                boxes: None,
            }));
        }
        for line in &lines {
            let found = values.find(&line.text).into_iter();
            again.extend(found.map(|found| line.hit(rule, &found.chars)));
        }
    }
    again
}

/// Whether `value` can't be an ordinary word, as `postgres` can.
fn stands_out(value: &str) -> bool {
    let letter = value.contains(|c: char| c.is_alphabetic());
    let other = value.contains(|c: char| c.is_ascii_digit() || is_odd(c));
    letter && other && value.chars().count() >= AGAIN
}

/// How far `b` is to the right of `a`, if it's on the same row and near.
fn to_the_right(a: &Rect, b: &Rect) -> Option<f32> {
    let shared = a.bottom().min(b.bottom()) - a.y.max(b.y);
    let gap = b.x - a.right();
    let height = a.height.max(b.height);
    (shared >= 0.5 * a.height.min(b.height) && gap > 0.0 && gap < RIGHT * height).then_some(gap)
}

/// How far `b`, the box of `text`, is below `a`, if it's the next line of
/// the same text, or in a form.
fn line_below(a: &Rect, b: &Rect, text: &Text) -> Option<f32> {
    let gap = b.y - a.bottom();
    let height = a.height.max(b.height);
    let near = gap > -0.3 * height && gap < BELOW * height && b.y > a.y;
    let indent = b.x - a.x;
    // What's in quotes is code, and further right it's part of something else.
    let quoted = text.chars.first().is_some_and(|c| QUOTES.contains(*c));
    let right = if quoted { ALIGN } else { IN_BOX };
    (near && indent > -ALIGN * height && indent < right * height).then_some(gap)
}

/// The rule of the name that ends `c`, if it's one of `NAMES`, and whether
/// a `:` or `=` follows it.
fn ends_in_name(c: &[char]) -> Option<(Option<&'static str>, bool)> {
    // `define('DB_PASSWORD',`
    let last = c.iter().rposition(|c| !matches!(*c, ' ' | SOFT))?;
    if c[last] == ',' {
        let quote = |c: &&char| QUOTES.contains(**c) || matches!(**c, ' ' | SOFT);
        let end = last - c[..last].iter().rev().take_while(quote).count();
        let (rule, name) = name_before(c, end)?;
        return sets(c, name).then_some((Some(rule), true));
    }
    // The OCR reads a `:` as `•` at times.
    let is_sign = |&&c: &&char| QUOTES.contains(c) || matches!(c, ':' | '=' | '•' | ' ' | SOFT);
    let signs = c.iter().rev().take_while(is_sign).count();
    let mut end = c.len() - signs;
    let signed = c[end..].iter().any(|c| matches!(c, ':' | '='));
    // `secret_access_key (staging):`
    if signed && c[..end].last() == Some(&')') {
        end = c[..end].iter().rposition(|&c| c == '(')?;
        end -= usize::from(end > 0 && space(c, end - 1));
    }
    if let Some((rule, name)) = name_before(c, end) {
        // `pass` alone does nothing in Python.
        let pass = c[name..end] == ['p', 'a', 's', 's'];
        let before = c[..name].iter().rev().find(|c| !matches!(**c, ' ' | SOFT));
        let alone = before.is_none_or(|c| !in_name(*c));
        return (signed || !pass || !alone).then_some((Some(rule), signed));
    }
    // `the staging key, rotate it after the demo:`
    let near = if signed { NEAR } else { 2 };
    hinted(&words_before(c, end, near)).then_some((None, signed))
}

/// The value `text` starts with, if it's likely that of a name in another
/// run. Without a `rule`, the name only hints at a secret (see `HINTS`).
fn starts_with_value(rule: Option<&str>, text: &Text, signed: bool) -> Option<Range<usize>> {
    let c = &text.chars;
    // The OCR reads a `:` by itself as `.` at times.
    let dot = c.first() == Some(&'.') && space(c, 1);
    let (start, sign, quoted) = after_signs(c, if dot { 2 } else { 0 });
    let Some(rule) = rule else {
        return random_values(text).find(|value| value.start == start);
    };
    let sign = if signed || dot || sign == Sign::Set {
        Sign::Set
    } else {
        Sign::Space
    };
    let unopened = (!quoted).then(|| closing_quote(&c[start..])).flatten();
    let value = match unopened {
        Some(close) => start..start + close,
        None => value(c, start, quoted, sign),
    };
    let line = value.end + 2 >= c.len();
    // `"jsonwebtoken": {` `"version": "9.0.2",`
    let signs = |c: &&char| QUOTES.contains(**c) || matches!(**c, ' ' | SOFT);
    let after = c[value.end..].iter().find(|c| !signs(c));
    let is_name = matches!(after, Some(':' | '='));
    (!is_name && likely(rule, &string(c, &value), sign, quoted, line)).then_some(value)
}

/// Where the quote is that ends `c`, if the one before the value wasn't read:
/// `k2;h8<Qx9' );`.
fn closing_quote(c: &[char]) -> Option<usize> {
    let signs = |c: &&char| matches!(**c, ')' | ';' | ',' | ' ' | SOFT);
    let close = c
        .len()
        .checked_sub(1 + c.iter().rev().take_while(signs).count())?;
    let other = |ch: &char| *ch == ' ' || *ch == c[close];
    (QUOTES.contains(c[close]) && !c[..close].iter().any(other)).then_some(close)
}

/// The value of a secret whose name ends at `end`.
fn named_at(c: &[char], end: usize) -> Option<(&'static str, Range<usize>)> {
    let (rule, name) = name_before(c, end)?;
    let (start, sign, quoted) = value_start(c, name, end)?;
    let value = value(c, start, quoted, sign);
    let ends_run = value.end + 2 >= c.len();
    let line = name_starts_run(c, name) && ends_run;
    let sign = match words_before(c, name, 2).last() {
        // `user root pass hunter2`
        Some(word) if ends_run && sign == Sign::Space && rule == PASSWORD => {
            let login = LOGIN_WORDS.contains(&word.as_str());
            if login { Sign::Is } else { sign }
        }
        _ => sign,
    };
    let text = string(c, &value);
    let named = !names_itself(c, name..end, &text) && !of_assembly(c, end);
    (named && likely(rule, &text, sign, quoted, line)).then_some((rule, value))
}

/// Whether the value that starts at `start` comes right after its name.
pub(super) fn has_name(c: &[char], start: usize) -> bool {
    (start.saturating_sub(SIGNS)..=start)
        .any(|end| named_at(c, end).is_some_and(|(_, value)| value.start == start))
}

/// Whether the value is its own name, as in `SecurityKey = "security-key"`
/// and `auth_token = 'auth_token'`.
fn names_itself(c: &[char], name: Range<usize>, value: &str) -> bool {
    let letters = |c: &char| c.is_alphanumeric().then(|| c.to_ascii_lowercase());
    let before = c[..name.start].iter().rev().take_while(|c| in_name(**c));
    let name = name.start - before.count()..name.end;
    let value: Vec<char> = value.chars().filter_map(|c| letters(&c)).collect();
    let name: Vec<char> = c[name].iter().filter_map(letters).collect();
    name == value
}

/// Whether the name that ends at `end` is `PublicKeyToken`, which .NET shows
/// after a library's name and is the same for everyone.
fn of_assembly(c: &[char], end: usize) -> bool {
    let name = "publickeytoken";
    end >= name.len() && starts_with(&c[end - name.len()..], name)
}

fn starts_with(c: &[char], word: &str) -> bool {
    let start = c.iter().take(word.len());
    start.map(char::to_ascii_lowercase).eq(word.chars())
}

fn string(c: &[char], range: &Range<usize>) -> String {
    let chars = c[range.clone()].iter();
    chars.filter(|&&c| c != SOFT).collect()
}

/// The rule and start of the name of a secret that ends at `end`.
pub(super) fn name_before(c: &[char], end: usize) -> Option<(&'static str, usize)> {
    let letter = |k: usize| c.get(k).is_some_and(|c| c.is_alphanumeric());
    if end == 0 || !letter(end - 1) || letter(end) {
        return None;
    }
    let known = NAMES.iter().find_map(|(rule, words)| {
        let mut k = end;
        // `P5K` is no `PSK`: the OCR doesn't misread names this short.
        if let [short] = words
            && short.len() < 4
            && !starts_with(&c[end.saturating_sub(short.len())..end], short)
        {
            return None;
        }
        for (n, word) in words.iter().rev().enumerate() {
            // Between two words: `_`, `-`, a space, or a capital letter.
            if n > 0 && k > 0 && (matches!(c[k - 1], '_' | '-') || space(c, k - 1)) {
                k -= 1;
            }
            k = word_before(c, k, word)?;
        }
        let hump = k > 0 && c[k - 1].is_lowercase() && c[k].is_uppercase();
        let open = k == 0 || !c[k - 1].is_alphanumeric() || hump;
        (open || words[0].len() >= LONG_WORD).then_some((*rule, k))
    });
    known
        .or_else(|| {
            // `SECRET ACCESSs_KEY`: the words between were misread.
            let key = word_before(c, end, "key")?;
            let secret = words_before(c, key, 3).iter().any(|word| word == "secret");
            let capitals = c[key..end].iter().all(|c| c.is_uppercase());
            (secret && capitals).then_some((SECRET, key))
        })
        .or_else(|| {
            // `Authorization: Basic ...` holds a user name and password.
            let basic = word_before(c, end, "basic")?;
            let header = words_before(c, basic, 1);
            (header == ["authorization"]).then_some((SECRET, basic))
        })
}

/// Where `word` starts if it ends at `end`, read past soft spaces and
/// look-alikes (see `keys`).
fn word_before(c: &[char], end: usize, word: &str) -> Option<usize> {
    let mut k = end;
    for want in word.chars().rev() {
        while k > 0 && k < end && c[k - 1] == SOFT {
            k -= 1;
        }
        k = k.checked_sub(1)?;
        if look_alike(want) != look_alike(c[k]) {
            return None;
        }
    }
    Some(k)
}

/// Whether `words`, the nearest first, end in a hint at a secret, such as
/// `partnerKey`, and don't say it's something else.
fn hinted(words: &[String]) -> bool {
    let hint = |word: &String| HINTS.iter().any(|hint| word.ends_with(hint));
    // `connect.sid`, the usual name of a session's cookie in Node
    let express = words.windows(2).any(|pair| pair == ["sid", "connect"]);
    let other = |word: &String| OTHER_KEYS.contains(&word.as_str());
    let session = words.get(1).is_some_and(|word| word.ends_with("session"));
    let id = words.first().is_some_and(|word| word == "id") && !session;
    (words.iter().any(hint) || express) && !words.iter().any(other) && !id
}

/// The values that look random: 20 characters or more of mixed letters and
/// digits, 24 if the letters are all small or all capitals, or 32 hex
/// digits. Links and SSH public keys are left out.
fn random_values(text: &Text) -> impl Iterator<Item = Range<usize>> {
    let c = &text.chars;
    let of_value = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '_' | '-' | SOFT);
    text.tokens()
        .into_iter()
        .filter(|token| !string(c, token).contains("://"))
        .flat_map(move |token| {
            let mut pieces = Vec::new();
            let mut start = token.start;
            for k in token.clone() {
                if !of_value(c[k]) {
                    pieces.push(start..k);
                    start = k + 1;
                }
            }
            pieces.push(start..token.end);
            pieces
        })
        .filter(|piece| looks_random(&string(c, piece)))
}

fn looks_random(value: &str) -> bool {
    let digit = value.contains(|c: char| c.is_ascii_digit());
    let hex = value.chars().all(|c| c.is_ascii_hexdigit());
    if !digit || value.starts_with("AAAA") || value.starts_with("pk_") {
        return false;
    }
    if hex {
        return value.len() >= RANDOM_HEX && value.contains(|c: char| c.is_ascii_alphabetic());
    }
    // `51EEE242-AD87-11d3-9C1E-0090278BBD99` is an id, and
    // `KEY_ISO_Level2_Latch` a name.
    let parts: Vec<&str> = value.split('_').collect();
    if is_uuid(value) || (parts.len() >= 3 && parts.iter().all(|part| is_word(part))) {
        return false;
    }
    let mixed = value.contains(|c: char| c.is_ascii_lowercase())
        && value.contains(|c: char| c.is_ascii_uppercase());
    if !mixed {
        let plain = value.chars().all(|c| c.is_ascii_alphanumeric());
        return plain && value.len() >= RANDOM_ONE_CASE && changes(value) * 4 >= value.len();
    }
    value.len() >= RANDOM && no_words(value)
}

/// How many characters of `value` are of another kind than the one before.
/// In random text, most are. In names made of words, few are.
fn changes(value: &str) -> usize {
    let kind = |c: u8| match c {
        b'a'..=b'z' => 0,
        b'A'..=b'Z' => 1,
        b'0'..=b'9' => 2,
        _ => 3,
    };
    let pairs = value.as_bytes().windows(2);
    pairs.filter(|pair| kind(pair[0]) != kind(pair[1])).count()
}

/// Whether `value`, with small letters and capitals in it, is no name made of
/// words: `eFpOWEpuWXFvJSpI`, but not `getUserIdOrNull`.
pub(super) fn no_words(value: &str) -> bool {
    changes(value) * 5 >= value.len() * 2 && in_words(value) * 5 < value.len() * 3
}

pub(super) fn is_uuid(value: &str) -> bool {
    value.split('-').map(str::len).eq([8, 4, 4, 4, 12])
}

/// Whether `part` is written like a word in a name: `iso`, `ISO`, `Level2`.
pub(super) fn is_word(part: &str) -> bool {
    let letters = part.trim_end_matches(|c: char| c.is_ascii_digit());
    let small = letters.trim_start_matches(|c: char| c.is_ascii_uppercase());
    let capitals = letters.len() - small.len();
    small.chars().all(|c| c.is_ascii_lowercase()) && (capitals <= 1 || small.is_empty())
}

/// How many characters of `value` are in words, as in `Dot11SetDefaultKeyId`:
/// three small letters or more, or two after a capital.
pub(super) fn in_words(value: &str) -> usize {
    let bytes = value.as_bytes();
    let mut count = 0;
    let mut k = 0;
    while k < bytes.len() {
        let capital = usize::from(bytes[k].is_ascii_uppercase());
        let small = bytes[k + capital..].iter();
        let word = capital + small.take_while(|b| b.is_ascii_lowercase()).count();
        if word >= 3 {
            count += word;
        }
        k += word.max(1);
    }
    count
}

/// Whether nothing but signs comes before the word that holds `name`.
fn name_starts_run(c: &[char], name: usize) -> bool {
    let before = &c[..name];
    let in_word = |c: &&char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.');
    let word = before.iter().rev().take_while(in_word).count();
    let rest = &before[..name - word];
    !rest.iter().any(|c| c.is_alphanumeric())
}

/// Where the value of the name in `name..end` starts, what's between them,
/// and whether the value is in quotes.
fn value_start(c: &[char], name: usize, end: usize) -> Option<(usize, Sign, bool)> {
    let at = |k: usize| c.get(k).copied();
    // `<password>hunter2</password>`
    if at(end) == Some('>') && c[end..].windows(2).any(|pair| pair == ['<', '/']) {
        return Some((end + 1, Sign::Set, false));
    }
    // `token::Paren` is a name in code.
    let path = at(end) == Some(':') && at(end + 1) == Some(':');
    if path && at(end + 2).is_some_and(|c| in_name(c) || matches!(c, '{' | '$')) {
        return None;
    }
    // `config["password"] = `, `**Password:** `
    let mut k = end;
    while at(k).is_some_and(|c| QUOTES.contains(c) || matches!(c, ']' | ')' | '*')) {
        k += 1;
    }
    // `define('DB_PASSWORD', '...')`, but not a list of names
    if k > end && at(k) == Some(',') {
        let (start, _, quoted) = after_signs(c, k + 1);
        let sign = if sets(c, name) {
            Sign::Set
        } else {
            Sign::Space
        };
        return quoted.then_some((start, sign, quoted));
    }
    let (start, sign, quoted) = after_signs(c, k);
    if sign == Sign::Set {
        let glued = k == end && start == end + 1 + usize::from(quoted) && at(end) == Some('=');
        let from = name - c[..name].iter().rev().take_while(|&&c| in_name(c)).count();
        let capitals = !c[from..end].iter().any(|c| c.is_ascii_lowercase());
        if glued && capitals {
            return Some((start, Sign::Env, quoted));
        }
        return Some(after_type(c, start).unwrap_or((start, sign, quoted)));
    }
    if start == k {
        return None;
    }
    if at(start) == Some('i') && at(start + 1) == Some('s') && !quoted {
        let (start, _, quoted) = after_signs(c, start + 2);
        return Some((start, Sign::Is, quoted));
    }
    Some((start, sign, quoted))
}

/// Skips the signs and spaces at `k`, before a value. The OCR may return
/// some of them twice where two pieces of a row meet (`": ": "`), or read
/// `=` as a dash and `:` as a dot. Returns where they end, `Set` if there
/// was a `:` or `=` (`Is` for `==`) and `Space` if not, and whether they end
/// in a quote.
fn after_signs(c: &[char], k: usize) -> (usize, Sign, bool) {
    let mut end = k;
    let (mut set, mut quoted) = (false, false);
    // `=`, or `==` and `!=`
    let rest = c.get(k..).unwrap_or_default().iter();
    let signs = rest.skip_while(|c| matches!(**c, ' ' | SOFT));
    let signs = signs.take_while(|c| matches!(c, '=' | '!')).count();
    while let Some(&ch) = c.get(end) {
        let dash = ch == '-' && space(c, end + 1) && end > k;
        let quote = |k: usize| c.get(k).is_some_and(|c| QUOTES.contains(*c));
        let in_word = |k: usize| c.get(k).is_some_and(|c| c.is_alphanumeric());
        match ch {
            ':' | '=' => (set, quoted) = (true, false),
            '!' if !set && c.get(end + 1) == Some(&'=') => {}
            '>' if set => {}
            ' ' | SOFT | '•' => {}
            '-' if dash => {}
            '.' if space(c, end + 1) && quote(end + 2) => quoted = false,
            // `b"..."` and `f"..."` in code
            'b' | 'f' | 'r' | 'u' if set && !quoted && quote(end + 1) => {}
            // A quote read twice, with a letter between: `"I"MightyMaple`
            _ if quoted && THIN.contains(&ch) && quote(end + 1) && in_word(end + 2) => {
                quoted = false;
            }
            _ if QUOTES.contains(ch) && !quoted => quoted = true,
            _ => break,
        }
        end += 1;
    }
    let sign = match (set, signs) {
        (false, _) => Sign::Space,
        (true, 0 | 1) => Sign::Set,
        (true, _) => Sign::Is,
    };
    (end, sign, quoted)
}

/// Whether the name that ends in the one at `name` is what a call sets, as in
/// `define('DB_PASSWORD', ...)`.
fn sets(c: &[char], name: usize) -> bool {
    let before = c[..name].iter().rev().skip_while(|c| in_name(**c));
    let call: String = before
        .skip_while(|c| QUOTES.contains(**c) || matches!(**c, ' ' | SOFT))
        .skip_while(|c| **c == '(')
        .take_while(|c| in_name(**c) || **c == SOFT)
        .filter(|c| **c != SOFT)
        .map(char::to_ascii_lowercase)
        .collect();
    let call: String = call.chars().rev().collect();
    let calls = ["define", "setenv", "putenv", "setenvironmentvariable"];
    calls.iter().any(|name| call.ends_with(name))
}

fn in_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Where the value starts if a type comes first at `from`, as in
/// `password: &str = "..."`.
fn after_type(c: &[char], from: usize) -> Option<(usize, Sign, bool)> {
    let word = |c: &&char| c.is_ascii_alphanumeric() || matches!(c, '&' | '_' | '<' | '>');
    let end = from + c.get(from..)?.iter().take_while(word).count();
    let typed = end > from && space(c, end) && c.get(end + 1) == Some(&'=');
    typed.then(|| after_signs(c, end))
}

/// The value starting at `from`. In quotes it ends at the closing one,
/// otherwise at a space, a `;` or a closing tag. A soft space ends it before
/// an ordinary word (see `keys`), and always in a sentence.
fn value(c: &[char], from: usize, quoted: bool, sign: Sign) -> Range<usize> {
    let from = from.min(c.len());
    let rest = &c[from..];
    if quoted {
        // One of another kind before a letter is part of the value.
        let open = from.checked_sub(1).map(|k| c[k]);
        let quote = |k: &usize| QUOTES.contains(rest[*k]);
        let inside = |k: &usize| {
            Some(rest[*k]) != open && rest.get(k + 1).is_some_and(|c| c.is_alphanumeric())
        };
        let mut quotes = (0..rest.len()).filter(quote);
        let close = quotes
            .clone()
            .find(|k| !inside(k))
            .or_else(|| quotes.next());
        let end = close.or_else(|| rest.iter().position(|&c| c == ' '));
        return from..from + end.unwrap_or(rest.len());
    }
    let sentence = matches!(sign, Sign::Is | Sign::Space);
    let mut end = from;
    while let Some(&ch) = c.get(end) {
        let tag = ch == '<' && c.get(end + 1) == Some(&'/');
        let soft_end = ch == SOFT && (sentence || word_at(c, end + 1));
        if ch == ' ' || ch == ';' || tag || soft_end {
            break;
        }
        end += 1;
    }
    // An `_` read as a space, or spaces around a sign, before the digits a
    // password ends in: `letmein 2026`, `Qw3rty ! 2026`.
    let rest = c[(end + 1).min(c.len())..].iter();
    let digits = rest.clone().filter(|c| c.is_ascii_digit()).count();
    let mut rest = rest.filter(|c| !matches!(**c, ' ' | SOFT));
    if end > from
        && space(c, end)
        && matches!(digits, 2..=6)
        && rest.clone().count() <= 8
        && rest.all(|c| number::digit(*c).is_some() || is_odd(*c))
    {
        return from..c.len();
    }
    // Signs after the value: the end of a sentence, a list or a call.
    let after = |c: char| matches!(c, '.' | ',' | ':' | ')' | SOFT) || QUOTES.contains(c);
    while end > from && after(c[end - 1]) {
        end -= 1;
    }
    from..end
}

/// Whether `value` is likely a secret, by how it's written after a name.
/// `line` is whether the name and the value are all there is on the line.
fn likely(rule: &str, value: &str, sign: Sign, quoted: bool, line: bool) -> bool {
    let has = |f: fn(char) -> bool| value.chars().any(f);
    let (lower, upper) = (has(char::is_lowercase), has(char::is_uppercase));
    let digit = has(|c| c.is_ascii_digit());
    let symbol = has(|c| !c.is_alphanumeric() && c != ' ');
    let inside = value
        .char_indices()
        .any(|(at, c)| is_odd(c) && at > 0 && at + 1 < value.len());
    let kinds = [lower, upper, digit, symbol]
        .iter()
        .filter(|&&kind| kind)
        .count();
    let length = value.chars().count();
    let word = value.trim_matches(|c: char| !c.is_alphanumeric());
    let plain = PLAIN_WORDS.contains(&word.to_lowercase().as_str());
    if length < 4 || plain || stands_in(value) || pair(value) {
        return false;
    }
    // A session's key is long. Its UUID is most often its number in a list.
    if rule == SESSION && (!digit || length < 12 || is_uuid(value)) {
        return false;
    }
    if !lower && !upper {
        // A PIN, but not a count (`token: 4096`), a date or a range.
        return rule == PASSWORD && !symbol && matches!(sign, Sign::Env | Sign::Set);
    }
    // Text for people, as in `"password": "Enter your password."`
    let text = quoted && value.contains(' ');
    match sign {
        Sign::Env | Sign::Set if quoted => !text || digit || has(is_odd),
        // `PWD` is where a shell is.
        Sign::Env => rule != PASSWORD || !place(value),
        Sign::Set => {
            let random = value.chars().all(|c| c.is_ascii_alphabetic()) && no_words(value);
            let word = (line && !upper) || (random && length >= 8);
            !code(value) && (digit || (symbol && kinds > 1) || word)
        }
        // In a sentence, `10:42pm` and `2026-06-23T18:39Z` are times.
        _ if text || code(value) || is_option(value) => false,
        _ if value.chars().filter(|c| c.is_alphabetic()).count() < 3 => false,
        Sign::Is => {
            // `+GbPtSJBUfUyiK$`, but not `*Required*`
            let odd = kinds >= 3 && length >= 8 && has(is_odd);
            let mixed = odd && in_words(value) * 5 < value.len() * 3;
            (digit && length >= 6) || (kinds >= 3 && inside) || mixed
        }
        Sign::Space => {
            // `pass force_zip64 to ...` names a variable.
            let variable = !upper && value.contains('_') && value.chars().all(in_name);
            let long = digit && length >= 16;
            let mixed = kinds >= 3 && (digit || (inside && length >= 8));
            let letters = value.chars().all(|c| c.is_ascii_alphabetic());
            let random = letters && length >= 12 && no_words(value);
            // `Password` and then `correct-horse-battery-9`. After `Secret`,
            // it's more likely a name.
            let words = rule == PASSWORD && line && long && value.matches('-').count() >= 3;
            (long || mixed || random) && !variable && (words || !of_words(value))
        }
    }
}

/// Whether `value`, in a table's column of secrets, can be one.
pub(super) fn could_be(value: &str) -> bool {
    let word = value.trim_matches(|c: char| !c.is_alphanumeric());
    let plain = PLAIN_WORDS.contains(&word.to_lowercase().as_str());
    value.chars().count() >= 4 && !plain && !stands_in(value) && !place(value)
}

/// Whether `value` is no word nor a date, but made up to be a secret.
pub(super) fn looks_made_up(value: &str) -> bool {
    let letter = value.contains(|c: char| c.is_alphabetic());
    let other = value.contains(|c: char| c.is_ascii_digit() || is_odd(c));
    letter && other && !of_words(value)
}

/// Signs that passwords have and words don't.
pub(super) fn is_odd(c: char) -> bool {
    "@#$%^&*!+=~".contains(c)
}

/// Whether `value` stands in for a secret: a mask (`****`), a variable
/// (`${DB_PASSWORD}`, `%TOKEN%`), or a place to fill in (`<password>`,
/// `your-api-key`, `Bearer ${token}`).
pub(super) fn stands_in(value: &str) -> bool {
    let first = value.chars().next();
    let same = value.chars().count() > 1 && value.chars().all(|c| Some(c) == first);
    // A variable's name is all in capitals, or has none.
    let name = |s: &str| {
        let one_case = !(s.contains(char::is_lowercase) && s.contains(char::is_uppercase));
        !s.is_empty() && one_case && s.chars().all(|c| in_name(c) || c == ':')
    };
    let percent = value.strip_prefix('%').and_then(|v| v.strip_suffix('%'));
    let variable = value.strip_prefix('$').is_some_and(name) || percent.is_some_and(name);
    let place = ["<", "${", "$(", "{", "["]
        .iter()
        .any(|s| value.starts_with(s));
    let mask = value.contains(['•', '●', '∙']) || value.contains("***") || value.contains("...");
    let your = value.to_ascii_lowercase().starts_with("your");
    let part = ["%s", "${"].iter().any(|s| value.contains(s));
    same || variable || place || mask || your || part
}

/// Whether `value` is a name and value of its own: `KEY=...`.
pub(super) fn pair(value: &str) -> bool {
    value
        .trim_start_matches('(')
        .split_once('=')
        .is_some_and(|(name, rest)| rest.contains(|c| c != '=') && name.chars().all(in_name))
}

/// Whether an unquoted `value` is code or a place: a call, a type
/// (`Option<Token>`, `&'static`), a field (`config.password`, `$user->pass`),
/// a constant (`MAX_PATH`, `0x04`, `16u32`), a path or a link.
fn code(value: &str) -> bool {
    // What a sign or an opening bracket is in front of is a name.
    let (refers, value) = match value.trim_start_matches('(') {
        inner if inner.starts_with(['&', '*', '$', '@', '\\']) => {
            (true, inner[1..].trim_start_matches('\''))
        }
        inner => (inner.len() < value.len(), inner),
    };
    let name_end = value
        .find(|c: char| !in_name(c) && c != '.')
        .unwrap_or(value.len());
    let (name, rest) = value.split_at(name_end);
    let digit = name.contains(|c: char| c.is_ascii_digit());
    let after = |signs: &[&str]| name_end > 0 && signs.iter().any(|sign| rest.starts_with(sign));
    let call = after(&["(", "[", "!(", "![", "!{", "::", "->"]) || (refers && after(&["{", "\\"]));
    let inner = rest.strip_prefix('<');
    let generic = name_end > 0
        && inner.is_some_and(|t| t.starts_with(|c: char| c.is_alphabetic() || "&'$*".contains(c)));
    let slice = refers && value.starts_with('[');
    let last = name.rsplit('.').next().unwrap_or_default();
    // `settings.oauth2_token`, but not `winter.2026`
    let snake = last.contains('_') && !value.contains(|c: char| c.is_uppercase());
    let dotted = name.contains('.');
    let field = rest.is_empty() && ((refers || dotted) && !digit || dotted && snake);
    // Codes to type in have digits in every part: `AB12_CD34`.
    let parts: Vec<&str> = last.split('_').filter(|part| !part.is_empty()).collect();
    let capitals = |part: &&str| part.len() > 2 && part.chars().all(|c| c.is_ascii_uppercase());
    let constant = rest.is_empty()
        && last.contains('_')
        && !last.contains(|c: char| c.is_ascii_lowercase())
        && parts.iter().any(capitals);
    let hex = value.strip_prefix("0x").unwrap_or_default();
    let hex = matches!(hex.len(), 1..=8) && hex.chars().all(|c| c.is_ascii_hexdigit());
    let number = hex || number_type(value);
    let link = ["http://", "https://"].iter().any(|s| value.starts_with(s)) || value.contains("](");
    let name = call || generic || slice || field || constant;
    name || number || link || value.starts_with('/') || place(value)
}

/// Whether `value` is a type of number, or a number with its type:
/// `uint64_t`, `1024u32`, `-5_000i64`, `4096UL`.
fn number_type(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    let digit = |c: char| c.is_ascii_digit() || matches!(c, '-' | '_' | '.');
    let kind = value.trim_start_matches(digit);
    let counted = value.starts_with(|c: char| c.is_ascii_digit() || c == '-');
    let name = kind.trim_end_matches("_t").trim_end_matches(digit);
    let bits = &kind.trim_end_matches("_t")[name.len()..];
    let sized = matches!(bits, "8" | "16" | "32" | "64" | "128");
    match name {
        "i" | "u" | "f" | "int" | "uint" | "float" => sized || (counted && kind == "u"),
        "isize" | "usize" => bits.is_empty(),
        "l" | "ll" | "ul" | "ull" => counted && bits.is_empty(),
        _ => false,
    }
}

/// Whether `value` is an option of a command, as in ``Pass `--target` ``.
fn is_option(value: &str) -> bool {
    let name = value.strip_prefix("--").or_else(|| value.strip_prefix('-'));
    let name = name.and_then(|name| name.split(['=', ':']).next());
    name.is_some_and(|name| {
        name.starts_with(|c: char| c.is_ascii_lowercase())
            && !name.contains(|c: char| c.is_ascii_uppercase())
    })
}

/// Whether `value` is a path or a server: `/home/dana`, `~/.ssh`, `C:\\Users`,
/// `localhost:8080`.
fn place(value: &str) -> bool {
    let home = ["~/", "./", "../"].iter().any(|s| value.starts_with(s));
    let root = value.starts_with('/') && value.matches('/').count() > 1;
    let server = value.split_once(':').is_some_and(|(host, port)| {
        let name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
        (host == "localhost" || host.contains('.') && host.chars().all(name))
            && matches!(port.len(), 2..=5)
            && port.chars().all(|c| c.is_ascii_digit())
    });
    home || root || server || value.get(1..3) == Some(":\\")
}

/// Whether `value` is a name made of words and numbers: `my-tls-cert-2026`.
fn of_words(value: &str) -> bool {
    let parts: Vec<&str> = value.split(['-', '_', '.']).collect();
    parts.len() >= 3
        && parts.iter().all(|part| {
            let word = part.chars().all(|c| c.is_ascii_lowercase());
            word || part.chars().all(|c| c.is_ascii_digit())
        })
}

/// The password in `admin 10.0.0.1 / hunter2`, as people note them down,
/// after the `/` at `k`. The OCR may lose the spaces around it.
fn after_slash(c: &[char], k: usize) -> Option<(&'static str, Range<usize>)> {
    if c[k] != '/' || k == 0 {
        return None;
    }
    let spaced = space(c, k - 1) && space(c, k + 1);
    if !spaced && !c[k - 1].is_ascii_digit() {
        return None;
    }
    let words = words_before(c, k, 8);
    let is_login = |word: &String| LOGIN_WORDS.contains(&word.as_str());
    let value = value(c, k + 1 + usize::from(spaced), false, Sign::Space);
    let text = string(c, &value);
    // `10.0.0.1/api-v2` is a path, and `user / Projects-2` a place in a
    // menu, unless the value has signs that names don't.
    let mixed = text.contains(char::is_lowercase) && text.contains(char::is_uppercase);
    // `root / 'notes.txt'` is one too, in Python.
    let quoted = text.contains(|c| QUOTES.contains(c));
    let login = words.iter().skip(1).any(is_login)
        || words.first().is_some_and(is_login) && text.contains(is_odd);
    (login && !quoted && (spaced || mixed) && likely(PASSWORD, &text, Sign::Space, false, false))
        .then_some((PASSWORD, value))
}

/// The password in a command, after the option at `k`: `mysql -u root
/// -phunter2`, `docker login -p hunter2`, `curl -u dana:hunter2`.
fn option(c: &[char], k: usize) -> Option<(&'static str, Range<usize>)> {
    if c[k] != '-' || !(k == 0 || space(c, k - 1)) {
        return None;
    }
    let before: String = c[..k].iter().collect();
    let after = |words: &[&str]| words.iter().any(|word| before.contains(word));
    // The OCR may split a name in two: `sql cmd`.
    let glued = before.replace([' ', SOFT], "");
    let database = ["sqlcmd", "osql", "bcp"];
    let database = database.iter().any(|name| glued.contains(name))
        || after(&["-U "]) && after(&["-S ", "-s "]);
    let spaced = space(c, k + 2);
    let start = match c.get(k + 1)? {
        'p' if spaced && after(&["login", "sshpass"]) => k + 3,
        'p' if !spaced && after(&["mysql", "mariadb", "-u "]) => k + 2,
        'P' if spaced && database => k + 3,
        'u' if spaced && after(&["curl"]) => {
            let rest = &c[k + 3..];
            let user = rest.iter().position(|&c| c == ' ' || c == ':')?;
            (rest[user] == ':').then_some(k + 3 + user + 1)?
        }
        _ => return None,
    };
    argument(c, start)
}

/// The password at `k` in `net use Z: \\nas\files /user:dana hunter2`, or
/// before the `/user:`.
fn net_use(c: &[char], k: usize) -> Option<(&'static str, Range<usize>)> {
    if k == 0 || !space(c, k - 1) || matches!(c[k], '/' | '*' | '\\') {
        return None;
    }
    let before: String = c[..k - 1].iter().collect();
    let before = before.to_ascii_lowercase();
    let last = before.rsplit([' ', SOFT]).next()?;
    let share = last.starts_with("\\\\") && last.trim_start_matches('\\').contains('\\');
    let user = last.starts_with("/user:") && last.len() > "/user:".len();
    // The command may be in a run of its own, before the one with the share.
    let command = before.contains("net use") || before.starts_with("\\\\") && user;
    (command && (share || user)).then(|| argument(c, k))?
}

/// The password that starts at `start` in a command.
fn argument(c: &[char], start: usize) -> Option<(&'static str, Range<usize>)> {
    let quoted = c.get(start).is_some_and(|c| QUOTES.contains(*c));
    let value = value(c, start + usize::from(quoted), quoted, Sign::Set);
    let text = string(c, &value);
    // `-p5432` is a port, `-print` an option.
    let password = text.len() >= 4
        && text.contains(|c: char| c.is_alphabetic())
        && text.contains(|c: char| !c.is_lowercase());
    (password && !stands_in(&text)).then_some((PASSWORD, value))
}

#[cfg(test)]
mod tests {
    use super::super::detect;
    use super::super::testing::{glued, key, layout, lowered, shifted, spaced};
    use super::*;
    use crate::{Line, Reading};

    fn secrets(line: &str) -> Vec<(&'static str, String)> {
        let words: Vec<&str> = line.split(' ').collect();
        secrets_in(&spaced(&words))
    }

    fn secrets_in(line: &Line) -> Vec<(&'static str, String)> {
        let text = Text::new(&[line]);
        find(&text)
            .into_iter()
            .map(|m| (m.rule, text.string(m.chars)))
            .collect()
    }

    fn one(line: &str) -> Option<String> {
        match &secrets(line)[..] {
            [(_, value)] => Some(value.clone()),
            _ => None,
        }
    }

    #[test]
    fn finds_values_by_their_name() {
        for (line, value) in [
            // .env files
            ("DB_PASSWORD=Winter2026!", "Winter2026!"),
            ("SMTP_PASSWORD=\"3B%6ubLHZ6\"", "3B%6ubLHZ6"),
            ("POSTGRES_PASSWORD=postgres", "postgres"),
            ("export SESSION_SECRET=c6295e6af007fd85", "c6295e6af007fd85"),
            ("AWS_SECRET_ACCESS_KEY=+KBQZOvCwZe/rq", "+KBQZOvCwZe/rq"),
            ("TWILIO_AUTH_TOKEN=110d43cfc800e25c", "110d43cfc800e25c"),
            // Config files and code
            ("password: \"P@ssw0rd-Staging\"", "P@ssw0rd-Staging"),
            ("password: postgres", "postgres"),
            ("\"client_secret\": \"9oORODScFyz\",", "9oORODScFyz"),
            ("\"PASSWORD\": 'hunter',", "hunter"),
            ("EMAIL_HOST_PASSWORD = \"Rapid4916\"", "Rapid4916"),
            ("const password: &str = \"k2h8\";", "k2h8"),
            ("config[\"password\"] = \"k2h8\"", "k2h8"),
            ("apiKey: 'a8f5f167f44f'", "a8f5f167f44f"),
            ("Authorization: Bearer a8f5f167f44f4964", "a8f5f167f44f4964"),
            ("x-api-key: a8f5f167f44f", "a8f5f167f44f"),
            // Text and commands
            ("Temporary password: H*ZtD9VsRB. Please", "H*ZtD9VsRB"),
            ("office wifi password is correct-horse-9", "correct-horse-9"),
            ("server 192.0.2.30 user root pass Dr4gon$F1y", "Dr4gon$F1y"),
            ("user root pass correct-horse-9", "correct-horse-9"),
            ("pw: Tr0ub4dor&3", "Tr0ub4dor&3"),
            ("Contraseña: Winter2026!", "Winter2026!"),
            ("Mot de passe : Winter2026!", "Winter2026!"),
            (
                "docker run -e DB_PASSWORD=hunter2-prod -p 5432:5432",
                "hunter2-prod",
            ),
            ("login --password k2h8-Qx9 --verbose", "k2h8-Qx9"),
            (
                "mysql -h 10.0.0.5 -u root -pSilverTiger3590 billing",
                "SilverTiger3590",
            ),
            ("PIN and passcode: 482913", "482913"),
            ("  password: eFpOWEpuWXFvJSpI", "eFpOWEpuWXFvJSpI"),
            ("Password GjSNjykCKCxEjyfGiTF", "GjSNjykCKCxEjyfGiTF"),
            ("Password -rEzgWQPMp-2TiVsFody", "-rEzgWQPMp-2TiVsFody"),
            ("    Key Content            : k2h8-Qx9", "k2h8-Qx9"),
            ("router admin 10.0.0.1 / T2nf$JtNsc6zaf", "T2nf$JtNsc6zaf"),
            ("router admin 10.0.0.1/oPjSR$zHnFAjfQ", "oPjSR$zHnFAjfQ"),
            ("admin / S3cure#App", "S3cure#App"),
            ("curl -u admin:S3cure-App https://a.example", "S3cure-App"),
            ("docker login -u dana -p S3cureApp1 a.example", "S3cureApp1"),
            ("sshpass -p 'S3cureApp1' ssh a.example", "S3cureApp1"),
            ("sqlcmd -S db01 -U sa -P \"TegurQkDu*EWQ\"", "TegurQkDu*EWQ"),
            ("sql cmd -S db01 -P hunter2-prod", "hunter2-prod"),
            ("sqtcmd -S db01 -U sa -P hunter2-prod", "hunter2-prod"),
            (
                "net use Z: \\\\nas\\files /user:office\\dana letmein_2026",
                "letmein_2026",
            ),
            (
                "\\\\nas\\files /user:office\\dana letmein_2026",
                "letmein_2026",
            ),
            (
                "net use \\\\nas\\files S3cureApp1 /user:dana /persistent:yes",
                "S3cureApp1",
            ),
            ("psk=\"S3cureApp1\"", "S3cureApp1"),
            (
                "ConvertTo-SecureString \"S3cure#App\" -AsPlainText -Force",
                "S3cure#App",
            ),
            ("define( 'DB_PASSWORD', 'swordfish' );", "swordfish"),
            (
                "define('NONCE_KEY', 'O+QS7:m\"tE3Dd)[dzVp+i<;&)c^{(5b');",
                "O+QS7:m\"tE3Dd)[dzVp+i<;&)c^{(5b",
            ),
            (
                "define('AUTH_KEY', 't[EluwU[[PGfQ xqv6cRFEr:Pj>f6W2');",
                "t[EluwU[[PGfQ xqv6cRFEr:Pj>f6W2",
            ),
            ("config.set('password', 'S3cure#App')", "S3cure#App"),
            ("CREATE USER a IDENTIFIED BY 'S3cure#App';", "S3cure#App"),
            ("<password>S3cureApp1</password>", "S3cureApp1"),
            ("Authorization: Basic YWRtaW46UzNjdXJl", "YWRtaW46UzNjdXJl"),
            ("the wifi password is hunter2", "hunter2"),
            ("wifi password is $cCn!b-ym*mi+SFpKY", "$cCn!b-ym*mi+SFpKY"),
            ("wifi password is +GbPtSJBUfUyiK$", "+GbPtSJBUfUyiK$"),
            ("password: &Rapid4916", "&Rapid4916"),
            ("password: winter.2026", "winter.2026"),
            ("password: 1024u33x", "1024u33x"),
            ("if password == \"hunter2\":", "hunter2"),
            ("SECRET = b\"k2h8\"", "k2h8"),
            // Cookies of a login
            (
                "Cookie: theme=dark; PHPSESSID=el4ukv0kqbvoirg7nkp4dncpk3; lang=en",
                "el4ukv0kqbvoirg7nkp4dncpk3",
            ),
            (
                "Set-Cookie: sessionid=gpl4qfkrbh7vyi8f; Path=/",
                "gpl4qfkrbh7vyi8f",
            ),
            (
                "ASP.NET_SessionId=hyqvpl45bq1lxpfqvhl5fyqr",
                "hyqvpl45bq1lxpfqvhl5fyqr",
            ),
            (
                "office wifi password is P@ssword-Staging",
                "P@ssword-Staging",
            ),
        ] {
            assert_eq!(one(line).as_deref(), Some(value), "{line}");
        }
    }

    /// 40 hex digits, as in a hash.
    fn hex() -> String {
        "0f3a9c5e7b".repeat(4)
    }

    #[test]
    fn finds_random_values_near_a_hint() {
        for value in [key("", 24), key("+/", 38), hex()] {
            for line in [
                format!("here's the staging key, rotate it after the demo: {value}"),
                format!("partnerKey: \"{value}\","),
                format!("Cookie: session={value}; lang=en"),
                format!("signingKey={value}"),
            ] {
                assert_eq!(one(&line), Some(value.clone()), "{line}");
            }
            // `%3A` is a colon, and too close to leave out.
            assert_eq!(
                one(&format!("connect.sid=s%3A{value}")),
                Some(format!("3A{value}"))
            );
            // Hashes, public keys and other keys
            for line in [
                format!("gpg: using RSA key {value}"),
                format!("Cache restored from key: npm-{value}"),
                format!("key id {value}"),
                format!("commit {value}"),
            ] {
                assert_eq!(secrets(&line), vec![], "{line}");
            }
        }
        // The space before the value was lost.
        let random = key("+", 38);
        assert_eq!(one(&format!("secret{random}")), Some(random));
        for line in [
            format!("publishable key {}", key("pk_live_", 24)),
            format!("deploy key ssh-ed25519 {}", key("AAAAC3", 40)),
            "ISO_Level2_Latch: Key = Key(ffi::GDK_KEY_ISO_Level2_Latch as u32);".to_string(),
            "key: MyCompany2026ProductLaunchPlan".to_string(),
            "SetKey: Dot11ExtSetKeyMappingKey1".to_string(),
            "partnerKey: order_id2".to_string(),
            "session: mycompany2026productlaunchplan".to_string(),
            format!("cookie integrity sha512-{}", key("", 86)),
        ] {
            assert_eq!(secrets(&line), vec![], "{line}");
        }
    }

    #[test]
    fn finds_names_and_values_the_ocr_misread() {
        for (line, value) in [
            ("SESSI0N_SECRET=c6295e6af007", "c6295e6af007"),
            ("SMTP PASSw0RD=Winter2026!", "Winter2026!"),
            ("sessionsecret: \"5-tTsrQSxo0\",", "5-tTsrQSxo0"),
            (
                "sessionsecret • . \"ad334438f1d49c3e\",",
                "ad334438f1d49c3e",
            ),
            ("PASSWORD — \"SilverMaple2192$\"", "SilverMaple2192$"),
            ("\"PASSWORD\": \"Blue-ri ger4084S\",", "Blue-ri ger4084S"),
            // Signs that two passes both read, and a lost `_`.
            ("\"PASSWORD\": \": \"LuckyMaple2568\",", "LuckyMaple2568"),
            ("\"PASSWORD\":\". \"S3cure#Admin\",", "S3cure#Admin"),
            ("\"PASSWORD\": \"I\"MightyMaple359$\",", "MightyMaple359$"),
            ("DB_PASSWORD=letmein 2026", "letmein 2026"),
            ("DB_PASSWORD=letmein 2e26", "letmein 2e26"),
            ("password: Qw3rty ! 2026", "Qw3rty ! 2026"),
            ("AWS SECRET ACCESSs_KEY=\"ApsRkBnag\"", "ApsRkBnag"),
        ] {
            assert_eq!(one(line).as_deref(), Some(value), "{line}");
        }
        // Split at narrow letters, but not into the next word.
        let line = glued(&["DB_PASSWORD=Rapi", "dTiger5676*", "please"]);
        assert_eq!(
            secrets_in(&line),
            vec![(PASSWORD, "RapidTiger5676*".to_string())]
        );
    }

    /// The values found in lines of (words, left edge, top).
    fn apart(lines: &[(&str, f32, f32)]) -> Vec<String> {
        let lines: Vec<Line> = lines
            .iter()
            .map(|(line, x, y)| {
                let words: Vec<&str> = line.split(' ').collect();
                shifted(layout(&words, 8.0, *y), *x)
            })
            .collect();
        let texts: Vec<Text> = lines.iter().map(|line| Text::new(&[line])).collect();
        find_apart(&texts, &Wraps::new(&texts))
            .into_iter()
            .map(|hit| texts[hit.parts[0].0].string(hit.parts[0].1.clone()))
            .collect()
    }

    #[test]
    fn finds_values_read_apart_from_their_name() {
        // Further right on the row, what's between them lost.
        assert_eq!(
            apart(&[
                ("\"f962916a7c78cee2\",", 90.0, 0.0),
                ("\"Secret", 0.0, 0.0),
                ("\"Issuer\":", 0.0, 20.0),
            ]),
            vec!["f962916a7c78cee2"]
        );
        assert_eq!(
            apart(&[
                ("\"PASSWORD\" •", 0.0, 0.0),
                ("\"ccQ$pbc8hFAqGR8p\",", 90.0, 0.0),
            ]),
            vec!["ccQ$pbc8hFAqGR8p"]
        );
        assert_eq!(
            apart(&[
                ("SECRET KEY", 0.0, 0.0),
                ("= \"61cfeaf9fdd001fb\"", 80.0, 1.0)
            ]),
            vec!["61cfeaf9fdd001fb"]
        );
        assert_eq!(
            apart(&[("Key Content", 0.0, 0.0), (". hunter2-prod", 150.0, 0.0)]),
            vec!["hunter2-prod"]
        );
        assert_eq!(
            apart(&[
                ("define( 'DB_PASSWORD' ,", 0.0, 0.0),
                ("'BlueFalcon'", 230.0, 0.0),
                (");", 330.0, 0.0),
            ]),
            vec!["BlueFalcon"]
        );
        // The first quote wasn't read.
        assert_eq!(
            apart(&[
                ("define( 'AUTH_KEY',", 0.0, 0.0),
                ("k2;h8</Qx9' );", 230.0, 0.0),
            ]),
            vec!["k2;h8</Qx9"]
        );
        let random = key("", 40);
        let quoted = format!("\"{random}\",");
        assert_eq!(
            apart(&[("partnerKey", 0.0, 0.0), (&quoted, 80.0, 1.0)]),
            vec![random.clone()]
        );
        // On the next line: a sentence that wraps, a note, a command's output.
        assert_eq!(
            apart(&[
                ("Your access is ready. Temporary password:", 0.0, 0.0),
                ("letmein 2026", 0.0, 15.0),
            ]),
            vec!["letmein 2026"]
        );
        for before in [
            "aws secret_access_key (staging):",
            "here's the staging key, rotate it after the demo:",
        ] {
            assert_eq!(
                apart(&[(before, 0.0, 0.0), (&random, 0.0, 15.0)]),
                vec![random.clone()]
            );
        }
        // In a form, with a box around it.
        assert_eq!(
            apart(&[
                ("Secret access key", 0.0, 0.0),
                ("k2h8-Qx9TtLw0cZr", 15.0, 26.0),
            ]),
            vec!["k2h8-Qx9TtLw0cZr"]
        );
        assert_eq!(
            apart(&[
                ("Password", 0.0, 0.0),
                ("correct-horse-battery-9", 0.0, 13.0),
            ]),
            vec!["correct-horse-battery-9"]
        );
        assert_eq!(
            apart(&[
                ("> echo $env:TWILIO_AUTH_TOKEN", 0.0, 0.0),
                (&hex(), 0.0, 15.0),
            ]),
            vec![hex()]
        );
    }

    #[test]
    fn finds_a_secret_again_without_its_name() {
        let again = |lines: &[&str]| {
            let lines: Vec<Line> = lines
                .iter()
                .map(|line| spaced(&line.split(' ').collect::<Vec<_>>()))
                .collect();
            let reading = Reading {
                lines: lines
                    .into_iter()
                    .enumerate()
                    .map(|(n, line)| lowered(line, 40.0 * n as f32))
                    .collect(),
                ..Reading::default()
            };
            let found = detect(&reading, &WordList::default()).into_iter();
            found.map(|f| f.text).collect::<Vec<_>>()
        };
        assert_eq!(
            again(&[
                "DB_PASSWORD=Winter2026!",
                "login with Winter2026! failed",
                "Winter2026 sale"
            ]),
            vec!["Winter2026!", "Winter2026!"]
        );
        // An ordinary word stays elsewhere.
        assert_eq!(
            again(&["POSTGRES_PASSWORD=postgres", "image: postgres:16"]),
            vec!["postgres"]
        );
    }

    #[test]
    fn what_comes_after_a_name_is_often_something_else() {
        for lines in [
            // A package, and what's said about it.
            &[
                ("\"node_modules/jsonwebtoken\":", 0.0, 0.0),
                ("\"version", 16.0, 15.0),
            ][..],
            // An empty value, and the line after it.
            &[("DB_PASSWORD=", 0.0, 0.0), ("DB_HOST=10.0.0.5", 0.0, 15.0)],
            // Labels in a form or a table.
            &[("Password", 0.0, 0.0), ("Confirm password", 90.0, 0.0)],
            &[
                ("New password", 0.0, 0.0),
                ("At least 12 characters", 0.0, 15.0),
            ],
            // Too far below, or not under the name's line.
            &[("Token:", 0.0, 0.0), ("a8f5f167f44f4964", 0.0, 60.0)],
            &[("Token:", 0.0, 0.0), ("a8f5f167f44f4964", 200.0, 15.0)],
            // Python's `pass`.
            &[
                ("def run(self): pass", 0.0, 0.0),
                ("(extra78, x) = 'xy'", 0.0, 15.0),
            ],
            &[("... pass", 0.0, 0.0), ("Run4_x2-7", 0.0, 15.0)],
        ] {
            assert_eq!(apart(lines), Vec::<String>::new(), "{lines:?}");
        }
    }

    #[test]
    fn leaves_what_isnt_a_secret() {
        for line in [
            // Names that end in something else
            "PASSWORD_MIN_LENGTH=12",
            "max_tokens: 4096",
            "secretary: Lena-4 Walsh",
            "compass: N42-E7",
            "primary_key: order_id2",
            "STRIPE_PUBLISHABLE_KEY=pk_live_a1b2c3d4",
            // Stand-ins
            "password: ********",
            "password=${DB_PASSWORD}",
            "DB_PASSWORD=$DB_PASSWORD",
            "api_key: <your-api-key>",
            "API_KEY=your-api-key",
            "secret key sk_live_...a1B2",
            // Names and places
            "kubectl get secret my-tls-cert-2026",
            "fields = ['username', 'password', 'confirm-password', 'email']",
            "('http', 'dana', 'password', 'proxy.example.com:3128')",
            "Err(Error::Token), \"failed for utf8 char i: {}\");",
            "Pass: \"If the top is another 'when', then one is enough\"",
            "P5K Aa23A",
            "define('AUTH_KEY', 'your-unique-phrase');",
            "net use Z: \\\\nas\\files-2026 /user:dana /persistent:yes",
            "net use Z: \\\\nas\\files-2026 * /user:dana",
            "runas /user:office\\dana setup-2.exe",
            "the password is *Required*",
            "Security key : present",
            "WPA2-PSK AES",
            "PWD=/home/dana/api-v2",
            "admin at 10.0.0.1/api-v2",
            "user / Projects-2 / README.md",
            // Code
            "hashed_password VARCHAR(255) NOT NULL,",
            "usage: login <user> <password>",
            "password: string;",
            "password = getpass.getpass()",
            "token: config.auth.token,",
            "secret = os.environ[\"SECRET_KEY\"]",
            "password=password, timeout=30",
            "token = next(tokens)",
            "pub paren_token: token::Paren,",
            "struct_token: Token![struct],",
            "semi_token: Option<Token![;]>,",
            "fn login(user: &str, password: &str)",
            "const TIMESTAMP_TOKEN: &'static str",
            "pw_passwd: *mut c_char,",
            "let token = &self.cached_token;",
            "Password: LSA_UNICODE_STRING,",
            "SYS_memfd_secret: c_long = __X32_SYSCALL_BIT + 447;",
            "cached_token: CachedToken<'i>,",
            "The password is argon2id hashed",
            "MATCH_PASS = 0x04,",
            "const ERROR_NO_TOKEN: WIN32_ERROR = 1008u32;",
            "const ERR_WRONG_PASSWORD: i32 = -2147212282i32;",
            "#define MAX_TOKEN 65536UL",
            "uint32_t token: uint64_t,",
            "token = settings.oauth2_token",
            "fn derive_from(master_key: &[u8]) -> Self {",
            "fn open(token: Option<*const u16>)",
            "id-token: write",
            "} else if (token === LEFT_BRACE) {",
            "elif token == 'account':",
            "return token !== constants2.END_OF_INPUT;",
            "if cache_token != current_token:",
            "if not mod or token != \"import\":",
            "pbkdf2(password=b'password', salt=b'salt')",
            "$auth = \"auth=Bearer $token\\001\\001\";",
            "our $exists_token = \\undef;",
            "token: `Basic ${Buffer.from(user)}`",
            "one complete token (whitespace_split=True).",
            "with password C<$pass>.",
            "if (password != \"none given\") {",
            "my $auth_token = 'auth_token';",
            "$pass = $e->pass;",
            "callback(pass => $opt{password})",
            "my ($token) = $client->client_start",
            "token = (NAME, 'Hello')",
            "USER_PASSWD = \"%s:%s\" % (USER, PASSWD)",
            "$out = $as->{pass} ? \"PASS\" : \"FAIL\";",
            "root / 'foo.txt').read_text(",
            "2 GiB, pass force_zip64 to use",
            "the user may pass utf8mb4 as the charset",
            "HKEY\\CLSID\\{51EEE242-AD87-11d3-9C1E-0090278BBD99}",
            "password: str",
            "SecurityKey = \"security-key\",",
            "sessionId: string",
            "session_id: 42",
            "session_id: order-2",
            "\"sid\":\"20190408T191610.507018Z-H9b68c35f-P000059a8\"",
            "session id 51eee242-ad87-41d3-9c1e-0090278bbd99",
            "Session ID: 51eee242-ad87-41d3-9c1e-0090278bbd99",
            "System.Data, PublicKeyToken=b77a5c561934e089",
            // Text
            "Password: Required",
            "Token: (none)",
            "The password is SHA256 hashed",
            "Can you pass @Kim the link",
            "Your password is incorrect.",
            "The password is case-sensitive",
            "\"password\": \"Enter your password\"",
            "Forgot password? Reset it",
            "token expired 14 days ago",
            "first pass 1200ms, second pass 90ms",
            "Token: 4096",
            "Bearer 2026-06-23T18:39:39.756Z",
            "Password: 8-20 characters",
            "Copy your secret key. Copy it now: you won't see it again",
            "fix secret validation results #434",
            "AWS_ACCESS_KEY ID=AKIAJF374B",
            "Settings / Accounts-2 / Users",
            // Commands
            "Pass `--target aarch64-apple-darwin` or similar",
            "docker run -p 5432:5432 postgres:16",
            "ssh -p2222 deploy@example.com",
        ] {
            assert_eq!(secrets(line), vec![], "{line}");
        }
    }
}

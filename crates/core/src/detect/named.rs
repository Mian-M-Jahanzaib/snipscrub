//! Secrets that only their name gives away: `DB_PASSWORD=...`,
//! `"client_secret": "..."`, `the wifi password is ...`. The value after the
//! name is hidden, not the name. How much the value has to
//! look like a secret depends on how it's written: in quotes or in a `.env`
//! line almost anything counts, while in a sentence most words after
//! `password` are just words. After `key` or `cookie` alone, only what looks
//! random is hidden.

use std::ops::Range;

use super::between::{
    LEADS, QUOTES, Sign, after_signs, after_value_word, paired, sets, value, value_start,
};
use super::keys::{look_alike, word_at};
use super::looks::{
    code, from_base64, in_name, in_words, is_odd, is_option, is_password, is_plain, is_uuid, kinds,
    looks_random, no_words, odd_capitals, odd_letters, of_words, pair, passphrase, phrase, place,
    stands_in, stands_out, starts_with_prompt,
};
use super::noted::LOGIN_WORDS;
use super::number::{space, words_before};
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
    (PASSWORD, &["mdp"]),
    (PASSWORD, &["wachtwoord"]),
    (PASSWORD, &["haslo"]),
    (PASSWORD, &["heslo"]),
    (PASSWORD, &["parola"]),
    (PASSWORD, &["sifre"]),
    (PASSWORD, &["losenord"]),
    (PASSWORD, &["losenordet"]),
    (PASSWORD, &["passord"]),
    (PASSWORD, &["passordet"]),
    (PASSWORD, &["adgangskode"]),
    (PASSWORD, &["adgangskoden"]),
    (PASSWORD, &["salasana"]),
    (PASSWORD, &["jelszo"]),
    (PASSWORD, &["geslo"]),
    (PASSWORD, &["lozinka"]),
    (PASSWORD, &["лозинка"]),
    (PASSWORD, &["парола"]),
    (PASSWORD, &["пароль"]),
    (PASSWORD, &["κωδικός"]),
    (PASSWORD, &["密码"]),
    (PASSWORD, &["密碼"]),
    (PASSWORD, &["パスワード"]),
    (PASSWORD, &["비밀번호"]),
    (PASSWORD, &["identified", "by"]),
    (PASSWORD, &["security", "key"]),
    (PASSWORD, &["pin"]),
    (PASSWORD, &["pin", "code"]),
    (PASSWORD, &["access", "code"]),
    (PASSWORD, &["authentication", "code"]),
    (PASSWORD, &["backup", "code"]),
    (PASSWORD, &["confirmation", "code"]),
    (PASSWORD, &["login", "code"]),
    (PASSWORD, &["recovery", "code"]),
    (PASSWORD, &["recovery", "key"]),
    (PASSWORD, &["security", "code"]),
    (PASSWORD, &["verification", "code"]),
    (PASSWORD, &["one", "time", "code"]),
    (PASSWORD, &["otp"]),
    (PASSWORD, &["otp", "code"]),
    (PASSWORD, &["shared", "key"]),
    // `ConvertTo-SecureString "..."` in PowerShell
    (PASSWORD, &["secure", "string"]),
    // How `netsh wlan show profile` shows a Wi-Fi password.
    (PASSWORD, &["key", "content"]),
    (PASSWORD, &["schlusselinhalt"]),
    (PASSWORD, &["contenu", "de", "la", "cle"]),
    (PASSWORD, &["contenido", "de", "la", "clave"]),
    (PASSWORD, &["contenuto", "chiave"]),
    (PASSWORD, &["conteudo", "da", "chave"]),
    (PASSWORD, &["sleutelinhoud"]),
    (PASSWORD, &["zawartosc", "klucza"]),
    (PASSWORD, &["содержимое", "ключа"]),
    (PASSWORD, &["关键内容"]),
    (PASSWORD, &["主要なコンテンツ"]),
    (PASSWORD, &["키", "콘텐츠"]),
    // `Network security key` in German
    (PASSWORD, &["sicherheitsschlussel"]),
    (PASSWORD, &["wlan", "schlussel"]),
    (SECRET, &["secret"]),
    (SECRET, &["token"]),
    (SECRET, &["bearer"]),
    (SECRET, &["api", "key"]),
    (SECRET, &["secret", "key"]),
    (SECRET, &["secret", "string"]),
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
/// What a shorter one can be glued to all the same: `dbpass`, `rootpw`.
const GLUED_TO: &[&str] = &[
    "admin", "bind", "db", "ftp", "http", "ldap", "login", "mail", "my", "mysql", "pg", "proxy",
    "redis", "require", "root", "smtp", "sql", "user", "wifi",
];
/// Words in front of a name that are all part of the label: `Default
/// password:`.
const LABELS: &[&str] = &[
    "account",
    "admin",
    "administrator",
    "current",
    "database",
    "db",
    "default",
    "email",
    "fi",
    "guest",
    "initial",
    "login",
    "master",
    "my",
    "new",
    "old",
    "our",
    "root",
    "router",
    "server",
    "temp",
    "temporary",
    "the",
    "user",
    "wi",
    "wifi",
    "your",
];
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
/// The most characters between a name and its value: a sentence may have
/// words there.
const SIGNS: usize = 64;
/// The most words after a name with who or what it's for.
const LABEL_WORDS: usize = 5;
/// The most signs and spaces between `auth` and a login in base64.
const LOGIN_SIGNS: usize = 8;
/// How far to the right of a name its value may be, in line heights, when
/// the OCR read them apart.
const RIGHT: f32 = 20.0;
/// How far below the name's line, and how far left or right of where that
/// line starts: further right if there's a box around the value.
const BELOW: f32 = 1.8;
const ALIGN: f32 = 1.0;
const IN_BOX: f32 = 1.6;
const LISTED: f32 = 8.0;

/// Names and values in one run of text.
pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let mut found: Vec<Match> = Vec::new();
    let mut k = 0;
    while k <= c.len() {
        let hit = named_at(c, k)
            .or_else(|| encoded_login(c, k))
            .or_else(|| before_name(c, k));
        k = match hit {
            Some((rule, chars)) => {
                let end = chars.end;
                found.push(Match { rule, chars });
                // It may be before the name.
                end.max(k + 1)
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

/// The same in a row that the OCR read in pieces, where only what a call or a
/// list gives a name is sure enough: `{ name: DB_PASSWORD, value: "..." }`,
/// `define('AUTH_KEY', '...')`, a login in base64.
pub(super) fn find_given(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let given = |end: usize| {
        let (_, name) = name_before(c, end)?;
        let quotes = c[end..].iter().take_while(|c| QUOTES.contains(**c)).count();
        let given = sets(c, name) || paired(c, end + quotes).is_some();
        given.then(|| named_at(c, end)).flatten()
    };
    let found = (1..=c.len()).filter_map(|end| given(end).or_else(|| encoded_login(c, end)));
    found.map(|(rule, chars)| Match { rule, chars }).collect()
}

/// Names that end one run of text and whose value starts another: to the
/// right on the same row, where the OCR lost what's between them, or on the
/// line below, where the text wraps or a form puts it.
pub(super) fn find_apart(texts: &[Text], wraps: &Wraps) -> Vec<Hit> {
    let boxes: Vec<Option<Rect>> = texts.iter().map(Text::bounds).collect();
    let mut hits = Vec::new();
    for (run, (text, name_box)) in texts.iter().zip(&boxes).enumerate() {
        let (Some(mut name), Some(name_box)) = (ends_in_name(&text.chars), name_box) else {
            continue;
        };
        // `define(` may be a piece by itself, before `'AUTH_KEY',`.
        let row = wraps.up_to(texts, run).filter(|_| name.listed);
        if let Some(whole) = row.and_then(|row| ends_in_name(&row.chars)) {
            name = whole;
        }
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
                let value = starts_with_value(&name, &line.text)?;
                Some(line.parts(&line.value(name.rule.unwrap_or(SECRET), value)?))
            });
            wrapped.or_else(|| {
                let value = starts_with_value(&name, &texts[run])?;
                Some(vec![(run, value)])
            })
        });
        if let Some(parts) = value {
            hits.push(Hit {
                rule: name.rule.unwrap_or(SECRET),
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

/// How far `b` is to the right of `a`, if it's on the same row and near.
pub(super) fn to_the_right(a: &Rect, b: &Rect) -> Option<f32> {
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
    // `value: ...` starts where the `name:` before the name does.
    let listed = after_value_word(&text.chars, 0).is_some();
    let left = if listed { LISTED } else { ALIGN };
    (near && indent > -left * height && indent < right * height).then_some(gap)
}

/// A name that ends a run of text.
struct Name {
    /// Its rule, or `None` if it only hints at a secret (see `HINTS`).
    rule: Option<&'static str>,
    /// Whether a `:` or `=` follows it.
    signed: bool,
    /// Whether it's a value itself, as in `"name": "DB_PASSWORD",`, so that
    /// its own comes after `"value":`.
    listed: bool,
}

/// The name that ends `c`.
fn ends_in_name(c: &[char]) -> Option<Name> {
    let last = c.iter().rposition(|c| !matches!(*c, ' ' | SOFT))?;
    if c[last] == ',' {
        let quote = |c: &&char| QUOTES.contains(**c) || matches!(**c, ' ' | SOFT);
        let end = last - c[..last].iter().rev().take_while(quote).count();
        let (rule, name) = name_before(c, end)?;
        // `define('DB_PASSWORD',`
        let signed = sets(c, name);
        return Some(Name {
            rule: Some(rule),
            signed,
            listed: !signed,
        });
    }
    // The OCR reads a `:` as `•` at times.
    let is_sign = |&&c: &&char| QUOTES.contains(c) || matches!(c, ':' | '=' | '•' | ' ' | SOFT);
    let signs = c.iter().rev().take_while(is_sign).count();
    let mut end = c.len() - signs;
    let signed = c[end..].iter().any(|c| matches!(c, ':' | '='));
    // `secret_access_key (staging):`, `password (temporary)`
    if c[..end].last() == Some(&')') {
        end = c[..end].iter().rposition(|&c| c == '(')?;
        end -= usize::from(end > 0 && space(c, end - 1));
    }
    if let Some((rule, name)) = name_before(c, end) {
        // `pass` alone does nothing in Python.
        let pass = c[name..end] == ['p', 'a', 's', 's'];
        let before = c[..name].iter().rev().find(|c| !matches!(**c, ' ' | SOFT));
        let alone = before.is_none_or(|c| !in_name(*c));
        return (signed || !pass || !alone).then_some(Name {
            rule: Some(rule),
            // `define('DB_PASSWORD'`, its comma lost
            signed: signed || end < c.len() && sets(c, name),
            listed: false,
        });
    }
    // `password for Grace:`
    if signed && let Some(rule) = label_for(c, end) {
        return Some(Name {
            rule: Some(rule),
            signed: false,
            listed: false,
        });
    }
    // `the staging key, rotate it after the demo:`
    let near = if signed { NEAR } else { 2 };
    hinted(&words_before(c, end, near)).then_some(Name {
        rule: None,
        signed,
        listed: false,
    })
}

/// The rule of the name that `c[..end]` ends in with who or what it's for:
/// `password for Grace`, `passwort für das WLAN`.
fn label_for(c: &[char], end: usize) -> Option<&'static str> {
    let mut end = end;
    for _ in 0..LABEL_WORDS {
        let start = c[..end].iter().rposition(|c| matches!(*c, ' ' | SOFT))? + 1;
        let word = string(c, &(start..end)).to_lowercase();
        end = start - 1;
        if LEADS.contains(&word.as_str()) {
            return name_before(c, end).map(|(rule, _)| rule);
        }
    }
    None
}

/// The value `text` starts with, if it's likely that of the `name` in another
/// run.
fn starts_with_value(name: &Name, text: &Text) -> Option<Range<usize>> {
    let c = &text.chars;
    // The OCR reads a `:` by itself as `.` at times, and a `=` as `-`. What
    // starts with "- `" is in a list.
    let quote = matches!(c.get(2), Some('"' | '\''));
    let read = c.first() == Some(&'.') || c.first() == Some(&'-') && quote;
    let misread = read && space(c, 1);
    let (start, sign, quoted) = after_signs(c, if misread { 2 } else { 0 });
    // After `sudo passwd`, a terminal asks or goes on.
    if starts_with_prompt(c) {
        return None;
    }
    // `- name: DB_PASSWORD` and then `value: ...`
    if let Some((from, quoted)) = after_value_word(c, start) {
        let value = value(c, from, quoted, Sign::Set);
        let text = string(c, &value);
        return likely(name.rule?, &text, Sign::Set, quoted, true).then_some(value);
    }
    if name.listed {
        return None;
    }
    let Some(rule) = name.rule else {
        return random_values(text).find(|value| value.start == start);
    };
    let sign = if name.signed || misread || sign == Sign::Set {
        Sign::Set
    } else {
        Sign::Space
    };
    // `API key` below `Password` names what's below it, and `'NONCE_KEY',`
    // below another what's after it.
    let last = c.iter().rposition(|c| c.is_alphanumeric())?;
    let all = &c[start.min(last)..=last];
    let constant = all.iter().all(|c| c.is_uppercase() || *c == '_');
    if name_before(c, last + 1).is_some_and(|(_, name)| name <= start || constant) {
        return None;
    }
    // `1144 Egnt+NovW3g IXI Pvkz`, `Rapi dFa1 con5834*`: the OCR put spaces
    // in it. A thin letter it starts with may be a piece too: `1 etmein_2026`.
    if c.contains(&SOFT) && !c.contains(&' ') {
        let all = string(c, &(start..c.len()));
        let thin = c.get(start).is_some_and(|c| THIN.contains(c)) && space(c, start + 1);
        let from = start + if thin { 2 } else { 0 };
        let words = (from..c.len()).any(|k| c[k] == SOFT && word_at(c, k + 1));
        if looks_random(&all) || !quoted && !words && rule == PASSWORD && is_password(&all) {
            return Some(start..c.len());
        }
    }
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
    let value = in_link(c, name, value(c, start, quoted, sign));
    // `["password", "password2"]` is a list of names.
    let listed = c[end..value.start].contains(&',');
    let ends_run = value.end + 2 >= c.len() && !listed;
    // `storePassword '...'` alone on its line
    let setting = sign == Sign::Space && quoted && ends_run && name_starts_run(c, name);
    let sign = if is_given(c, name..end, sign, &value) {
        Sign::Env
    } else if setting {
        Sign::Set
    } else {
        sign
    };
    let before = words_before(c, name, 3);
    let label = before.len() < 3 && before.iter().all(|word| LABELS.contains(&word.as_str()));
    // `my $password = shift;` is code.
    let label = label && !c[..name].contains(&'$');
    let line = (label || name_starts_run(c, name)) && ends_run;
    // `zip password hunter2`, but not `please pass utf8mb4`
    let short = before.len() < 3 && !c[..name].contains(&'$') && end - name > 4;
    let line = line || short && sign == Sign::Space && ends_run;
    let sign = match before[..before.len().min(2)].last() {
        // `user root pass hunter2`, `the network is office, password hunter2`
        Some(word) if ends_run && sign == Sign::Space && rule == PASSWORD => {
            let login = LOGIN_WORDS.contains(&word.as_str());
            let listed = c[..name].ends_with(&[',', ' ']);
            if login || listed { Sign::Is } else { sign }
        }
        _ => sign,
    };
    let text = string(c, &value);
    // `Secret Santa 2026`, `Password Manager 2026`, `Password strength: 80%`
    let title = text.split_once(' ').is_some_and(|(word, number)| {
        let digits = number.trim_end_matches('%');
        let year = sign == Sign::Space && number.len() == 4 || digits.len() < number.len();
        let word = word.trim_end_matches(':');
        year && digits.chars().all(|c| c.is_ascii_digit()) && word.chars().all(char::is_alphabetic)
    });
    if title || passes(c, name..end, &value) {
        return None;
    }
    // `PIN: 4829`, `SIM PIN 4829`, `passcode 482913`, but not `pin 1024`, which
    // may be one of a chip
    let digits = matches!(text.len(), 4..=8) && text.chars().all(|c| c.is_ascii_digit());
    let word = &c[name..end];
    let code = word.starts_with(&['P', 'I', 'N'])
        || ["passcode", "otp"]
            .iter()
            .any(|code| starts_with(word, code))
        || ends_in_code(word);
    let digits = digits && (sign != Sign::Space || ends_run && code);
    if starts_with(word, "pin") || digits && code {
        return digits.then_some((rule, value));
    }
    let named = !names_itself(c, name..end, &text) && !of_assembly(c, end);
    (named && likely(rule, &text, sign, quoted, line)).then_some((rule, value))
}

/// Whether a name is that of a code, such as `verification code`.
fn ends_in_code(name: &[char]) -> bool {
    let word = name.rsplit(|c| !c.is_alphanumeric()).next();
    word.is_some_and(|word| string(word, &(0..word.len())).eq_ignore_ascii_case("code"))
}

/// Whether `PASS` in `name` says that the test in `value` did, as in
/// `--- PASS: TestLogin2 (0.03s)` and `PASS: test_login2`.
fn passes(c: &[char], name: Range<usize>, value: &Range<usize>) -> bool {
    let alone = c[..name.start]
        .iter()
        .all(|c| matches!(*c, '-' | ' ' | SOFT));
    let test = starts_with(&c[value.start..], "test");
    let time = c[value.end..].starts_with(&[' ', '(']) || c[value.clone()].contains(&'/');
    alone && (test || time) && c[name] == ['P', 'A', 'S', 'S']
}

/// Whether the value is given to an option of a command or in a link, by its
/// `name`: `--password hunter2`, `-o user=dana,password=hunter2`,
/// `?user=dana&password=hunter2`. Then even a plain word counts.
fn is_given(c: &[char], name: Range<usize>, sign: Sign, value: &Range<usize>) -> bool {
    let is_space = |c: &char| matches!(*c, ' ' | SOFT);
    let start = c[..name.start].iter().rposition(is_space);
    let start = start.map_or(0, |k| k + 1);
    let text = string(c, value);
    // `--token TOKEN` in a manual stands for one.
    let small = text.contains(|c: char| c.is_lowercase() || c.is_ascii_digit());
    if !small || code(&text) || is_option(&text) {
        return false;
    }
    if sign == Sign::Set && c.get(name.end) == Some(&'=') {
        let before = c[..start].iter().rposition(|c| !is_space(c)).map(|last| {
            let word = c[..last].iter().rposition(is_space);
            word.map_or(0, |k| k + 1)..start
        });
        return starts_parameter(c, name.start)
            || is_option_name(&c[start..])
            || before.is_some_and(|word| is_option_name(&c[word]));
    }
    // The secrets of `--secret` have names.
    let option = string(c, &(start..name.end));
    let option = is_option_name(&c[start..]) && !option.contains('=') && option != "--secret";
    let number = text.chars().all(|c| c.is_ascii_digit());
    let quoted = value.start > 0 && QUOTES.contains(c[value.start - 1]);
    // At the end of a command as it's typed, or before its next option.
    let next = c[value.end..].iter().skip_while(|c| **c != ' ').nth(1);
    let prompt = |pair: &[char]| matches!(pair[0], '>' | '$' | '#' | '%') && is_space(&pair[1]);
    let typed = next.is_none() && c[..start].windows(2).any(prompt);
    // `abcd-efgh-ijkl-mnop`, as Apple makes them
    let parts = text.matches('-').count() >= 2 || phrase(&text);
    let sure = quoted || number || parts || is_password(&text) || next == Some(&'-') || typed;
    option && sign == Sign::Space && sure
}

/// Whether `word` starts with an option's name: `--password`, `"-Token",`.
fn is_option_name(word: &[char]) -> bool {
    let open = |c: &&char| QUOTES.contains(**c) || matches!(**c, '[' | '(');
    let dashes = word.iter().skip_while(open).take_while(|c| **c == '-');
    let dashes = dashes.count();
    let first = word.iter().skip_while(open).nth(dashes);
    matches!(dashes, 1 | 2) && first.is_some_and(|c| c.is_ascii_alphabetic())
}

/// Whether the name at `name` is a parameter's in a link or in what a form
/// sends: `...&password=`.
fn starts_parameter(c: &[char], name: usize) -> bool {
    let of_name = |c: &&char| in_name(**c) || matches!(**c, '-' | '.' | '[');
    let len = c[..name].iter().rev().take_while(of_name).count();
    let before = &c[..name - len];
    matches!(before.last(), Some('?' | '&')) || before.ends_with(&['&', 'a', 'm', 'p', ';'])
}

/// The `value` of the name at `name` without the parameters after it, if
/// it's in a link or in what a form sends.
fn in_link(c: &[char], name: usize, value: Range<usize>) -> Range<usize> {
    let before = c[..name].iter().rev().take_while(|c| **c != ' ');
    let link = before.clone().any(|c| *c == '?');
    // `Tr0ub4dor&3` has no other after it.
    let another = |k: usize| {
        let name = c[k + 1..].iter().take_while(|c| in_name(**c)).count();
        name > 0 && matches!(c.get(k + 1 + name), Some('=' | ';'))
    };
    let ends = |k: &usize| c[*k] == '&' && another(*k) || c[*k] == '#' && link;
    match value.clone().find(ends) {
        Some(end) if starts_parameter(c, name) => value.start..end,
        _ => value,
    }
}

/// The login in base64 after the `auth` that ends at `end`, as Docker and npm
/// keep it (`"auth": "ZGFuYT..."`), or after `Authorization: Basic`.
fn encoded_login(c: &[char], end: usize) -> Option<(&'static str, Range<usize>)> {
    word_before(c, end, "auth").or_else(|| word_before(c, end, "basic"))?;
    // The OCR may misread the signs between, or read some twice:
    // `"auth".• "ZGFu..."`, `"auth": '"ZGFu..."`.
    let signs = c[end..].iter().take_while(|c| !c.is_alphanumeric()).count();
    let start = end + signs;
    if !(1..=LOGIN_SIGNS).contains(&signs) || start == c.len() {
        return None;
    }
    let value = value(c, start, QUOTES.contains(c[start - 1]), Sign::Set);
    let login = from_base64(&string(c, &value));
    let printable = login.iter().filter(|b| matches!(b, b' '..=b'~')).count();
    let colon = login.iter().position(|b| *b == b':').unwrap_or_default();
    // A character or two may be misread, that of the `:` too.
    let whole = login.len() >= 8 && printable * 10 >= login.len() * 8;
    let most = login.len() >= 12 && printable + 1 == login.len();
    (whole && colon > 0 || most).then_some((SECRET, value))
}

/// The value before the name that ends at `end`: `use ... as the password`,
/// `... is the password`.
fn before_name(c: &[char], end: usize) -> Option<(&'static str, Range<usize>)> {
    let after = c.get(end).copied().unwrap_or('.');
    let ends = ".,;!)".contains(after) || after == ' ' && !space(c, end + 1);
    let (rule, name) = name_before(c, end).filter(|_| ends)?;
    if after == ' ' {
        let next: String = c[end + 1..].iter().take_while(|c| **c != ' ').collect();
        if !["for", "to", "on", "of", "and", "then"].contains(&next.as_str()) {
            return None;
        }
    }
    let mut at = name;
    for _ in 0..4 {
        let word = word_ending(c, at)?;
        let text = string(c, &word).to_lowercase();
        if text == "as" || text == "is" {
            let mut value = word_ending(c, word.start)?;
            // `482913 is the verification code`, `Shop:482913 is your ...`
            let digits = c[value.clone()].iter().rev();
            let code = value.end - digits.take_while(|c| c.is_ascii_digit()).count();
            let alone = code == value.start || c[code - 1] == ':';
            if alone && matches!(value.end - code, 4..=8) && ends_in_code(&c[name..end]) {
                return Some((rule, code..value.end));
            }
            let quote = |k: usize| QUOTES.contains(c[k]);
            while value.len() > 1 && quote(value.start) {
                value.start += 1;
            }
            while value.len() > 1 && quote(value.end - 1) {
                value.end -= 1;
            }
            let text = string(c, &value);
            let secret = is_password(&text) && likely(rule, &text, Sign::Is, false, false);
            return secret.then_some((rule, value));
        }
        if !text.chars().all(|c| c.is_alphabetic()) {
            return None;
        }
        at = word.start;
    }
    None
}

/// The word that ends before the spaces that end at `end`.
fn word_ending(c: &[char], end: usize) -> Option<Range<usize>> {
    let spaces = c[..end].iter().rev().take_while(|c| **c == ' ').count();
    let end = end - spaces;
    let start = end - c[..end].iter().rev().take_while(|c| **c != ' ').count();
    (spaces > 0 && start < end).then_some(start..end)
}

/// Whether the value that starts at `start` comes right after its name.
pub(super) fn has_name(c: &[char], start: usize) -> bool {
    (start.saturating_sub(SIGNS)..=start)
        .any(|end| named_at(c, end).is_some_and(|(_, value)| value.start == start))
}

/// Whether the value is its own name, as in `SecurityKey = "security-key"`
/// and `auth_token = 'auth_token'`, or that of a key: `security key YubiKey5`.
fn names_itself(c: &[char], name: Range<usize>, value: &str) -> bool {
    let letters = |c: &char| c.is_alphanumeric().then(|| c.to_ascii_lowercase());
    let word = value.trim_end_matches(|c: char| c.is_ascii_digit());
    let word = word.to_ascii_lowercase();
    let named = |of: &str| word.ends_with(of) && ends_with(&c[..name.end], of);
    let numbered = word.len() < value.len() && in_words(value) == word.len();
    if numbered && (named("key") || named("token")) {
        return true;
    }
    let before = c[..name.start].iter().rev().take_while(|c| in_name(**c));
    let name = name.start - before.count()..name.end;
    let value: Vec<char> = value.chars().filter_map(|c| letters(&c)).collect();
    let name: Vec<char> = c[name].iter().filter_map(letters).collect();
    name == value
}

/// Whether the name that ends at `end` is `PublicKeyToken`, which .NET shows
/// after a library's name and is the same for everyone.
fn of_assembly(c: &[char], end: usize) -> bool {
    ends_with(&c[..end], "publickeytoken")
}

/// Whether `c` starts with `word`, in small letters or capitals.
pub(super) fn starts_with(c: &[char], word: &str) -> bool {
    let start = c.iter().take(word.len());
    start.map(char::to_ascii_lowercase).eq(word.chars())
}

/// Whether `c` ends with `word`, in small letters or capitals.
fn ends_with(c: &[char], word: &str) -> bool {
    let end = c.iter().rev().take(word.len());
    end.map(char::to_ascii_lowercase).eq(word.chars().rev())
}

pub(super) fn string(c: &[char], range: &Range<usize>) -> String {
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
        let letters = c[..k]
            .iter()
            .rev()
            .take_while(|c| c.is_alphanumeric())
            .count();
        let glued: String = c[k - letters..k].iter().collect();
        let glued = GLUED_TO.contains(&glued.to_ascii_lowercase().as_str());
        let open = k == 0 || !c[k - 1].is_alphanumeric() || hump || glued;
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
    let other = |word: &String| OTHER_KEYS.contains(&word.as_str()) || word.starts_with("public");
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

/// Whether nothing but signs comes before the word that holds `name`.
fn name_starts_run(c: &[char], name: usize) -> bool {
    let before = &c[..name];
    let in_word = |c: &&char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.');
    let word = before.iter().rev().take_while(in_word).count();
    let rest = &before[..name - word];
    !rest.iter().any(|c| c.is_alphanumeric())
}

/// Whether `value` is likely a secret, by how it's written after a name.
/// `line` is whether the name and the value are all there is on the line.
pub(super) fn likely(rule: &str, value: &str, sign: Sign, quoted: bool, line: bool) -> bool {
    let has = |f: fn(char) -> bool| value.chars().any(f);
    let (lower, upper) = (has(char::is_lowercase), has(char::is_uppercase));
    let digit = has(|c| c.is_ascii_digit());
    let symbol = has(|c| !c.is_alphanumeric() && c != ' ');
    let inside = value
        .char_indices()
        .any(|(at, c)| is_odd(c) && at > 0 && at + 1 < value.len());
    let kinds = kinds(value);
    let length = value.chars().count();
    // `+GbPtSJBUfUyiK$`, but not `*Required*`
    let odd = kinds >= 3 && length >= 8 && has(is_odd) && in_words(value) * 5 < value.len() * 3;
    if length < 4 || is_plain(value) || stands_in(value) || pair(value) {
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
            let word = (line && !upper) || odd_letters(value, rule == PASSWORD);
            !code(value) && (digit || (symbol && kinds > 1) || word)
        }
        // In a sentence, `10:42pm` and `2026-06-23T18:39Z` are times.
        _ if text || code(value) || is_option(value) => false,
        _ if value.chars().filter(|c| c.is_alphabetic()).count() < 3 => false,
        Sign::Is => {
            let letters = odd_letters(value, rule == PASSWORD);
            (digit && length >= 6) || (kinds >= 3 && inside) || odd || letters
        }
        Sign::Space => {
            // `pass force_zip64 to ...` names a variable, and `letmein_2026`
            // alone after `Password` doesn't.
            let last = value.rsplit('_').next().unwrap_or_default();
            let year = last.len() == 4 && last.chars().all(|c| c.is_ascii_digit());
            let variable = !upper && value.contains('_') && value.chars().all(in_name);
            let variable = variable && !(line && year && rule == PASSWORD);
            let long = digit && length >= 16;
            let mixed = kinds >= 3 && (digit || (inside && length >= 8)) || odd;
            let letters = value.chars().all(|c| c.is_ascii_alphabetic());
            let random = letters && length >= 12 && no_words(value);
            let passcode = rule == PASSWORD && line && length >= 6 && odd_capitals(value);
            // `Password` and then `correct-horse-battery-9`. After `Secret`,
            // it's more likely a name.
            let words = rule == PASSWORD && line && (passphrase(value) || phrase(value));
            // `Password hunter2`, with nothing else on the line
            let alone = rule == PASSWORD && line && digit && length >= 6;
            let sure = alone || long || mixed || random || passcode;
            words || sure && !variable && !of_words(value)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::detect;
    use super::super::testing::{CHAR, glued, key, layout, lowered, shifted, spaced};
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
            ("\"PASSWORD\"- \"juJMgrz*YJGE_\",", "juJMgrz*YJGE_"),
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
            ("Hasło: orchid.glacier.15", "orchid.glacier.15"),
            ("Şifre: ginger56", "ginger56"),
            ("пароль: hunter22", "hunter22"),
            ("Парола: hunter22", "hunter22"),
            ("Lozinka: hunter22", "hunter22"),
            ("Κωδικός: hunter22", "hunter22"),
            ("密码：hunter22", "hunter22"),
            (
                "docker run -e DB_PASSWORD=hunter2-prod -p 5432:5432",
                "hunter2-prod",
            ),
            ("login --password k2h8-Qx9 --verbose", "k2h8-Qx9"),
            ("login --password isotNs9_XQU", "isotNs9_XQU"),
            ("password is: isotNs9_XQU", "isotNs9_XQU"),
            ("password: m*FG$vy##rTd%sj", "m*FG$vy##rTd%sj"),
            ("dana@srv1:~$ login --password swordfish", "swordfish"),
            ("PIN and passcode: 482913", "482913"),
            ("2FA backup code: 8f3k-29dm", "8f3k-29dm"),
            ("Recovery code: 7KQ2M-XV9TD", "7KQ2M-XV9TD"),
            ("Verification code: 482913", "482913"),
            ("OTP: 4829", "4829"),
            ("Passcode: IshCPH", "IshCPH"),
            ("pw: Monkey12", "Monkey12"),
            ("pw: Mytoken4", "Mytoken4"),
            ("Passcode: mjvPIvtUcl", "mjvPIvtUcl"),
            ("AUTH_KEY=\"<I+YKY]rL_kE*q9?\"", "<I+YKY]rL_kE*q9?"),
            ("Meeting password: dvtnaiuW", "dvtnaiuW"),
            ("  password: eFpOWEpuWXFvJSpI", "eFpOWEpuWXFvJSpI"),
            ("Password GjSNjykCKCxEjyfGiTF", "GjSNjykCKCxEjyfGiTF"),
            ("Password -rEzgWQPMp-2TiVsFody", "-rEzgWQPMp-2TiVsFody"),
            ("    Key Content            : k2h8-Qx9", "k2h8-Qx9"),
            ("    Schlüsselinhalt        : k2h8-Qx9", "k2h8-Qx9"),
            ("    Contenu de la clé      : k2h8-Qx9", "k2h8-Qx9"),
            // Nothing else on the line
            ("Password marble36", "marble36"),
            ("  auth_pass marble36", "marble36"),
            ("temp pw willow.clover.40", "willow.clover.40"),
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
            (
                "<Password><Value>S3cureApp1</Value></Password>",
                "S3cureApp1",
            ),
            ("let env = [(\"DB_PASSWORD\", \"hunter2\")];", "hunter2"),
            ("Authorization: Basic YWRtaW46UzNjdXJl", "YWRtaW46UzNjdXJl"),
            ("the wifi password is hunter2", "hunter2"),
            ("my old password was hunter2 before that", "hunter2"),
            ("the password is now hunter2 for all of us", "hunter2"),
            ("wifi password is $cCn!b-ym*mi+SFpKY", "$cCn!b-ym*mi+SFpKY"),
            ("wifi password is +GbPtSJBUfUyiK$", "+GbPtSJBUfUyiK$"),
            ("the wifi password is LWLCDGTghSZHFD", "LWLCDGTghSZHFD"),
            (
                "password for guests: correct-horse-battery-9",
                "correct-horse-battery-9",
            ),
            (
                "password for guests is CrPdgNPn_JuyPhyKMZRL",
                "CrPdgNPn_JuyPhyKMZRL",
            ),
            (
                "token = environ.get(\"API_TOKEN\", \"letmein_2026\")",
                "letmein_2026",
            ),
            (
                "Authorization: Basic emFyYTpsZXRtZWluXzIwMjY=",
                "emFyYTpsZXRtZWluXzIwMjY=",
            ),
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
    fn finds_values_named_by_another_value() {
        for line in [
            "<add key=\"SmtpPassword\" value=\"hunter2-prod\" />",
            "<property name=\"db.password\">hunter2-prod</property>",
            "{\"name\": \"DB_PASSWORD\", \"value\": \"hunter2-prod\"},",
            "- { name: DB_PASSWORD, value: hunter2-prod }",
            "ParameterKey=DbPassword,ParameterValue=hunter2-prod",
        ] {
            assert_eq!(one(line).as_deref(), Some("hunter2-prod"), "{line}");
        }
        for rows in [
            ["- name: DB_PASSWORD", "value: hunter2-prod"],
            ["\"name\": \"DB_PASSWORD\",", "\"value\": \"hunter2-prod\""],
        ] {
            let [name, value] = rows;
            let found = apart(&[(name, 0.0, 0.0), (value, 0.0, 16.0)]);
            assert_eq!(found, vec!["hunter2-prod"], "{rows:?}");
        }
        for rows in [
            ["- name: DB_PASSWORD", "valueFrom: billing-2026"],
            ["\"type\": \"password\",", "\"id\": \"billing-2026\""],
            ["fields: [\"name\", \"password\",", "\"api-v2-2026\"]"],
            ["- `SMTP_PASSWORD`", "- `SMTP2_HOST` sets the server"],
        ] {
            let [name, value] = rows;
            let found = apart(&[(name, 0.0, 0.0), (value, 0.0, 16.0)]);
            assert_eq!(found, Vec::<String>::new(), "{rows:?}");
        }
    }

    #[test]
    fn finds_values_in_sentences() {
        for line in [
            "Password (temporary): hunter2-prod",
            "Temporary password → hunter2-prod",
            "root password -> hunter2-prod",
            "The new password for the staging server is hunter2-prod.",
            "Wifi password for guests: hunter2-prod",
            "SET PASSWORD FOR 'dana'@'%' = 'hunter2-prod';",
            "I set the password to hunter2-prod",
            "the password has been changed to hunter2-prod.",
            "use hunter2-prod as the password",
            "\"hunter2-prod\" is the new password for the router",
            "the network is office, password hunter2-prod",
            "das Passwort ist hunter2-prod",
            "la contraseña es hunter2-prod",
            "senha do wifi: hunter2-prod",
            "password = getenv('DB_PASS') or 'hunter2-prod'",
            "password: ENV.fetch('DB_PASS') { 'hunter2-prod' }",
            "#define WIFI_PASSWORD \"hunter2-prod\"",
            "$dbpass = 'hunter2-prod';",
        ] {
            assert_eq!(one(line).as_deref(), Some("hunter2-prod"), "{line}");
        }
        for (line, value) in [
            ("PIN: 4829", "4829"),
            ("Your PIN is 4829", "4829"),
            ("SIM PIN 4829", "4829"),
            ("Passcode is 482913", "482913"),
            ("Your verification code is 482913", "482913"),
            ("Your verification code IS 482913", "482913"),
            ("482913 is the verification code", "482913"),
            ("Shop:482913 is your verification code.", "482913"),
            ("your OTP is 482913, it works for ten minutes", "482913"),
            ("office door, passcode 482913", "482913"),
            ("the new pw should be hunter2-prod", "hunter2-prod"),
            ("Default password: swordfish", "swordfish"),
            ("zip password hunter2", "hunter2"),
            (
                "A temporary password is generated for root@localhost: k2h8-Qx9",
                "k2h8-Qx9",
            ),
            (
                "<wsse:Password Type=\"PasswordText\">hunter2</wsse:Password>",
                "hunter2",
            ),
            // `dana:hunter2-prod`, as Docker keeps it
            (
                "\"auth\": \"ZGFuYTpodW50ZXIyLXByb2Q=\"",
                "ZGFuYTpodW50ZXIyLXByb2Q=",
            ),
        ] {
            assert_eq!(one(line).as_deref(), Some(value), "{line}");
        }
        for line in [
            "Password for this account is managed by IT",
            "Enter the verification code we sent you",
            "Backup code is written in Rust",
            "WHERE password IS NOT NULL AND token IS NULL",
            "Security code review on 2026-01-04",
            "the server runs Erlang/OTP 27",
            "I forgot the password for the backup of 2019",
            "The token for the next page is empty",
            "password -> String",
            "password (string): The new one",
            "send the token to api-v2.example.com",
            "sha256 is the password hash",
            "auth: required",
            "pin 12 is the reset pin",
            "Pin: LED_BUILTIN",
            "$password = Read-Host 'Password' -AsSecureString",
            "PublicKey = PswYTafpvvHGX64K9B/DOZbKLgytkMj5MZIvK6CGo3A=",
            "UserName: super::super::Win32::UNICODE_STRING,",
            "$USER_AGENT = \"File::Fetch/$VERSION\";",
            "getpass(\"password for %s on %s: \" % (USER, host or \"localhost\"))",
            "a `BEARERTOKEN` or `XOAUTH2` in your config",
            "$ define VIM \"PLUTO\"\"ZAY mypass\"\"::RF10:[UTIL.VIM]\"",
            "see credential.username in linkgit:git-config[1].",
            "a passphrase for the key of user: \"lena (http://a.example)\"",
            "The password is stored for the next login",
            "please pass utf8mb4",
            "my $password = shift;",
            "const REJECT_USERPWD: CREATE_URL_FLAGS = 16384;",
        ] {
            assert_eq!(secrets(line), vec![], "{line}");
        }
    }

    #[test]
    fn finds_values_given_to_options_and_in_links() {
        for (line, value) in [
            ("tool --password hunter2 --verbose", "hunter2"),
            ("tool --password swordfish --verbose", "swordfish"),
            ("mysql --password=swordfish -u root", "swordfish"),
            ("tool --passphrase 'letmein_2026' a.txt", "letmein_2026"),
            ("tool --token abcdef123456 push", "abcdef123456"),
            ("New-LocalUser dana -Password hunter2", "hunter2"),
            (
                "mongorestore --password clover.pepper.29 dump/",
                "clover.pepper.29",
            ),
            (
                "[\"redis-server\", \"--requirepass\", \"swordfish\"]",
                "swordfish",
            ),
            (
                "mount -o username=dana,password=swordfish /mnt",
                "swordfish",
            ),
            ("tool --from-literal=password=swordfish a", "swordfish"),
            (
                "java -Dspring.datasource.password=swordfish -jar a",
                "swordfish",
            ),
            (
                "terraform plan -var db_password=swordfish -out a",
                "swordfish",
            ),
            (
                "tool -d \"user=dana&password=swordfish&x=1\" a",
                "swordfish",
            ),
            (
                "https://a.example/b?password=swordfish#top now",
                "swordfish",
            ),
            ("tool -d 'user=dana&password=ig5#w3x$aj' a", "ig5#w3x$aj"),
        ] {
            assert_eq!(one(line).as_deref(), Some(value), "{line}");
        }
        for line in [
            "  --password string   Password for the registry",
            "  --token TOKEN   Token to use",
            "--password PASSWORD, -p PASSWORD",
            "the --password option is needed",
            "use --password to set it",
            "tool --password-file /run/secrets/db2 a",
            "docker service create --secret db_pass2 a",
            "tool --password $DB_PASSWORD --verbose",
            "connect(password=password, user=user)",
            "New-LocalUser dana -Password (Read-Host -AsSecureString)",
            "the password is a GtkEntryBuffer or an XMLHttpRequest",
            "password is newPassword",
            "the password is an Http_Ctx_Mgr",
        ] {
            assert_eq!(secrets(line), vec![], "{line}");
        }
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
            (
                "DB_PASSWORD=Z6 SfoFF2i+53w7CGd -p 5432:5432",
                "Z6 SfoFF2i+53w7CGd",
            ),
            ("wifi password for guests: letmein 2026", "letmein 2026"),
            // Misread colons, one of them in a login in base64
            ("Passcode.865432", "865432"),
            ("Passcode. 865432", "865432"),
            ("pw•. hunter2-prod", "hunter2-prod"),
            (
                "//registry.example.org/:_auth=bWFyY3VzojgzSm9BRHM4Qy11RGg=",
                "bWFyY3VzojgzSm9BRHM4Qy11RGg=",
            ),
            (
                "\"auth\".• \"ZGFuYTpXaW50ZXIyMDI2IQ==\",",
                "ZGFuYTpXaW50ZXIyMDI2IQ==",
            ),
            (
                "\"auth\": '\"ZGFuYTpXaW50ZXIyMDI2IQ==\",",
                "ZGFuYTpXaW50ZXIyMDI2IQ==",
            ),
            ("define( 'SECURE AUTH-KEY', 'k2h8 Qx9,Tt');", "k2h8 Qx9,Tt"),
            ("user root pass ! 9+BLCPENPCS", "! 9+BLCPENPCS"),
        ] {
            assert_eq!(one(line).as_deref(), Some(value), "{line}");
        }
        // Split at narrow letters, but not into the next word.
        let line = glued(&["DB_PASSWORD=Rapi", "dTiger5676*", "please"]);
        assert_eq!(
            secrets_in(&line),
            vec![(PASSWORD, "RapidTiger5676*".to_string())]
        );
        let line = layout(&["user", "root", "pass", "LuckyTi"], 8.0, 0.0);
        let end = shifted(layout(&["ger6837!"], 8.0, 0.0), 22.0 * CHAR + 3.0);
        let text = Text::new(&[&line, &end]);
        let found = find(&text).into_iter().map(|m| text.string(m.chars));
        assert_eq!(found.collect::<Vec<_>>(), vec!["LuckyTiger6837!"]);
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
        assert_eq!(
            apart(&[
                ("define( 'NONCE_KEY'", 0.0, 0.0),
                ("'k2(h8;Qx9TtLw0cZr'", 230.0, 0.0),
            ]),
            vec!["k2(h8;Qx9TtLw0cZr"]
        );
        // The first quote wasn't read.
        assert_eq!(
            apart(&[
                ("define( 'AUTH_KEY',", 0.0, 0.0),
                ("k2;h8</Qx9' );", 230.0, 0.0),
            ]),
            vec!["k2;h8</Qx9"]
        );
        // The `=` read as a dash.
        assert_eq!(
            apart(&[
                ("db_password", 0.0, 0.0),
                ("- \"Summer-Breeze-41\"", 130.0, 0.0),
            ]),
            vec!["Summer-Breeze-41"]
        );
        assert_eq!(
            apart(&[
                ("Network security key", 0.0, 0.0),
                ("letmein_2026", 200.0, 0.0),
            ]),
            vec!["letmein_2026"]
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
        // With who or what it's for.
        for label in ["password for Grace:", "wifi password (guests)"] {
            assert_eq!(
                apart(&[(label, 0.0, 0.0), ("hunter2-prod", 0.0, 15.0)]),
                vec!["hunter2-prod"]
            );
        }
        // `- name: API_TOKEN`, its row read in pieces
        assert_eq!(
            apart(&[
                ("- name:", 0.0, 0.0),
                ("API TOKEN", 70.0, 0.0),
                ("value: \"k2h8Qx9Tt\"", 12.0, 15.0),
            ]),
            vec!["k2h8Qx9Tt"]
        );
        // Not the next label, name or prompt.
        for (name, next) in [
            ("Password", "API key"),
            ("'SECURE_AUTH_KEY',", "'NONCE_KEY',"),
            ("Retype new password:", "dana@srv1:N/web2$ ls"),
        ] {
            let found = apart(&[(name, 0.0, 0.0), (next, 0.0, 15.0)]);
            assert_eq!(found, Vec::<String>::new(), "{next}");
        }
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
            // The prompt of a terminal
            &[
                ("dana@DESKTOP-9W9KF72:~/web$ sudo passwd", 0.0, 0.0),
                ("dana@DESKTOP-9W9KF72:~/web$ ls", 0.0, 15.0),
            ],
            &[
                ("dana@Danas-MacBook-Pro ~ % cat .password", 0.0, 0.0),
                ("dana@Danas-MacBook-Pro ~ % ls", 0.0, 15.0),
            ],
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
    fn finds_a_value_with_spaces_in_it_under_its_label() {
        let under = |label: &[&str], words: &[&str]| -> Vec<String> {
            let lines = [spaced(label), layout(words, 3.0, 15.0)];
            let reading = Reading {
                lines: lines.to_vec(),
                ..Reading::default()
            };
            let found = detect(&reading, &WordList::default()).into_iter();
            found.map(|found| found.text).collect()
        };
        let key = ["1144", "Egnt+NovW3g", "IXI", "PvkzBD9Z", "6nIs"];
        assert_eq!(under(&["Secret", "key"], &key), vec![key.concat()]);
        for password in [
            &["Rapi", "dFa1", "con5834*"][..],
            &["#dQL7hbj", "i", "$ws", "PYQ"],
            &["1", "etmein_2026"],
        ] {
            assert_eq!(under(&["Password"], password), vec![password.concat()]);
        }
        let text = ["Shown", "once,", "on", "7", "April", "2026"];
        assert_eq!(under(&["Secret", "key"], &text), Vec::<String>::new());
        let text = ["At", "least", "8", "letters"];
        assert_eq!(under(&["Password"], &text), Vec::<String>::new());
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
            "[\"password\", \"password2\"]",
            "('http', 'dana', 'password', 'proxy.example.com:3128')",
            "Err(Error::Token), \"failed for utf8 char i: {}\");",
            "Pass: \"If the top is another 'when', then one is enough\"",
            "P5K Aa23A",
            "define('AUTH_KEY', 'your-unique-phrase');",
            "the password is *Required*",
            "Security key : present",
            "WPA2-PSK AES",
            "PWD=/home/dana/api-v2",
            // Code
            "hashed_password VARCHAR(255) NOT NULL,",
            "usage: login <user> <password>",
            "password: string;",
            "password: userPassword",
            "password: UserID",
            "pass backup_2026 to restore it",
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
            "The password should be Base64-encoded",
            "The password will be hashed with Argon2id",
            "the token is RS256-signed",
            "The password is a 12-digit number",
            "Connect the LED to pin 1013",
            "The password was last changed on 2026-12-31",
            "the password is now required for user_id2",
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
            "Password strength: 80%",
            "token: Token2",
            "security key YubiKey5",
            // Results of tests
            "PASS: test_login2",
            "PASS src/login2.test.ts",
            "--- PASS: TestLogin2 (0.03s)",
            "Copy your secret key. Copy it now: you won't see it again",
            "fix secret validation results #434",
            "AWS_ACCESS_KEY ID=AKIAJF374B",
            // Commands
            "Pass `--target aarch64-apple-darwin` or similar",
        ] {
            assert_eq!(secrets(line), vec![], "{line}");
        }
    }
}

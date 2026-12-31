//! A password after a user's name, as people note the two down: `admin /
//! hunter2-prod`, `creds: dana:hunter2-prod`, `dana@example.com / hunter2`.
//! Paths and menus look the same (`10.0.0.1/api-v2`, `Settings /
//! Accounts-2`), so the words before them or the password's looks have to
//! say that it's a login (docs/decisions/0013, 0020).

use std::ops::Range;

use super::between::{QUOTES, Sign, value};
use super::looks::{in_name, is_odd, is_password, of_words, phrase};
use super::named::{PASSWORD, likely, starts_with, string};
use super::number::{space, words_before};
use super::{Match, SOFT, Text};

/// Words that make `... / value` a user and a password.
pub(super) const LOGIN_WORDS: &[&str] = &[
    "admin",
    "root",
    "user",
    "username",
    "login",
    "account",
    "router",
    "wifi",
    "creds",
    "credentials",
];
/// What a line starts with that has a user and a password: `Wi-Fi: ... / ...`.
const LABELS: &[&str] = &[
    "account",
    "credentials",
    "creds",
    "login",
    "wi-fi",
    "wifi",
    "wlan",
    "zugang",
    "zugangsdaten",
];
/// Users whose name is enough on a line with nothing else: `root:...`.
const USERS: &[&str] = &["admin", "root"];
/// Commands where a `:` after a host starts a path: `scp a.txt dana@srv:b2`.
const COPY: &[&str] = &["clone", "git", "push", "rsync", "scp", "sftp"];

pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let mut found: Vec<Match> = Vec::new();
    for k in 1..c.len() {
        let known = found.last().is_some_and(|last| k < last.chars.end);
        found.extend(password_after(c, k).filter(|_| !known).map(|chars| Match {
            rule: PASSWORD,
            chars,
        }));
    }
    found
}

/// The password after a user's name, if the sign between the two is at `k`.
/// The OCR may lose the spaces around a `/`.
fn password_after(c: &[char], k: usize) -> Option<Range<usize>> {
    if !matches!(c[k], '/' | ':') {
        return None;
    }
    let slash = c[k] == '/';
    let spaced = space(c, k - 1) && space(c, k + 1);
    let glued = if slash {
        c[k - 1].is_ascii_digit() && !in_link(&c[..k])
    } else {
        !matches!(c.get(k + 1), Some(':' | '/')) && ends_in_user(&c[..k]) && !is_port(&c[k + 1..])
    };
    if !(slash && spaced || glued && !space(c, k + 1)) {
        return None;
    }
    let value = value(c, k + 1 + usize::from(spaced), false, Sign::Space);
    let text = string(c, &value);
    let last = value.end + 2 >= c.len();
    let long = text.len() >= 6;
    let letter = text.starts_with(|c: char| c.is_ascii_alphabetic());
    let number = text.ends_with(|c: char| c.is_ascii_digit());

    // `dana@example.com / hunter2`, `dana@example.com / willow-canyon-6`
    let account = last && long && ends_in_mail(&c[..k - usize::from(spaced)]);
    let words = spaced && letter && number && (phrase(&text) || of_words(&text));
    if account && (words || is_password(&text)) && !text.contains(['/', '~']) {
        return Some(value);
    }

    // `Wi-Fi: guest / willow-canyon-63`, `Login: dana / hunter2026`
    let label = |word: &&str| starts_with(c, word) && c.get(word.len()) == Some(&':');
    if spaced && number && LABELS.iter().any(label) {
        let word = letter && text.len() >= 8 && !text.contains(['/', '.']);
        if word || of_words(&text) {
            return Some(value);
        }
    }

    let words = words_before(c, k, if slash { 8 } else { 3 });
    let is_login = |word: &String| LOGIN_WORDS.contains(&word.as_str());
    let mut before = words.iter().skip(1);
    let login = if slash {
        let first = words.first().is_some_and(is_login);
        before.any(is_login) || first && (text.contains(is_odd) || phrase(&text))
    } else {
        // `root:hunter2-prod` alone on a line, or `login is dana:hunter2`
        let user = |user: &&str| k == user.len() && starts_with(c, user);
        let alone = last && long && !text.contains(':') && USERS.iter().any(user);
        let word = before.find(|word| !matches!(word.as_str(), "is" | "are"));
        alone || word.is_some_and(is_login)
    };
    if slash && login && phrase(&text) {
        return Some(value);
    }

    // `10.0.0.1/api-v2` is a path, and `user / Projects-2` a place in a
    // menu, unless the value has signs that names don't. `root / 'notes.txt'`
    // is a path too, in Python.
    let mixed = text.contains(char::is_lowercase) && text.contains(char::is_uppercase);
    let digit = text.contains(|c: char| c.is_ascii_digit());
    let sure = spaced || mixed || !slash && (digit || is_password(&text));
    let quoted = text.contains(|c| QUOTES.contains(c));
    let sign = if slash { Sign::Space } else { Sign::Is };
    (login && sure && !quoted && likely(PASSWORD, &text, sign, false, last)).then_some(value)
}

/// Whether `c` ends in a user's name by itself, and not in part of a link or
/// of code.
fn ends_in_user(c: &[char]) -> bool {
    let of_user = |c: &&char| in_name(**c) || matches!(**c, '.' | '-' | '@' | '\\');
    let user = c.iter().rev().take_while(of_user).count();
    let before = &c[..c.len() - user];
    let open = |c: &char| matches!(*c, ' ' | SOFT | '(') || QUOTES.contains(*c);
    user > 0 && before.last().is_none_or(open)
}

/// Whether `c` ends in part of a link, which a `/` goes on with:
/// `example.com:8443/`, `mail.example.com/u/0/`.
fn in_link(c: &[char]) -> bool {
    let word = c.rsplit(|c| matches!(*c, ' ' | SOFT)).next();
    let word = word.unwrap_or_default();
    let port = word.rsplit(|c| *c == ':').next().unwrap_or_default();
    let port = port.len() < word.len() && port.iter().all(char::is_ascii_digit);
    port || word.contains(&'/')
}

/// Whether `c` starts with a port and a path: `3000/login`.
fn is_port(c: &[char]) -> bool {
    let digits = c.iter().take_while(|c| c.is_ascii_digit()).count();
    (2..=5).contains(&digits) && c.get(digits) == Some(&'/')
}

/// Whether `c` ends in a mail address, and nothing is copied there.
fn ends_in_mail(c: &[char]) -> bool {
    let of_word = |c: &&char| !matches!(**c, ' ' | SOFT);
    let word = &c[c.len() - c.iter().rev().take_while(of_word).count()..];
    let of_mail = |c: &char| in_name(*c) || matches!(c, '.' | '-' | '+' | '@');
    let at = word.iter().rposition(|c| *c == '@');
    let mail = at.is_some_and(|at| at > 0 && word[at..].contains(&'.'));
    let mail = mail && word.iter().all(of_mail);
    let before = words_before(c, c.len(), 8);
    mail && !before.iter().any(|word| COPY.contains(&word.as_str()))
}

#[cfg(test)]
mod tests {
    use super::super::testing::spaced;
    use super::*;

    fn passwords(line: &str) -> Vec<String> {
        let words: Vec<&str> = line.split(' ').collect();
        let line = spaced(&words);
        let text = Text::new(&[&line]);
        let found = find(&text).into_iter();
        found.map(|found| text.string(found.chars)).collect()
    }

    #[test]
    fn finds_passwords_after_a_user() {
        for (line, password) in [
            ("login: mei / !cNsHcdxMZ-AgQ-k", "!cNsHcdxMZ-AgQ-k"),
            ("router admin 10.0.0.1 / T2nf$JtNsc6zaf", "T2nf$JtNsc6zaf"),
            ("router admin 10.0.0.1/oPjSR$zHnFAjfQ", "oPjSR$zHnFAjfQ"),
            ("admin / S3cure#App", "S3cure#App"),
            ("creds: dana:hunter2-prod", "hunter2-prod"),
            ("creds: dana:LWLCDGTghSZHFD", "LWLCDGTghSZHFD"),
            (
                "login is dana / correct-horse-battery-9",
                "correct-horse-battery-9",
            ),
            ("Zugangsdaten: dana / hunter2026", "hunter2026"),
            ("root / walnut.hazel.32", "walnut.hazel.32"),
            ("root:hunter2-prod", "hunter2-prod"),
            ("dana@example.com / hunter2", "hunter2"),
            (
                "Shop: dana@example.com / willow-canyon-6",
                "willow-canyon-6",
            ),
            ("[smtp.example.com]:587 dana@example.com:hunter2", "hunter2"),
        ] {
            assert_eq!(passwords(line), vec![password], "{line}");
        }
    }

    #[test]
    fn leaves_paths_menus_and_code() {
        for line in [
            "admin at 10.0.0.1/api-v2",
            "user / Projects-2 / README.md",
            "Settings / Accounts-2 / Users",
            "Account settings / security / 2-step",
            "WiFi: 802.11n / 802.11ac",
            "root / 'foo.txt').read_text(",
            "root: Item::Table(Table::with_pos(Some(0))),",
            "root:x:0:0:root:/root:/bin/bash",
            "[[User:Lena]] [[User:Dana87]], et al.",
            "ssh://user@[2001:db8::1]:22/repo.git",
            "postgres://app@10.0.0.5:5432/bi11ing",
            "Login: https://example.com:443/b2",
            "login: localhost:3000/login?next=%2Fbilling",
            "user guide: intranet.example.com:8443/b2?page=10482",
            "user guide: mail.example.com/u/0/#inbox/FMfcgzGtwKQfZxYw",
            "git clone git@example.com:billing2",
            "scp a.txt dana@example.com:backup2",
            "dana@example.com / sales-team-berlin",
            "dana@example.com / 2026-12-31",
        ] {
            assert_eq!(passwords(line), Vec::<String>::new(), "{line}");
        }
    }
}

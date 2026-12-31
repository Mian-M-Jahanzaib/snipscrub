//! What stands between a name and its value, as in `password: "..."` and
//! `the password is ...`, and where the value ends.

use std::ops::Range;

use super::keys::word_at;
use super::looks::{in_name, is_odd, is_password, of_words};
use super::number::{self, space, words_before};
use super::{SOFT, THIN};

pub(super) const QUOTES: &str = "\"'`";
/// The longest note in brackets after a name: `Password (temporary):`.
const NOTE: usize = 24;
/// The most words between a name and its value in a sentence, what the first
/// of them can be, and those that say a value was changed `to` another.
const SENTENCE: usize = 8;
#[rustfmt::skip]
const LEADS: &[&str] = &[
    "at", "for", "from", "has", "in", "now", "of", "on", "to", "was",
    // The same in other languages
    "da", "de", "del", "di", "do", "du", "för", "für", "na", "para", "per", "pour", "van", "voor",
];
/// The word `is` in several languages.
const IS: &[&str] = &[
    "is", "ist", "lautet", "est", "es", "é", "è", "je", "är", "er",
];
const CHANGES: &[&str] = &[
    "change", "changed", "changing", "reset", "set", "setting", "update", "updated",
];
/// What the names of functions end in that set the value of a name, or get it.
#[rustfmt::skip]
const CALLS: &[&str] = &[
    "append", "config", "define", "env", "fetch", "get", "getordefault", "getproperty", "put",
    "set", "setenvironmentvariable", "setitem",
];
/// What's between a value in code and the one used if it isn't there.
const ELSE: &[&str] = &["or ", "|| ", "?? ", "?: ", "{ "];

/// What stands between a name and its value.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Sign {
    /// `=` with nothing around it, after a name in capitals: a `.env` line.
    Env,
    /// `=` or `:`, with or without spaces.
    Set,
    /// The word `is`, or `==` in code, where a value is only looked at.
    Is,
    /// Only a space, or the `/` in `admin / ...`.
    Space,
}

/// Where the value of the name in `name..end` starts, what's between them,
/// and whether the value is in quotes.
pub(super) fn value_start(c: &[char], name: usize, end: usize) -> Option<(usize, Sign, bool)> {
    let at = |k: usize| c.get(k).copied();
    // `config["password"] = `, `**Password:** `
    let mut k = end;
    while at(k).is_some_and(|c| QUOTES.contains(c) || matches!(c, ']' | ')' | '*')) {
        k += 1;
    }
    // `char password[] = "..."`, `char password[32] = "..."`
    if at(k) == Some('[') {
        let len = c[k + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        let (start, sign, quoted) = after_signs(c, k + len + 2);
        let array = at(k + len + 1) == Some(']') && sign == Sign::Set && quoted;
        return array.then_some((start, sign, quoted));
    }
    // `token::Paren` is a name in code.
    let path = at(k) == Some(':') && at(k + 1) == Some(':');
    if path && at(k + 2).is_some_and(|c| in_name(c) || matches!(c, '{' | '$')) {
        return None;
    }
    // `<password>...</password>`, `<string name="api_key">...</string>`
    if at(k) == Some('>') && c[k..].windows(2).any(|pair| pair == ['<', '/']) {
        // `<Password><Value>...</Value>`
        let inner = "<Value>";
        let first = c[k + 1..].iter().take(inner.len());
        let nested = first.copied().eq(inner.chars());
        let start = k + 1 + if nested { inner.len() } else { 0 };
        return Some((start, Sign::Set, false));
    }
    // `<wsse:Password Type="PasswordText">...</wsse:Password>`
    let tag = c[..name].iter().rev().find(|c| !in_name(**c) && **c != ':');
    if tag == Some(&'<')
        && at(k).is_some_and(|c| matches!(c, ' ' | SOFT))
        && let Some(end) = c[k..].iter().position(|c| *c == '>')
        && c[k + end..].windows(2).any(|pair| pair == ['<', '/'])
        && at(k + end + 1) != Some('<')
    {
        return Some((k + end + 1, Sign::Set, false));
    }
    let further = paired(c, k)
        .or_else(|| otherwise(c, k))
        .or_else(|| after_note(c, k))
        .or_else(|| after_arrow(c, k));
    if further.is_some() {
        return further;
    }
    // `define('DB_PASSWORD', '...')`, but not a list of names
    if k > end && at(k) == Some(',') {
        let (start, _, quoted) = after_signs(c, k + 1);
        let sign = if sets(c, name) {
            Sign::Set
        } else if is_pair(c, name, start) {
            Sign::Is
        } else {
            Sign::Space
        };
        return quoted.then_some((start, sign, quoted));
    }
    // `"password"- "..."`: a `:` read as a dash
    if k > end && at(k) == Some('-') && space(c, k + 1) {
        let (start, _, quoted) = after_signs(c, k + 1);
        return quoted.then_some((start, Sign::Set, quoted));
    }
    let (start, sign, quoted) = after_signs(c, k);
    let from = name - c[..name].iter().rev().take_while(|&&c| in_name(c)).count();
    let capitals = !c[from..end].iter().any(|c| c.is_ascii_lowercase());
    if sign == Sign::Set {
        let glued = k == end && start == end + 1 + usize::from(quoted) && at(end) == Some('=');
        if glued && capitals {
            return Some((start, Sign::Env, quoted));
        }
        let typed = after_type(c, start);
        // A number is no password there: `PASSWORD: u32 = 1024`.
        let digit = |k: usize| at(k).is_some_and(|c| c.is_ascii_digit() || c == '-');
        if typed.is_some_and(|(start, _, quoted)| !quoted && digit(start)) {
            return None;
        }
        return Some(typed.unwrap_or((start, sign, quoted)));
    }
    if start == k {
        return None;
    }
    let word = c[start..].iter().take_while(|c| c.is_alphanumeric());
    let word: String = word.collect();
    if IS.contains(&word.as_str()) && !quoted {
        let (start, _, quoted) = after_signs(c, start + word.chars().count());
        // `password is generated for root@localhost: ...`
        let text: String = c[value(c, start, quoted, Sign::Is)].iter().collect();
        let further = in_sentence(c, name, k).filter(|_| !quoted && !is_password(&text));
        return Some(further.unwrap_or((start, Sign::Is, quoted)));
    }
    // `#define WIFI_PASSWORD "..."`, `WITH PASSWORD '...'`
    if quoted && capitals {
        return Some((start, Sign::Set, quoted));
    }
    Some(in_sentence(c, name, k).unwrap_or((start, sign, quoted)))
}

/// Whether the name at `name` and the value at `start`, both in quotes, are
/// all there is in their brackets: `("DB_PASSWORD", "...")`.
fn is_pair(c: &[char], name: usize, start: usize) -> bool {
    let of_name = c[..name].iter().rev().take_while(|c| in_name(**c)).count();
    let other = |c: &&char| !matches!(**c, ' ' | SOFT);
    let mut before = c[..name - of_name].iter().rev().filter(other);
    let quoted = before.next().is_some_and(|c| QUOTES.contains(*c));
    let opens = before.next().is_some_and(|c| matches!(c, '(' | '{'));
    let end = value(c, start, true, Sign::Set).end + 1;
    let after = c.get(end..).unwrap_or_default().iter().find(other);
    quoted && opens && matches!(after, Some(')' | '}'))
}

/// Where the value is if a name is one itself, as in `name="password"
/// value="..."` and `"name": "DB_PASSWORD", "value": "..."`. `k` is where the
/// name and its quotes end.
fn paired(c: &[char], k: usize) -> Option<(usize, Sign, bool)> {
    let gap = |c: &&char| QUOTES.contains(**c) || matches!(**c, ',' | ' ' | SOFT);
    let start = k + c[k..].iter().take_while(gap).count();
    let found = after_value_word(c, start).filter(|_| start > k)?;
    Some((found.0, Sign::Set, found.1))
}

/// Where the value starts after a name for it at `start`, such as `value:` or
/// `ParameterValue=`, and whether it's in quotes.
pub(super) fn after_value_word(c: &[char], start: usize) -> Option<(usize, bool)> {
    let end = start + c[start..].iter().take_while(|c| in_name(**c)).count();
    let word: String = c[start..end].iter().collect();
    let (from, sign, quoted) = after_signs(c, end);
    let named = word.to_ascii_lowercase().ends_with("value") && sign == Sign::Set;
    named.then_some((from, quoted))
}

/// Where the value is that code falls back to: `getenv("DB_PASS") or "..."`,
/// but not one of two names in a text: `"token" or "..."`.
fn otherwise(c: &[char], k: usize) -> Option<(usize, Sign, bool)> {
    if k > 0 && QUOTES.contains(c[k - 1]) {
        return None;
    }
    let from = k + usize::from(space(c, k));
    let sign = ELSE
        .iter()
        .find(|sign| sign.chars().eq(c[from..].iter().copied().take(sign.len())))?;
    let (start, _, quoted) = after_signs(c, from + sign.len());
    quoted.then_some((start, Sign::Set, quoted))
}

/// Where the value is after a note in brackets: `Password (temporary): ...`.
fn after_note(c: &[char], k: usize) -> Option<(usize, Sign, bool)> {
    let open = k + usize::from(space(c, k));
    if c.get(open) != Some(&'(') {
        return None;
    }
    let close = open + c[open..].iter().take(NOTE).position(|&c| c == ')')?;
    let (start, sign, quoted) = after_signs(c, close + 1);
    (sign == Sign::Set).then_some((start, Sign::Is, quoted))
}

/// Where the value is after an arrow: `Temporary password -> ...`.
fn after_arrow(c: &[char], k: usize) -> Option<(usize, Sign, bool)> {
    let from = k + usize::from(space(c, k));
    let arrow = match c.get(from)? {
        '→' | '»' => 1,
        '-' if from > k && c.get(from + 1) == Some(&'>') && space(c, from + 2) => 2,
        _ => return None,
    };
    let (start, _, quoted) = after_signs(c, from + arrow);
    Some((start, Sign::Is, quoted))
}

/// Where the value is in a sentence about the name that starts at `name`:
/// `for the staging server is ...`, `was changed to ...`. `k` is where the
/// name ends. Only what looks made up counts, as most words here are words.
fn in_sentence(c: &[char], name: usize, k: usize) -> Option<(usize, Sign, bool)> {
    let is_change = |word: &str| CHANGES.contains(&word);
    let before = words_before(c, name, 4);
    let mut changed = before.iter().any(|word| is_change(word));
    let mut end = k;
    for n in 0..SENTENCE {
        let start = end
            + c[end..]
                .iter()
                .take_while(|c| matches!(**c, ' ' | SOFT))
                .count();
        let len = c[start..].iter().take_while(|c| !matches!(**c, ' ' | SOFT));
        end = start + len.count();
        let word: String = c[start..end].iter().collect::<String>().to_lowercase();
        let bare = word.trim_end_matches([':', '=']);
        let is = IS.contains(&bare);
        let leads = is || LEADS.contains(&bare) || is_change(bare);
        if word.is_empty() || n == 0 && !leads {
            return None;
        }
        changed |= is_change(bare);
        let signs = bare.len() < word.len();
        if signs || is || bare == "to" && changed {
            let (start, _, quoted) = after_signs(c, end);
            let text: String = c[value(c, start, quoted, Sign::Is)].iter().collect();
            // A quote with a space after it ends a text.
            let opens = !quoted || QUOTES.contains(c[start - 1]);
            // `SET PASSWORD FOR 'dana'@'%' = '...'`
            let set = word == "=" && quoted;
            // `the password for staging is meadow-cobalt-17`
            let digit = (is || signs) && text.ends_with(|c: char| c.is_ascii_digit());
            let words = digit && of_words(&text);
            if opens && !text.contains(' ') && (set || words || is_password(&text)) {
                let sign = if quoted { Sign::Set } else { Sign::Is };
                return Some((start, sign, quoted));
            }
        }
        if word.ends_with(['.', ',', ';', '?', '!', ')']) {
            return None;
        }
    }
    None
}

/// Skips the signs and spaces at `k`, before a value. The OCR may return
/// some of them twice where two pieces of a row meet (`": ": "`), or read
/// `=` as a dash and `:` as a dot. Returns where they end, `Set` if there
/// was a `:` or `=` (`Is` for `==`) and `Space` if not, and whether they end
/// in a quote.
pub(super) fn after_signs(c: &[char], k: usize) -> (usize, Sign, bool) {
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
            ':' | '=' | '：' => (set, quoted) = (true, false),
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

/// Whether the name that ends in the one at `name` is what a call sets, or
/// gets with something to fall back to, as in `define('DB_PASSWORD', ...)` and
/// `getenv('DB_PASSWORD', ...)`.
pub(super) fn sets(c: &[char], name: usize) -> bool {
    let before = c[..name].iter().rev().skip_while(|c| in_name(**c));
    let call: String = before
        .skip_while(|c| QUOTES.contains(**c) || matches!(**c, ' ' | SOFT))
        .skip_while(|c| **c == '(')
        .take_while(|c| in_name(**c) || **c == SOFT)
        .filter(|c| **c != SOFT)
        .map(char::to_ascii_lowercase)
        .collect();
    let call: String = call.chars().rev().collect();
    CALLS.iter().any(|name| call.ends_with(name))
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
pub(super) fn value(c: &[char], from: usize, quoted: bool, sign: Sign) -> Range<usize> {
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

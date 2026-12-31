//! What stands between a name and its value, as in `password: "..."` and
//! `the password is ...`, and where the value ends.

use std::ops::Range;

use super::keys::word_at;
use super::looks::{in_name, is_odd};
use super::number::{self, space};
use super::{SOFT, THIN};

pub(super) const QUOTES: &str = "\"'`";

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
    let calls = ["define", "setenv", "putenv", "setenvironmentvariable"];
    calls.iter().any(|name| call.ends_with(name))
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

//! Lines the read step reads again: those that say something private is on
//! them, while no rule finds it (docs/decisions/0031). The OCR may have
//! misread it, or its name.

use super::keys::look_alike;
use super::named::name_before;
use super::{SOFT, Text, card, iban, in_run, ip, phone};
use crate::Line;

/// Names of secrets long enough that a word much like one is most likely that
/// name misread: `Passinrd`, `roken`.
const LONG_NAMES: &[&str] = &[
    "password",
    "passwort",
    "passcode",
    "passphrase",
    "secret",
    "token",
];
/// What stands between a name and its value, and what the OCR makes of it.
const SIGNS: &str = ":=.-•";
/// How many of the 16 digits of a card number are read as digits, at least.
const CARD_DIGITS: usize = 10;

/// Whether `line` says something private is on it, but no rule finds it.
pub(crate) fn lacks_value(line: &Line) -> bool {
    let text = Text::new(&[line]);
    let c = &text.chars;
    (names_value(c) || like_a_card(c) || iban::looks_like_one(c)) && in_run(&text).is_empty()
}

/// Whether `again` is a better reading of a `line` that lacks its value: a
/// rule finds it, or the name is right now and the value may be elsewhere.
pub(crate) fn has_value(line: &Line, again: &Line) -> bool {
    let (old, new) = (Text::new(&[line]), Text::new(&[again]));
    let named = |c: &[char]| (1..=c.len()).any(|end| name_before(c, end).is_some());
    !in_run(&new).is_empty() || !named(&old.chars) && named(&new.chars)
}

/// Whether something private is named in `c`, with something after it, or a
/// word there is most likely the name of a secret misread:
/// `Passinrd: Kettle-4711`.
fn names_value(c: &[char]) -> bool {
    let mut start = 0;
    (1..=c.len()).any(|end| {
        if !c[end - 1].is_alphanumeric() {
            start = end;
            return false;
        }
        if c.get(end).is_some_and(|c| c.is_alphanumeric()) {
            return false;
        }
        let rest = &c[end..];
        if name_before(c, end).is_some() {
            return is_signed(rest);
        }
        let digits = rest.iter().any(char::is_ascii_digit);
        let label = &c[..end];
        if card::is_name(label) || phone::is_name(label) || ip::is_name(label) {
            return digits && is_signed(rest);
        }
        // The value may be on another line.
        let last = !rest.iter().any(|c| c.is_alphanumeric());
        (last || digits || is_signed(rest)) && {
            let word = &c[start..end];
            LONG_NAMES.iter().any(|name| much_like(word, name))
        }
    })
}

/// Whether `rest`, what comes after a name, is a sign and then more.
fn is_signed(rest: &[char]) -> bool {
    let mut rest = rest.iter().filter(|c| !matches!(**c, ' ' | SOFT));
    rest.next().is_some_and(|c| SIGNS.contains(*c)) && rest.any(|c| c.is_alphanumeric())
}

/// Whether `word` becomes `name` with no more than two in five of its letters
/// changed, left out or put in.
fn much_like(word: &[char], name: &str) -> bool {
    let name: Vec<char> = name.chars().collect();
    let most = name.len() * 2 / 5;
    if word.len().abs_diff(name.len()) > most {
        return false;
    }
    // How many changes it takes to get from the letters of `word` so far to
    // each start of `name`.
    let mut changes: Vec<usize> = (0..=name.len()).collect();
    for (i, &letter) in word.iter().enumerate() {
        let mut before = i;
        changes[0] = i + 1;
        for (k, &want) in name.iter().enumerate() {
            let other = usize::from(look_alike(letter) != look_alike(want));
            let changed = before + other;
            before = changes[k + 1];
            changes[k + 1] = changed.min(before + 1).min(changes[k] + 1);
        }
    }
    changes[name.len()] <= most
}

/// Whether four words in a row have four characters each, and most of those
/// are digits: `u2U2 4202 0202 0242`.
fn like_a_card(c: &[char]) -> bool {
    let words: Vec<&[char]> = c.split(|c| matches!(*c, ' ' | SOFT | '-')).collect();
    words.windows(4).any(|four| {
        let digits = four
            .iter()
            .copied()
            .flatten()
            .filter(|c| c.is_ascii_digit());
        four.iter().all(|word| word.len() == 4) && digits.count() >= CARD_DIGITS
    })
}

#[cfg(test)]
mod tests {
    use super::super::testing::spaced;
    use super::*;

    fn read(line: &str) -> Line {
        spaced(&line.split(' ').collect::<Vec<_>>())
    }

    #[test]
    fn a_line_that_says_more_than_the_rules_find_may_be_misread() {
        for line in [
            "Passinrd: Kettle-4711",
            "Wifi passnord: Teapot+88",
            "roken: k3JmQ7vTz9",
            "Toon: k3JmQ7vTz9",
            // The value is on another line.
            "Passvwrd",
            // The value or the sign is misread.
            "Passwort: Dolphin\"",
            "API key. Zp4Lw8RtNc2",
            "PASSWORD-Harbor ! 529",
            "Card: 424Z 4202",
            "Last IP: 2030.113.77",
            "u2U2 4202 0202 0242",
        ] {
            assert!(lacks_value(&read(line)), "{line}");
        }
    }

    #[test]
    fn other_lines_are_not_read_again() {
        for line in [
            "Password: Kettle-4711",
            "Forgot your password?",
            "Password manager for teams",
            "The photos were taken in Rome",
            "Card: gift",
            "Invoice: 2026-118",
            "Version 2.10.4 of 3 July 2026",
        ] {
            assert!(!lacks_value(&read(line)), "{line}");
        }
    }

    #[test]
    fn another_reading_counts_if_it_has_the_value() {
        let better = |line: &str, again: &str| has_value(&read(line), &read(again));
        assert!(better("Passinrd: Kettle-4711", "Password: Kettle-4711"));
        assert!(better("Passwort: Dolphin\"", "Passwort: Dolphin77"));
        assert!(better("Card: u2U2 4202", "Card: 4242 4242 4242 4242"));
        assert!(better("Passvwrd", "Password"));
        assert!(!better("Password: required", "Password: Required"));
        assert!(!better("Taken: yes", "Taken: yes"));
    }
}

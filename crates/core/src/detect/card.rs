//! Payment card numbers: they start like a card a network issues, have as
//! many digits as its cards do, and end with the check digit the rest gives
//! (the Luhn checksum, docs/decisions/0004). Masked numbers (`•••• 4242`)
//! and order numbers aren't long enough or don't add up. Right after a word
//! like `card` the check digit may be wrong, as one misread digit makes it.
//! The code on its back counts after its name: `CVC 123`.

use super::{Hit, Match, SOFT, Text, number, one_time};

pub(super) const RULE: &str = "card-number";
const CODE: &str = "card-security-code";
/// The OCR reads `CVV` as `CW` at times.
const CODE_NAMES: &[&str] = &["cvc", "cvc2", "cvv", "cvv2", "cw"];
/// Words before a card number, up to `NEAR` words away: `card for ads 4242 ...`.
const CARD_WORDS: &[&str] = &["card", "visa", "mastercard", "amex", "debit", "credit"];
const NEAR: usize = 4;
/// The most digits a card number has.
const LONGEST: usize = 19;

pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let mut found = Vec::new();
    let mut at = 0;
    while at < c.len() {
        let card = card_at(c, at).map(|end| (RULE, end));
        match card.or_else(|| Some((CODE, code_at(c, at)?))) {
            Some((rule, end)) => {
                found.push(Match {
                    rule,
                    chars: at..end,
                });
                at = end;
            }
            None => at += 1,
        }
    }
    found
}

/// The code of a card in a form, where its name is above it or to the left.
pub(super) fn find_apart(texts: &[Text]) -> Vec<Hit> {
    let names = |c: &[char]| {
        let words = number::words_before(c, c.len(), 2);
        let security = words == ["code", "security"];
        security || words.iter().any(|word| CODE_NAMES.contains(&word.as_str()))
    };
    let is_code = |c: &[char]| matches!(c.len(), 3 | 4) && c.iter().all(char::is_ascii_digit);
    one_time::apart(texts, CODE, names, is_code)
}

/// Where a card's security code starting at `at` ends, if one does:
/// `CVC 123`, `CVV: 1234`.
fn code_at(c: &[char], at: usize) -> Option<usize> {
    let digits = c[at..].iter().take_while(|c| c.is_ascii_digit()).count();
    let end = at + digits;
    let signs = c[..at].iter().rev();
    let signs = signs
        .take_while(|c| matches!(**c, ':' | ' ' | SOFT))
        .count();
    let name = at - signs;
    let words = number::words_before(c, name, 1);
    let named = words.iter().any(|word| CODE_NAMES.contains(&word.as_str()));
    let named = named && c[name - 1].is_alphanumeric();
    let goes_on = c.get(end).is_some_and(|c| c.is_alphanumeric())
        || number::goes_on(c, end, &['.', '-', '/']);
    (matches!(digits, 3 | 4) && matches!(signs, 1..=3) && named && !goes_on).then_some(end)
}

/// Whether `header` says card numbers are under it: `Card`, `Card number`.
pub(super) fn is_name(header: &[char]) -> bool {
    let words = number::words_before(header, header.len(), 2);
    words.iter().any(|word| CARD_WORDS.contains(&word.as_str()))
}

/// Whether `value`, under such a header, can be a card number.
pub(super) fn could_be(value: &str) -> bool {
    let digits = value.chars().filter(char::is_ascii_digit).count();
    let letters = value.chars().filter(|c| c.is_alphabetic()).count();
    let signs = |c: char| c.is_alphanumeric() || " -".contains(c);
    digits + letters >= 13
        && digits + letters <= LONGEST
        && 3 * letters <= digits
        && value.chars().all(signs)
}

/// Where a card number starting at `at` ends, if one does.
fn card_at(c: &[char], at: usize) -> Option<usize> {
    if !number::starts(c, at, &['.', '-']) {
        return None;
    }
    let words = number::words_before(c, at, NEAR);
    let named = words.iter().any(|word| CARD_WORDS.contains(&word.as_str()));
    let mut digits = Vec::new();
    let mut sure = 0;
    // How many digits come before each space or dash.
    let mut breaks = Vec::new();
    let mut card = None;
    let mut k = at;
    // Whether every group so far has four digits.
    let mut fours = true;
    loop {
        let whole = number::group(c, k).filter(|g| !g.cut);
        let group = whole
            .or_else(|| number::before_word(c, k))
            .or_else(|| number::repeated(c, k, 4).filter(|_| k > at && fours));
        let Some(group) = group else {
            break;
        };
        fours &= group.digits.len() == 4;
        k = group.chars.end;
        sure += group.sure;
        digits.extend(group.digits);
        if digits.len() > LONGEST {
            break;
        }
        // Most of it has to have been read as digits, or half of it if it's
        // in fours.
        let enough = 4 * sure >= 3 * digits.len() || (fours && 2 * sure >= digits.len());
        if enough
            && issued(&digits)
            && grouped(digits.len(), &breaks)
            && (named || luhn(&digits))
            && !number::goes_on(c, k, &['-', '.'])
        {
            card = Some(k);
        }
        let Some(next) = after_gap(c, k) else {
            break;
        };
        // The OCR puts soft spaces where there may be nothing.
        if c[k..next] != [SOFT] {
            breaks.push(digits.len());
        }
        k = next;
    }
    card
}

/// Where the next group of digits starts: after a space, or after a dash
/// that may have a space on either side.
fn after_gap(c: &[char], k: usize) -> Option<usize> {
    let dash = k + usize::from(number::space(c, k));
    if c.get(dash) == Some(&'-') {
        Some(dash + 1 + usize::from(number::space(c, dash + 1)))
    } else {
        (dash > k).then_some(dash)
    }
}

/// Whether a card number may start like `digits` and be as long: Visa,
/// Mastercard, Maestro, American Express, Diners Club, JCB, Discover and
/// UnionPay.
fn issued(digits: &[u32]) -> bool {
    let first = |n: usize| digits.iter().take(n).fold(0, |v, d| v * 10 + d);
    match digits.len() {
        13 => first(1) == 4,
        14 => matches!(first(2), 36 | 38 | 39) || matches!(first(3), 300..=305),
        15 => matches!(first(2), 34 | 37),
        16 => {
            matches!(first(1), 4 | 6)
                || matches!(first(2), 50..=58)
                || matches!(first(4), 2221..=2720 | 3528..=3589)
        }
        17 | 18 => first(2) == 62,
        19 => first(1) == 4 || first(2) == 62,
        _ => false,
    }
}

/// Whether the digits are split up only where cards split them: in fours,
/// or as 4-6-5 and 4-6-4 on 14 and 15-digit cards.
fn grouped(len: usize, breaks: &[usize]) -> bool {
    breaks.iter().all(|at| match len {
        14 | 15 => matches!(at, 4 | 10),
        _ => at % 4 == 0,
    })
}

/// The checksum every card number passes: from the right, every second
/// digit counts double (its digits added up), and the sum ends in 0.
fn luhn(digits: &[u32]) -> bool {
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &d)| match i % 2 {
            0 => d,
            _ if d > 4 => 2 * d - 9,
            _ => 2 * d,
        })
        .sum();
    sum % 10 == 0
}

#[cfg(test)]
mod tests {
    use super::super::testing::{glued, layout, spaced};
    use super::*;
    use crate::Line;

    fn cards(words: &[&str]) -> Vec<String> {
        cards_in(&spaced(words))
    }

    fn cards_in(line: &Line) -> Vec<String> {
        let text = Text::new(&[line]);
        find(&text)
            .into_iter()
            .map(|m| text.string(m.chars))
            .collect()
    }

    #[test]
    fn finds_the_code_on_its_back() {
        for (words, code) in [
            (&["exp", "08/28", "CVC", "123"][..], "123"),
            (&["CVV:", "1234,"], "1234"),
            (&["cvv2", ":", "123"], "123"),
        ] {
            assert_eq!(cards(words), vec![code]);
        }
        for words in [
            &["CVC", "12345"][..],
            &["CVC", "123.5"],
            &["CVC", "is", "the", "123"],
            &["CVC-123"],
            &["CW", "2026-01-04"],
            &["<info@shop.cw>", "2026,"],
            &["version", "123"],
        ] {
            assert_eq!(cards(words), Vec::<String>::new(), "{words:?}");
        }
    }

    #[test]
    fn finds_the_code_in_a_form() {
        let form = |label: &str, value: &str| {
            let words: Vec<&str> = label.split(' ').collect();
            let lines = [layout(&words, 8.0, 0.0), layout(&[value], 8.0, 25.0)];
            let texts: Vec<Text> = lines.iter().map(|line| Text::new(&[line])).collect();
            find_apart(&texts).len()
        };
        assert_eq!(form("CVC", "123"), 1);
        assert_eq!(form("Security code", "1234"), 1);
        assert_eq!(form("Order", "1234"), 0);
        assert_eq!(form("CVC", "08/28"), 0);
    }

    /// The networks' published test numbers.
    #[test]
    fn finds_cards_of_every_network() {
        for number in [
            "4242424242424242",
            "4222222222222",
            "5555555555554444",
            "2223003122003222",
            "378282246310005",
            "36227206271667",
            "3530111333300000",
            "6011111111111117",
            "6200000000000005",
        ] {
            assert_eq!(cards(&[number]), vec![number]);
        }
    }

    #[test]
    fn finds_grouped_cards_and_what_the_ocr_made_of_them() {
        for (words, card) in [
            (
                &["Card", "4242", "4242", "4242", "4242", "exp", "08/28"][..],
                "4242 4242 4242 4242",
            ),
            (&["card=5105-1051-0510-5100"], "5105-1051-0510-5100"),
            (&["3782", "822463", "10005"], "3782 822463 10005"),
            // Dashes with spaces around them, zeros and ones as letters.
            (
                &["4242", "¯", "4242", "¯4242", "¯", "4242"],
                "4242 - 4242 -4242 - 4242",
            ),
            (&["4OOO", "0000", "0000", "0O85."], "4OOO 0000 0000 0O85"),
            (&["6011", "1111", "111l", "1117"], "6011 1111 111l 1117"),
            (&["4000", "eoee", "eoee", "0085"], "4000 eoee eoee 0085"),
            // The next column's number isn't part of it.
            (
                &["4000", "0000", "0000", "0085", "1200"],
                "4000 0000 0000 0085",
            ),
            // Nor is a word the OCR stuck to it.
            (&["card=4000000000000085code=ok"], "4000000000000085"),
            (&["4000", "0000", "0000", "0085Sold"], "4000 0000 0000 0085"),
            // A digit misread, after a word that says what it is.
            (
                &["Card", "number:", "4242", "4242", "4242", "4212"],
                "4242 4242 4242 4212",
            ),
            (
                &["my", "visa", "is", "4000000000000035"],
                "4000000000000035",
            ),
        ] {
            assert_eq!(cards(words), vec![card], "{words:?}");
        }
        let line = glued(&["40000000", "00000085"]);
        assert_eq!(cards_in(&line), vec!["4000000000000085"]);
    }

    #[test]
    fn leaves_other_numbers_alone() {
        for words in [
            // Not a card's length.
            &["card", "4242", "4242", "4242"],
            // One digit off, or not a card's first digits.
            &["4242424242424241"][..],
            &["1735689600000"],
            &["9242424242424242"],
            // Order numbers and masked cards.
            &["4860-0583-4156"],
            &["****", "****", "****", "4242"],
            &["ending", "in", "4242"],
            // Part of something longer.
            &["42424242424242424242"],
            &["0.4242424242424242"],
            &["a4242424242424242"],
            &["4242424242424242f"],
            // Words between numbers.
            &["4000", "else", "less", "0085"],
            // Not split where cards are.
            &["42", "424242", "42424242"],
        ] {
            assert!(cards(words).is_empty(), "{words:?}");
        }
    }
}

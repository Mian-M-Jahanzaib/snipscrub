//! Codes that are sent to somebody who signs in, in the words such messages
//! use: `482913 is your Shop verification code`, `Your Shop code: 482-913`
//! (docs/decisions/0042). In emails, the code is often by itself below that.
//! `named` finds those that only follow their name: `Verification code: 482913`.

use super::named::to_the_right;
use super::number::{self, digit, space};
use super::{Hit, Match, SOFT, Text};
use crate::Rect;

const RULE: &str = "one-time-code";
/// The OCR reads `OTP` as `OT P` at times.
const NAMES: &[&str] = &["code", "otp", "ot", "passcode", "pin"];
/// The words for `your` in the languages that say `code`, too.
const YOUR: &[&str] = &["your", "dein", "ihr", "ton", "votre", "je", "uw"];
const IS: &[&str] = &["is", "as", "ist", "lautet", "est"];
/// How many words say what the code is for: `your Shop account security code`.
const BETWEEN: usize = 4;
/// Words that say a code is for signing in: `Enter this code to verify ...`.
#[rustfmt::skip]
const SIGN_IN: &[&str] = &[
    "2fa", "access", "authentication", "backup", "confirm", "confirmation", "login", "recovery",
    "reset", "security", "sign", "signin", "time", "verification", "verify",
];
/// How far above a code the text about it may be, and how far beside it
/// that may end, in heights of the code.
const ABOVE: f32 = 4.0;
const BESIDE: f32 = 8.0;

pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let mut found = Vec::new();
    let mut at = 0;
    while at < c.len() {
        let end = end(c, at).filter(|end| is_named_before(c, at) || is_named_after(c, *end));
        found.extend(end.map(|end| Match {
            rule: RULE,
            chars: at..end,
        }));
        at = end.unwrap_or(at + 1);
    }
    found
}

/// Codes that are all there is in a run of text, where the one above or to
/// the left says what it is.
pub(super) fn find_apart(texts: &[Text]) -> Vec<Hit> {
    apart(texts, RULE, names_code, is_code)
}

/// What `rule` finds in runs of text that are a value by themselves, if the
/// one above or to the left names it.
pub(super) fn apart(
    texts: &[Text],
    rule: &'static str,
    names: fn(&[char]) -> bool,
    is_value: fn(&[char]) -> bool,
) -> Vec<Hit> {
    let names = texts.iter().filter(|text| names(&text.chars));
    let names: Vec<Rect> = names.filter_map(Text::bounds).collect();
    let mut hits = Vec::new();
    for (run, text) in texts.iter().enumerate() {
        let Some(code) = text.bounds().filter(|_| is_value(&text.chars)) else {
            continue;
        };
        let above = |name: &Rect| {
            let gap = code.y - name.bottom();
            let beside = (code.x - name.right()).max(name.x - code.right());
            (-0.3..ABOVE).contains(&(gap / code.height)) && beside < BESIDE * code.height
        };
        if names
            .iter()
            .any(|name| above(name) || to_the_right(name, &code).is_some())
        {
            hits.push(Hit {
                rule,
                parts: vec![(run, 0..text.chars.len())],
                boxes: None,
            });
        }
    }
    hits
}

/// Whether `c` is a code and nothing else. Emails put some space between its
/// digits at times: `4 8 2 9 1 3`.
fn is_code(c: &[char]) -> bool {
    let digits: Vec<&[char]> = c.split(|c| matches!(*c, ' ' | SOFT)).collect();
    let single = |digits: &&[char]| digits.len() == 1 && digits[0].is_ascii_digit();
    matches!(digits.len(), 4..=8) && digits.iter().all(single) || end(c, 0) == Some(c.len())
}

/// Whether `c` is about a code for signing in: `Your verification code is:`,
/// `Enter this code to sign in`, `PIN`.
fn names_code(c: &[char]) -> bool {
    let text: String = c.iter().collect();
    let split = |c: char| !c.is_alphanumeric();
    if text.split(split).any(|word| word == "PIN") {
        return true;
    }
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split(split).filter(|it| !it.is_empty()).collect();
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    let once = has(&["password"]) && has(&["one"]) && has(&["time"]);
    has(&["otp", "passcode"]) || once || has(&["code"]) && (has(YOUR) || has(SIGN_IN))
}

/// Where four to eight digits starting at `at` end, if there are as many. They
/// may be in two halves: `482-913`, `482 913`. Some may be misread as letters.
fn end(c: &[char], at: usize) -> Option<usize> {
    let digits = |at: usize| c[at..].iter().map_while(|c| digit(*c)).count();
    let (half, middle) = (digits(at), at + digits(at));
    let joint = space(c, middle) || c.get(middle) == Some(&'-');
    let halves = joint && matches!(half, 3 | 4) && digits(middle + 1) == half;
    let (count, end) = if halves {
        (2 * half, middle + 1 + half)
    } else {
        (half, middle)
    };
    let signs = &['-', '.', ',', '/', ':'];
    let whole = number::starts(c, at, signs) && !number::goes_on(c, end, signs);
    let word = c.get(end).is_some_and(|c| c.is_alphanumeric());
    let sure = c[at..end].iter().filter(|c| c.is_ascii_digit()).count();
    (matches!(count, 4..=8) && 2 * sure >= count && whole && !word).then_some(end)
}

/// `Your Shop code is: `
fn is_named_before(c: &[char], at: usize) -> bool {
    let words = number::words_before(c, at, BETWEEN + 3);
    let has = |list: &[&str], k: usize| words.get(k).is_some_and(|it| list.contains(&it.as_str()));
    let name = usize::from(has(IS, 0));
    has(NAMES, name) && (name + 1..words.len()).any(|k| has(YOUR, k))
}

/// ` is your Shop code`
fn is_named_after(c: &[char], end: usize) -> bool {
    let sentence = c[end..].iter().take_while(|c| !".,:;!?".contains(**c));
    let sentence: String = sentence.collect::<String>().to_lowercase();
    let words: Vec<&str> = sentence
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let [is, your, rest @ ..] = &words[..] else {
        return false;
    };
    let name = rest.iter().take(BETWEEN + 1).any(|it| NAMES.contains(it));
    IS.contains(is) && YOUR.contains(your) && name
}

#[cfg(test)]
mod tests {
    use super::super::testing::{layout, spaced};
    use super::*;

    fn codes(line: &str) -> Vec<String> {
        let words: Vec<&str> = line.split(' ').collect();
        let line = spaced(&words);
        let text = Text::new(&[&line]);
        let found = find(&text).into_iter();
        found.map(|found| text.string(found.chars)).collect()
    }

    #[test]
    fn finds_codes_in_messages() {
        for (line, code) in [
            ("482913 is your verification code.", "482913"),
            ("G-482913 is your Shop verification code", "482913"),
            ("Shop: 482913 is your OTP, valid for ten minutes", "482913"),
            ("Use 482913 as your Shop account security code", "482913"),
            ("482 913 is your Shop code", "482 913"),
            ("Your Shop code: 482-913", "482-913"),
            ("Your Shop code is 4829. Never share it.", "4829"),
            ("YOUR SHOP ID CODE IS: 48291376", "48291376"),
            ("Ihr Code lautet 482913", "482913"),
            ("Votre code est 482913", "482913"),
            ("4B2913 is your OT P, valid for ten minutes", "4B2913"),
            ("Your Shop code is @623@7", "@623@7"),
        ] {
            assert_eq!(codes(line), [code], "{line}");
        }
    }

    /// The codes among `lines`, each 25 px below the one before.
    fn below(lines: &[&str]) -> Vec<String> {
        let words = lines.iter().map(|line| line.split(' ').collect::<Vec<_>>());
        let lines: Vec<_> = words
            .enumerate()
            .map(|(row, words)| layout(&words, 8.0, row as f32 * 25.0))
            .collect();
        let texts: Vec<Text> = lines.iter().map(|line| Text::new(&[line])).collect();
        let found = find_apart(&texts).into_iter();
        found
            .flat_map(|hit| hit.parts)
            .map(|(run, chars)| texts[run].string(chars))
            .collect()
    }

    #[test]
    fn finds_codes_below_what_they_are_for() {
        for (name, code) in [
            ("Your verification code is:", "482913"),
            ("Enter this code to sign in:", "482 913"),
            ("Your one-time password", "4 8 2 9 1 3"),
            ("Use this OTP within ten minutes", "48291376"),
            ("PIN", "4829"),
        ] {
            assert_eq!(
                below(&["Hello Dana,", name, code, "The Shop"]),
                [code],
                "{name}"
            );
        }
    }

    #[test]
    fn leaves_numbers_below_other_text() {
        for (above, number) in [
            ("This code prints", "1024"),
            ("Your order number", "482913"),
            ("Pin this message", "2026"),
            ("Your verification code is on its way", "Order 482913"),
            ("Your security code", "12"),
            ("Your security code", "2026-01-04"),
        ] {
            assert_eq!(below(&[above, number]), Vec::<String>::new(), "{above}");
        }
        // Too far away
        let far = ["Your security code", "", "", "was sent", "482913"];
        assert_eq!(below(&far), Vec::<String>::new());
    }

    #[test]
    fn leaves_other_numbers() {
        for line in [
            "482913 is your order number. Enter the code at the door",
            "Error code: 500123",
            "the exit code is 1024",
            "Your order 482913 has shipped, the code is in the box",
            "Your code is 12 lines long",
            "Your code is 482913482913",
            "Your code has 4829 lines",
            "Bobo is your code name",
            "1.2048 is your version of the code",
            "",
        ] {
            assert_eq!(codes(line), Vec::<String>::new(), "{line}");
        }
    }
}

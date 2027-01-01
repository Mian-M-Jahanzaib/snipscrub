//! Codes that are sent to somebody who signs in, in the words such messages
//! use: `482913 is your Shop verification code`, `Your Shop code: 482-913`
//! (docs/decisions/0042). `named` finds those that only follow their name:
//! `Verification code: 482913`.

use super::number::{self, digit, space};
use super::{Match, Text};

const RULE: &str = "one-time-code";
/// The OCR reads `OTP` as `OT P` at times.
const NAMES: &[&str] = &["code", "otp", "ot", "passcode", "pin"];
/// The words for `your` in the languages that say `code`, too.
const YOUR: &[&str] = &["your", "dein", "ihr", "ton", "votre", "je", "uw"];
const IS: &[&str] = &["is", "as", "ist", "lautet", "est"];
/// How many words say what the code is for: `your Shop account security code`.
const BETWEEN: usize = 4;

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
    use super::super::testing::spaced;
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

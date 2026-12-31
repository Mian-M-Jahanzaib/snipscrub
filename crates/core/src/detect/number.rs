//! Digits as the OCR reads them, for the rules that match numbers: `ip`,
//! `card` and `phone`.

use std::ops::Range;

use super::SOFT;

/// The digit `c` is, or is mistaken for. A zero with a slash or a dot in it
/// comes back as `192.e.2.7` or `198.51.1@@.9`, and a narrow `4` as `U`.
pub(super) fn digit(c: char) -> Option<u32> {
    match c {
        'o' | 'O' | 'e' | '@' => Some(0),
        'l' | 'I' | 'i' | '|' => Some(1),
        'U' => Some(4),
        'S' | 's' => Some(5),
        'B' => Some(8),
        _ => c.to_digit(10),
    }
}

/// A run of digits with nothing between them.
pub(super) struct Group {
    pub chars: Range<usize>,
    pub digits: Vec<u32>,
    /// How many of them were read as digits, not as something like one.
    pub sure: usize,
    /// Whether a letter that can't be a digit follows, as in `40px`.
    pub cut: bool,
}

/// The digits starting at `at`, if there are any. Letters alone, such as
/// `is` or `Bob`, are a word, except for a single one.
pub(super) fn group(chars: &[char], at: usize) -> Option<Group> {
    let digits: Vec<u32> = chars.get(at..)?.iter().map_while(|&c| digit(c)).collect();
    let end = at + digits.len();
    let sure = chars[at..end].iter().filter(|c| c.is_ascii_digit()).count();
    (digits.len() == 1 || sure > 0).then(|| Group {
        chars: at..end,
        digits,
        sure,
        cut: chars.get(end).is_some_and(|c| c.is_alphanumeric()),
    })
}

/// Digits at `at` that were all read as letters, as in `198.51.lee.77`. By
/// themselves they're a word: only the digits around them, for the rule to
/// check, make them a number.
pub(super) fn letters(chars: &[char], at: usize) -> Option<Group> {
    // Among them, a zero with a dot in it may also be an `a`.
    let read = |&c: &char| if c == 'a' { Some(0) } else { digit(c) };
    let digits: Vec<u32> = chars.get(at..)?.iter().map_while(read).collect();
    let end = at + digits.len();
    let cut = chars.get(end).is_some_and(|c| c.is_alphanumeric());
    let only_letters = chars[at..end].iter().all(|c| !c.is_ascii_digit());
    (!digits.is_empty() && only_letters && !cut).then_some(Group {
        chars: at..end,
        digits,
        sure: 0,
        cut,
    })
}

/// The same, for groups with spaces around them, where a word would be more
/// likely: one digit `count` times or more, as in `4000 eoee eoee 1844`.
pub(super) fn repeated(chars: &[char], at: usize, count: usize) -> Option<Group> {
    letters(chars, at)
        .filter(|g| g.digits.len() >= count && g.digits.iter().all(|digit| *digit == g.digits[0]))
}

/// The digits starting at `at` up to a word the OCR stuck to them, as in
/// `card=4000000000005753code=declined`. Only what was read as digits counts,
/// as the word may start with an `S` or `o`. One letter is no word: `5309B`
/// is a part number.
pub(super) fn before_word(chars: &[char], at: usize) -> Option<Group> {
    let digits: Vec<u32> = chars
        .get(at..)?
        .iter()
        .map_while(|c| c.to_digit(10))
        .collect();
    let end = at + digits.len();
    let word = chars.get(end..end + 2)?.iter().all(|c| c.is_alphabetic());
    (word && !digits.is_empty()).then_some(Group {
        chars: at..end,
        sure: digits.len(),
        digits,
        cut: true,
    })
}

/// Whether a space, real or soft, is at `k`.
pub(super) fn space(chars: &[char], k: usize) -> bool {
    chars.get(k).is_some_and(|&c| c == ' ' || c == SOFT)
}

/// Whether a number can start at `at`: not inside a word, nor after a digit
/// and one of `joints`, where it carries on a longer number.
pub(super) fn starts(chars: &[char], at: usize, joints: &[char]) -> bool {
    let before = |n: usize| at.checked_sub(n).map(|k| chars[k]);
    match before(1) {
        Some(c) if joints.contains(&c) => !before(2).is_some_and(|c| c.is_ascii_digit()),
        Some(c) => !c.is_alphanumeric(),
        None => true,
    }
}

/// Whether a number that ends at `end` carries on: a digit follows, or one
/// of `joints` and then a digit.
pub(super) fn goes_on(chars: &[char], end: usize, joints: &[char]) -> bool {
    let is_digit = |k: usize| chars.get(k).is_some_and(char::is_ascii_digit);
    is_digit(end) || (chars.get(end).is_some_and(|c| joints.contains(c)) && is_digit(end + 1))
}

/// The last `count` words before `at`, nearest first and lower-cased. Signs
/// and spaces aren't part of a word: `CLIENT_IP = "` ends in `ip`, `client`.
pub(super) fn words_before(chars: &[char], at: usize, count: usize) -> Vec<String> {
    chars[..at]
        .rsplit(|c| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .take(count)
        .map(|word| word.iter().collect::<String>().to_ascii_lowercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn digits_read_as_letters_count() {
        let digits = |s: &str| group(&chars(s), 0).map(|g| (g.digits, g.sure, g.cut));
        assert_eq!(digits("1@@.9"), Some((vec![1, 0, 0], 1, false)));
        assert_eq!(digits("e.2"), Some((vec![0], 0, false)));
        assert_eq!(digits("U15) 555"), Some((vec![4, 1, 5], 2, false)));
        assert_eq!(digits("40px"), Some((vec![4, 0], 2, true)));
        assert_eq!(digits("is it"), None);
        assert_eq!(digits("x1"), None);
        assert_eq!(digits(""), None);
    }

    #[test]
    fn a_word_stuck_to_digits_is_left_out() {
        let digits = |s: &str| before_word(&chars(s), 0).map(|g| g.digits);
        assert_eq!(digits("53code=ok"), Some(vec![5, 3]));
        assert_eq!(digits("53Sold"), Some(vec![5, 3]));
        for none in ["53", "53 code", "53B", "53B7", "code"] {
            assert_eq!(digits(none), None, "{none}");
        }
    }

    #[test]
    fn a_number_starts_and_ends_at_its_edges() {
        let c = chars("v1.2 (3-4)");
        assert!(!starts(&c, 1, &['.']), "after a letter");
        assert!(!starts(&c, 3, &['.']), "after a digit and a dot");
        assert!(starts(&c, 6, &['.', '-']), "after a bracket");
        assert!(starts(&c, 8, &['.']), "the dash isn't a joint here");
        assert!(goes_on(&c, 2, &['.']));
        assert!(!goes_on(&c, 4, &['.']));
        assert!(!goes_on(&c, 9, &['-']));
    }

    #[test]
    fn words_before_a_number_skip_signs() {
        let c = chars("set CLIENT_IP = \"1");
        assert_eq!(words_before(&c, c.len() - 1, 2), vec!["ip", "client"]);
        assert_eq!(words_before(&c, 0, 2), Vec::<String>::new());
    }
}

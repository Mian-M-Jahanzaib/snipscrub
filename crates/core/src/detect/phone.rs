//! Phone numbers, in the ways people write them: with a country code after
//! a `+` or `00`, North American (`(212) 555-0142`), national ones that start with a
//! 0 (`07700 900142`), and any long number right after a word like `phone`.
//! Every other row of digits stays, as most are something else.

use super::number::{self, Group};
use super::{Match, Text};

pub(super) const RULE: &str = "phone-number";
/// Words before a phone number. One more word may come between, as in
/// `phone number:`.
const PHONE_WORDS: &[&str] = &[
    "phone",
    "telephone",
    "tel",
    "mobile",
    "cell",
    "fax",
    "whatsapp",
];
/// Words that may follow one of those in a table's header.
const NUMBER_WORDS: &[&str] = &["number", "numbers", "no", "nr"];
/// The signs that join the parts of a phone number, or of what isn't one.
const JOINTS: &[char] = &['-', '.', '_'];
/// The fewest digits of a number whose country code shows, in case the OCR
/// lost its end.
const SHORTEST: usize = 8;

/// A group of digits, and whether a sign and not just a space is before it.
struct Part {
    group: Group,
    sign: bool,
}

pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let mut found = Vec::new();
    let mut at = 0;
    while at < c.len() {
        match phone_at(c, at) {
            Some(end) => {
                found.push(Match {
                    rule: RULE,
                    chars: at..end,
                });
                at = end;
            }
            None => at += 1,
        }
    }
    found
}

/// Whether `header` says phone numbers are under it: `Phone`, `Work mobile`,
/// `Phone number`.
pub(super) fn is_name(header: &[char]) -> bool {
    let words = number::words_before(header, header.len(), 2);
    let phone = |word: &String| PHONE_WORDS.contains(&word.as_str());
    match &words[..] {
        [last, before] if NUMBER_WORDS.contains(&last.as_str()) => phone(before),
        [last, ..] => phone(last),
        [] => false,
    }
}

/// Whether `value`, under such a header, can be a phone number in any shape.
pub(super) fn could_be(value: &str) -> bool {
    let digits = value.chars().filter(char::is_ascii_digit).count();
    let letters = value.chars().filter(|c| c.is_alphabetic()).count();
    let signs = |c: char| c.is_alphanumeric() || " +-().".contains(c);
    let c: Vec<char> = value.chars().collect();
    matches!(digits, 7..=15)
        && 3 * letters <= digits
        && value.chars().all(signs)
        && !dated(&parts(&c, 0))
}

/// Where a phone number starting at `at` ends, if one does.
fn phone_at(c: &[char], at: usize) -> Option<usize> {
    let bracket = c[at] == '(';
    let plus = c[at] == '+';
    // The OCR loses the space in `call +44 20 7946 0142` at times. The `e` of
    // `1e+600000` is no word.
    let letters = |c: &[char]| c.iter().all(|c| c.is_alphabetic());
    let after_word = plus && at > 1 && letters(&c[at - 2..at]);
    if !after_word && !number::starts(c, at, JOINTS) {
        return None;
    }
    if let Some(end) = bracket.then(|| misread_area(c, at)).flatten() {
        return Some(end);
    }
    let sign = usize::from(bracket || plus);
    let parts = parts(c, at + sign);
    // The digits come right away, or a space after the sign, unless it's a
    // sum: `+ 123456789000`.
    let first = parts.first()?.group.chars.start;
    if first > at + 2 * sign || (plus && first > at + 1 && parts.len() == 1) {
        return None;
    }
    let named = || {
        number::words_before(c, at, 2)
            .iter()
            .any(|word| PHONE_WORDS.contains(&word.as_str()))
    };
    let count = if plus {
        international(&parts)
    } else {
        north_american(&parts, bracket, &named)
            .or_else(|| lost_dash(c, &parts, bracket))
            .or_else(|| national(&parts))
            .or_else(|| double_zero(c, &parts))
            .or_else(|| named().then(|| any(&parts)).flatten())
    }?;
    let used = &parts[..count];
    let digits: usize = used.iter().map(|p| p.group.digits.len()).sum();
    let sure: usize = used.iter().map(|p| p.group.sure).sum();
    let end = used.last()?.group.chars.end;
    // Most of it has to have been read as digits.
    let whole = 3 * sure >= 2 * digits && !number::goes_on(c, end, JOINTS);
    let number = !dated(used) && !decimals(used, c) && !code(&c[at..end]);
    (whole && number).then_some(end)
}

/// Whether a date is in it, as in `#060-2024-04-26` or `+9999-12-31 23:59`.
fn dated(parts: &[Part]) -> bool {
    parts.windows(3).enumerate().any(|(n, date)| {
        let [year, month, day] = date else {
            return false;
        };
        let two = |part: &Part, most: u32| match part.group.digits[..] {
            [a, b] => part.sign && (1..=most).contains(&(10 * a + b)),
            _ => false,
        };
        let years = match year.group.digits[..] {
            [1, 9, _, _] | [2, 0, _, _] => true,
            _ => n == 0 && year.group.digits.len() >= 4,
        };
        years && two(month, 12) && two(day, 31)
    })
}

/// Whether it's code: digits grouped by `_`, as in `0x07_06_05_04_03` and
/// `2_000_000_000`, or a sum, as in `+ 192 - 1023 - 53`. A single `_` is a
/// dash misread.
fn code(c: &[char]) -> bool {
    let sum = c.starts_with(&['+', ' ']) && c.windows(3).any(|w| w == [' ', '-', ' ']);
    sum || c.iter().filter(|&&c| c == '_').count() > 1
}

/// Whether two groups with only a dot between them are a number with
/// decimals, as in `+345678.5432`. Registries write `+1.2125550142`.
fn decimals(parts: &[Part], c: &[char]) -> bool {
    let [whole, rest] = parts else {
        return false;
    };
    let country = matches!(whole.group.digits[..], [1 | 7] | [2..=9, _] | [2..=9, _, _]);
    c.get(whole.group.chars.end) == Some(&'.')
        && !(country && rest.group.digits.iter().any(|digit| *digit != 0))
}

/// Where the number at the bracket at `at` ends, if it's a North American
/// one whose area code was misread: `(3B) 555-0179`, `(2%) 555-0146`.
fn misread_area(c: &[char], at: usize) -> Option<usize> {
    let area = c[at + 1..].iter().take(4).take_while(|&&c| c != ')');
    let close = at + 1 + area.clone().count();
    let digits = area.clone().filter(|c| c.is_ascii_digit()).count();
    let misread = digits < 3 && area.clone().all(|&c| c != ' ' && c != '(');
    if c.get(close) != Some(&')') || !misread || digits == 0 || close < at + 3 {
        return None;
    }
    let from = close + 1 + usize::from(number::space(c, close + 1));
    match &parts(c, from)[..] {
        [exchange, line, ..] if exchange.group.sure == 3 && line.group.sure == 4 && line.sign => {
            let end = line.group.chars.end;
            (!number::goes_on(c, end, JOINTS)).then_some(end)
        }
        _ => None,
    }
}

/// The groups of digits from `from` on, as far as they can be one number.
fn parts(c: &[char], from: usize) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    let mut k = from;
    while let Some((start, sign)) = after_gap(c, k) {
        if parts.is_empty() && sign {
            break;
        }
        let whole = number::group(c, start).map(|g| with_zeros(c, g));
        let whole = whole.filter(|g| !g.cut);
        let group = whole
            .or_else(|| number::before_word(c, start))
            .or_else(|| (!parts.is_empty()).then(|| letters(c, start)).flatten());
        match group {
            Some(group) if group.digits.len() <= 15 => {
                k = group.chars.end;
                let ends = group.cut;
                parts.push(Part { group, sign });
                if ends {
                    break;
                }
            }
            _ => break,
        }
    }
    parts
}

/// `group` and the digits after it, if two zeros between them were read as a
/// `%`: `07700 9%160`.
fn with_zeros(c: &[char], group: Group) -> Group {
    let end = group.chars.end;
    let next = number::group(c, end + 1).filter(|_| c.get(end) == Some(&'%'));
    let Some(next) = next.filter(|next| next.sure == next.digits.len()) else {
        return group;
    };
    Group {
        chars: group.chars.start..next.chars.end,
        digits: [&group.digits[..], &[0, 0], &next.digits].concat(),
        sure: group.sure + next.sure,
        cut: next.cut,
    }
}

/// Digits at `at` that were all read as letters, before a group that wasn't:
/// `415 SSS 0122`.
fn letters(c: &[char], at: usize) -> Option<Group> {
    let group = number::repeated(c, at, 3)?;
    let (next, _) = after_gap(c, group.chars.end)?;
    let next = number::group(c, next)?;
    (next.sure == next.digits.len()).then_some(group)
}

/// Where the next group of digits starts, and whether a sign is before it:
/// a dash, `_` (a dash misread) or bracket with spaces around it, or a dot
/// without.
fn after_gap(c: &[char], k: usize) -> Option<(usize, bool)> {
    let space = |k: usize| number::space(c, k);
    if c.get(k) == Some(&'.') {
        return (!space(k + 1)).then_some((k + 1, true));
    }
    let first = k + usize::from(space(k));
    let mut next = first;
    while matches!(c.get(next), Some('-' | '_' | '(' | ')')) && next < first + 2 {
        next += 1;
    }
    let sign = next > first;
    Some((next + usize::from(sign && space(next)), sign))
}

/// How many of `parts` make up the number after a `+`: until there are as
/// many digits as the country's numbers have.
fn international(parts: &[Part]) -> Option<usize> {
    let digits: Vec<u32> = parts.iter().flat_map(|p| p.group.digits.clone()).collect();
    let full = match digits[..] {
        [1, 2..=9, ..] | [7, ..] => 11,
        [4, 4, ..] => 12,
        // No country's code starts with 0, and no area's with 0 or 1 in
        // North America.
        [0 | 1, ..] | [] => return None,
        // From 8 to 15 for the rest. The parts after eleven digits are most
        // often something else.
        _ => 11,
    };
    let mut total = 0;
    for (n, part) in parts.iter().enumerate() {
        total += part.group.digits.len();
        if total >= full {
            return (total <= 15).then_some(n + 1);
        }
    }
    // Without groups, `+` and a few digits are a count or a sum, and
    // `+2147483647` is the highest a computer counts to at times: no country
    // has a code such as 214.
    let known = full != 11 || matches!(digits[..], [1 | 7, ..]);
    let unused = matches!(digits[..], [2, 1, 0 | 4 | 5 | 7 | 9, ..] | [2, 8, ..]);
    let shortest = match parts.len() {
        1 if unused => return None,
        1 if known => full,
        1 => 10,
        _ => SHORTEST,
    };
    (total >= shortest).then_some(parts.len())
}

/// How many of `parts` make up a number with `00` for the `+`, as in
/// `0092 300 1234567`: the country's code ends the first group, and what
/// follows doesn't start with a 0. Two others start with `00` too: Windows
/// product IDs (`00330-69786-94884-AA948`), where letters come after the
/// digits, and order numbers in equal groups (`0047-8292-8054`).
fn double_zero(c: &[char], parts: &[Part]) -> Option<usize> {
    let [first, second, ..] = parts else {
        return None;
    };
    let code = &first.group.digits;
    if !matches!(code[..], [0, 0, 1..=9, ..])
        || code.len() > 5
        || second.group.digits.first() == Some(&0)
    {
        return None;
    }
    let mut total = 0;
    for (n, part) in parts.iter().enumerate() {
        total += part.group.digits.len();
        if total >= 12 {
            let end = part.group.chars.end;
            let equal = |p: &Part| p.group.digits.len() == code.len();
            // Nor are the codes of characters, `0028 1100 0029`, a number.
            let zeros = |p: &Part| p.group.digits.starts_with(&[0, 0]);
            let order = parts[1..=n].iter().all(|p| p.sign && equal(p))
                || parts[2..=n].iter().any(zeros)
                || (parts.len() > n + 1 && parts.iter().all(equal));
            return (total <= 15 && !product_id(c, end) && !order).then_some(n + 1);
        }
    }
    None
}

/// Whether what follows the digits that end at `end` is the rest of a
/// Windows product ID. The OCR may cut it in two before its letters:
/// `00330-76853-083` `15-AA755`.
fn product_id(c: &[char], end: usize) -> bool {
    let rest: Vec<char> = c[end..]
        .iter()
        .take_while(|&&c| c != ' ')
        .copied()
        .collect();
    let letters = |a: &char, b: &char| a.is_alphabetic() && b.is_alphabetic();
    match &rest[..] {
        ['-', a, ..] if a.is_alphabetic() => true,
        [.., '-', a, b, _, _, _] => letters(a, b),
        _ => false,
    }
}

/// How many of `parts` make up a North American number without a `+`: an
/// area code and an exchange, neither starting with 0 or 1, and four digits.
/// A `1` may come first. Spaces alone between them only count after a word
/// for phones (`named`), as columns of numbers look the same.
fn north_american(parts: &[Part], bracket: bool, named: &dyn Fn() -> bool) -> Option<usize> {
    let skip = usize::from(!bracket && parts.first()?.group.digits == [1]);
    let [area, exchange, line @ ..] = parts.get(skip..)? else {
        return None;
    };
    let code = |part: &Part| matches!(part.group.digits[..], [2..=9, _, _]);
    // The OCR splits the last four at times: `01 59`.
    let lines = match line {
        [a, ..] if a.group.digits.len() == 4 => 1,
        [a, b, ..] if a.group.digits.len() + b.group.digits.len() == 4 && !b.sign => 2,
        _ => return None,
    };
    let signs = exchange.sign && (bracket || line[0].sign);
    (code(area) && code(exchange) && (signs || named())).then_some(skip + 2 + lines)
}

/// How many of `parts` make up a North American number whose last dash the
/// OCR lost: `(617) 5550164`, `212-5550177`.
fn lost_dash(c: &[char], parts: &[Part], bracket: bool) -> Option<usize> {
    let skip = usize::from(!bracket && parts.first()?.group.digits == [1]);
    let [area, rest, ..] = parts.get(skip..)? else {
        return None;
    };
    let codes = matches!(area.group.digits[..], [2..=9, _, _])
        && matches!(rest.group.digits[..], [2..=9, _, _, _, _, _, _]);
    let sure = area.group.sure + rest.group.sure == 10;
    let sign = if bracket { ')' } else { '-' };
    let joined = c.get(area.group.chars.end) == Some(&sign);
    (codes && sure && joined).then_some(skip + 2)
}

/// How many of `parts` make up a national number: ten or eleven digits from
/// a 0 on, in groups like `020 7946 0142`, `0300-1234567` or, all in twos,
/// `06 12 34 56 78`. A date's first group has two digits, its last four.
fn national(parts: &[Part]) -> Option<usize> {
    let first = &parts.first()?.group.digits;
    if !matches!(first[..], [0, 1..=9, ..]) {
        return None;
    }
    let mut total = 0;
    for (n, part) in parts.iter().enumerate() {
        total += part.group.digits.len();
        if total >= 10 {
            let twos = parts[..=n].iter().all(|p| p.group.digits.len() == 2);
            // One digit alone is part of a drawing's `010 2.474l-8.61`.
            let long = parts[..=n].iter().all(|p| p.group.digits.len() > 1);
            let shape = (matches!(first.len(), 3..=5) && long) || twos;
            return (total <= 11 && n > 0 && shape).then_some(n + 1);
        }
    }
    None
}

/// How many of `parts` make up a number after a word for phones, whatever
/// its groups: at least seven digits.
fn any(parts: &[Part]) -> Option<usize> {
    let mut total = 0;
    for (n, part) in parts.iter().enumerate() {
        total += part.group.digits.len();
        if total >= 10 {
            return (total <= 15).then_some(n + 1);
        }
    }
    (total >= 7).then_some(parts.len())
}

#[cfg(test)]
mod tests {
    use super::super::testing::{glued, spaced};
    use super::*;

    fn phones(words: &[&str]) -> Vec<String> {
        let line = spaced(words);
        let text = Text::new(&[&line]);
        find(&text)
            .into_iter()
            .map(|m| text.string(m.chars))
            .collect()
    }

    /// Numbers from the ranges kept for fiction.
    #[test]
    fn finds_numbers_the_ways_people_write_them() {
        for number in [
            "(212) 555-0142",
            "(212)555-0142",
            "212-555-0142",
            "212.555.0142",
            "1-212-555-0142",
            "+1 212 555 0142",
            "+1 (212) 555-0142",
            "+1-212-555-0142",
            "+12125550142",
            "+44 20 7946 0142",
            "+44 7700 900142",
            "+92 300 1234567",
            "+33 6 12 34 56 78",
            "+91 98765 43210",
            "07700 900142",
            "020 7946 0142",
            "0300-1234567",
            "06 12 34 56 78",
            "0092 300 1234567",
            "0044 20 7946 0142",
            "0092-300-1234567",
            "0047 8292 8054",
            "+1.2125550142",
        ] {
            let mut words = vec!["Call"];
            words.extend(number.split(' '));
            words.extend(["today,", "24", "hours"]);
            assert_eq!(phones(&words), vec![number]);
        }
        assert_eq!(
            phones(&["is", "(617)", "555-0157", "or", "07700", "900142."]),
            vec!["(617) 555-0157", "07700 900142"]
        );
    }

    #[test]
    fn finds_numbers_the_ocr_misread() {
        for (words, read) in [
            (&["(2@2)", "555-0111"][..], "(2@2) 555-0111"),
            (&["(U15)", "555-0182"], "(U15) 555-0182"),
            (&["303-555-01", "59"], "303-555-01 59"),
            (&["to", "(617)", "5550164"], "(617) 5550164"),
            (&["to", "212-5550177"], "212-5550177"),
            (&["+1", "_415-555-0105"], "+1 _415-555-0105"),
            (&["+141555%191"], "+141555%191"),
            (&["07700", "9%160"], "07700 9%160"),
            (&["+", "I", "_415-555-0169"], "+ I _415-555-0169"),
            // Its end was lost.
            (&["+44", "20", "7946"], "+44 20 7946"),
            // The next word is stuck to it, or it to the word before.
            (&["phone=(202)", "555-0163code=ok"], "(202) 555-0163"),
            (
                &["or", "call+44", "20", "7946", "0142."],
                "+44 20 7946 0142",
            ),
            // Digits read as one letter or sign, and as letters only.
            (&["to", "(3B)", "555-0179"], "(3B) 555-0179"),
            (&["to", "(2%)", "555-0146"], "(2%) 555-0146"),
            (&["+1", "415", "SSS", "0122"], "+1 415 SSS 0122"),
        ] {
            assert_eq!(phones(words), vec![read], "{words:?}");
        }
    }

    #[test]
    fn a_word_for_phones_vouches_for_other_shapes() {
        for (words, number) in [
            (
                &["SUPPORT_PHONE=\"312", "555", "01e7\""][..],
                "312 555 01e7",
            ),
            (&["Phone", "number:", "2125550142"], "2125550142"),
            (&["Mobile", "300", "1234567"], "300 1234567"),
        ] {
            assert_eq!(phones(words), vec![number], "{words:?}");
        }
        assert!(phones(&["312", "555", "0147"]).is_empty());
        assert!(phones(&["Phone", "calls:", "24", "today"]).is_empty());
    }

    #[test]
    fn leaves_other_numbers_alone() {
        for words in [
            // Order numbers, dates, times, versions, addresses.
            &["0713-7870-4577"][..],
            &["0047-8292-8054"],
            &["1930-9587-0954."],
            &["2026-12-31", "10:20:30"],
            &["01-02-2026", "10", "items"],
            &["2026-12-31T10:20:30+0500"],
            &["192.168.100.200"],
            &["00330-07456-35783-AA112"],
            &["00330-69786-94884-AA948"],
            // Sums, sizes, ids.
            &["+1,234,567"],
            &["+12345678"],
            &["1920", "1080", "60"],
            &["f81d4fae-7dec-11d0-a765-00a0c91e6bf6"],
            &["4000", "0000", "0000", "0085"],
            &["123-456-78901"],
            &["555-0142"],
            &["212-555-0142B"],
            &["212.5550142"],
            &["(222.5550142,", "0)"],
            &["1E-571", "-8677148"],
            // Code: bytes, sums, dates and headings.
            &["0x07_06_05_04_03_02_01_00"],
            &["now", "+", "2_000_000_000"],
            &["52)", "+", "192", "-", "1023", "-", "53"],
            &["(+9999-12-31", "23:59)"],
            &["CHANGELOG.md#060-2024-04-26"],
            &["7.74545_01427_83414_07640e-4"],
            &["fma", "1e+600000", "1e+400001"],
            &["1E+136110821", "7"],
            &["+1200000000"],
            &["+345678.5432"],
            &["<compat>", "0028", "1100", "0029"],
            &["<compat>", "0028", "1100", "1161", "0029"],
            &["Decimal(5)", "+", "123456789000"],
            &["+2147483647"],
            &["1.75", "0", "010", "2.474l-8.61", "8.61"],
        ] {
            assert!(phones(words).is_empty(), "{words:?}");
        }
        // A product ID cut in two.
        let line = glued(&["00330-76853-083", "IS-AA755"]);
        assert!(find(&Text::new(&[&line])).is_empty());
    }
}

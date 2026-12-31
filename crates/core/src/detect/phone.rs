//! Phone numbers, in the ways people write them: with a country code after
//! a `+` or `00`, North American (`(212) 555-0142`), national ones that start with a
//! 0 (`07700 900142`), and any long number right after a word like `phone`.
//! Every other row of digits stays, as most are something else.

use super::number::{self, Group};
use super::{Match, Text};

const RULE: &str = "phone-number";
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
/// The signs that join the parts of a phone number.
const JOINTS: &[char] = &['-', '.'];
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

/// Where a phone number starting at `at` ends, if one does.
fn phone_at(c: &[char], at: usize) -> Option<usize> {
    let bracket = c[at] == '(';
    let plus = c[at] == '+';
    if !number::starts(c, at, JOINTS) {
        return None;
    }
    let sign = usize::from(bracket || plus);
    let parts = parts(c, at + sign);
    // The digits come right away, or a space after the sign.
    if parts.first()?.group.chars.start > at + 2 * sign {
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
            .or_else(|| national(&parts))
            .or_else(|| double_zero(c, &parts))
            .or_else(|| named().then(|| any(&parts)).flatten())
    }?;
    let used = &parts[..count];
    let digits: usize = used.iter().map(|p| p.group.digits.len()).sum();
    let sure: usize = used.iter().map(|p| p.group.sure).sum();
    let end = used.last()?.group.chars.end;
    // Most of it has to have been read as digits.
    (3 * sure >= 2 * digits && !number::goes_on(c, end, JOINTS)).then_some(end)
}

/// The groups of digits from `from` on, as far as they can be one number.
fn parts(c: &[char], from: usize) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    let mut k = from;
    while let Some((start, sign)) = after_gap(c, k) {
        if parts.is_empty() && sign {
            break;
        }
        let whole = number::group(c, start).filter(|g| !g.cut);
        match whole.or_else(|| number::before_word(c, start)) {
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
    // Without groups, `+` and a few digits are a count or a sum.
    let shortest = if parts.len() == 1 { 10 } else { SHORTEST };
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
            let id = c.get(end) == Some(&'-') && c.get(end + 1).is_some_and(|c| c.is_alphabetic());
            let order = parts[1..=n]
                .iter()
                .all(|p| p.sign && p.group.digits.len() == code.len());
            return (total <= 15 && !id && !order).then_some(n + 1);
        }
    }
    None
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
            let shape = matches!(first.len(), 3..=5) || twos;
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
    use super::super::testing::spaced;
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
            (&["+1", "_415-555-0105"], "+1 _415-555-0105"),
            (&["+", "I", "_415-555-0169"], "+ I _415-555-0169"),
            // Its end was lost.
            (&["+44", "20", "7946"], "+44 20 7946"),
            // The next word is stuck to it.
            (&["phone=(202)", "555-0163code=ok"], "(202) 555-0163"),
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
        ] {
            assert!(phones(words).is_empty(), "{words:?}");
        }
    }
}

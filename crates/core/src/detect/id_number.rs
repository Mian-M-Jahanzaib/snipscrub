//! Numbers that stand for one person and have a shape of their own
//! (docs/decisions/0043): the Social Security number of the US
//! (`219-09-9999`), Pakistan's CNIC (`35202-1234567-1`) and Brazil's CPF
//! (`123.456.789-09`). After their name, they count without the signs, too.

use super::number::{self, digit};
use super::{Match, Text};

const RULE: &str = "id-number";

struct Shape {
    /// `0` is any digit.
    written: &'static str,
    /// What it's called, as far as people do.
    names: &'static [&'static str],
    valid: fn(&[u32]) -> bool,
}

const SHAPES: &[Shape] = &[
    Shape {
        written: "000-00-0000",
        names: &["ssn"],
        // Nobody has a part that's all zeros, or one that starts with 666 or 9.
        valid: |d| {
            let zeros = [&d[..3], &d[3..5], &d[5..]]
                .into_iter()
                .any(|part| part.iter().all(|d| *d == 0));
            !zeros && d[0] != 9 && d[..3] != [6, 6, 6]
        },
    },
    Shape {
        written: "00000-0000000-0",
        names: &["cnic", "nicop"],
        valid: |d| d[0] != 0,
    },
    Shape {
        written: "000.000.000-00",
        names: &["cpf"],
        valid: |d| {
            // Each of the last two adds up the ones before it.
            let check = |n: usize| {
                let sum: u32 = (2..).zip(d[..n].iter().rev()).map(|(by, d)| by * d).sum();
                sum * 10 % 11 % 10 == d[n]
            };
            check(9) && check(10) && d.iter().any(|it| *it != d[0])
        },
    },
];

pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let mut found = Vec::new();
    let mut at = 0;
    while at < c.len() {
        let end = SHAPES.iter().find_map(|shape| end(c, at, shape));
        found.extend(end.map(|end| Match {
            rule: RULE,
            chars: at..end,
        }));
        at = end.unwrap_or(at + 1);
    }
    found
}

/// Where a number of this shape starting at `at` ends, if one does.
fn end(c: &[char], at: usize, shape: &Shape) -> Option<usize> {
    let signs = &['-', '.', '/'];
    if !number::starts(c, at, signs) {
        return None;
    }
    let read = |written: &mut dyn Iterator<Item = char>| {
        let mut digits = Vec::new();
        let mut k = at;
        for sign in written {
            let read = *c.get(k)?;
            match sign {
                '0' => digits.push(digit(read)?),
                _ if sign != read => return None,
                _ => {}
            }
            k += 1;
        }
        Some((digits, k))
    };
    let named = || {
        let words = number::words_before(c, at, 3);
        words
            .iter()
            .any(|word| shape.names.contains(&word.as_str()))
    };
    let whole = read(&mut shape.written.chars());
    let digits_only = || read(&mut shape.written.chars().filter(|c| *c == '0')).filter(|_| named());
    let (digits, end) = whole.or_else(digits_only)?;
    let sure = c[at..end].iter().filter(|c| c.is_ascii_digit()).count();
    let goes_on = number::goes_on(c, end, signs) || c.get(end).is_some_and(|c| c.is_alphanumeric());
    (2 * sure >= digits.len() && !goes_on && (shape.valid)(&digits)).then_some(end)
}

#[cfg(test)]
mod tests {
    use super::super::testing::spaced;
    use super::*;

    fn numbers(line: &str) -> Vec<String> {
        let words: Vec<&str> = line.split(' ').collect();
        let line = spaced(&words);
        let text = Text::new(&[&line]);
        let found = find(&text).into_iter();
        found.map(|found| text.string(found.chars)).collect()
    }

    /// Examples from the authorities' own pages, and made-up ones.
    #[test]
    fn finds_numbers_by_their_shape() {
        for (line, number) in [
            ("SSN 219-09-9999, born in May", "219-09-9999"),
            ("Dana (219-O9-9999)", "219-O9-9999"),
            ("CNIC: 35202-1234567-1", "35202-1234567-1"),
            ("CNIC No. 3520212345671", "3520212345671"),
            ("ssn 219099999", "219099999"),
            ("CPF 123.456.789-09", "123.456.789-09"),
        ] {
            assert_eq!(numbers(line), [number], "{line}");
        }
    }

    #[test]
    fn leaves_what_only_looks_like_one() {
        for line in [
            "000-12-3456",
            "666-12-3456 and 912-34-5678",
            "1219-09-9999",
            "219-09-99991",
            "219-09-9999-1",
            "123.456.789-10",
            "111.111.111-11",
            "order 219099999",
            "call 555-019-9999",
            "2026-01-04",
            "",
        ] {
            assert_eq!(numbers(line), Vec::<String>::new(), "{line}");
        }
    }
}

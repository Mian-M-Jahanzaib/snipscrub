//! Bank account numbers (IBAN, ISO 13616): two letters for the country, two
//! check digits, and as many letters and digits as that country's accounts
//! have. The whole adds up, which hardly anything else that starts like this
//! does (docs/decisions/0042). One misread digit is enough to spoil that, so it
//! doesn't have to add up after a word like `IBAN`, or if it's written the way
//! only these numbers are: `DE89 3704 0044 0532 0130 00`.

use super::number::{self, digit, space};
use super::{Match, SOFT, Text};

const RULE: &str = "bank-account";
/// Words before one, up to `NEAR` words away: `IBAN for the rent: ...`.
const WORDS: &[&str] = &[
    "iban", "account", "acct", "bank", "compte", "conto", "cuenta", "hesap", "konto", "rekening",
];
const NEAR: usize = 4;
/// How long the numbers of each country are.
const LENGTHS: &[(usize, &str)] = &[
    (15, "NO"),
    (16, "BE"),
    (18, "DK FI FK FO GL NL SD"),
    (19, "MK SI"),
    (20, "AT BA EE KZ LT LU MN XK"),
    (21, "CH HR LI LV"),
    (22, "BG BH CR DE GB GE IE ME RS VA"),
    (23, "AE GI IL IQ OM SO TL"),
    (24, "AD CZ ES MD PK RO SA SE SK TN VG"),
    (25, "LY PT ST"),
    (26, "IS TR"),
    (27, "BI DJ FR GR IT MC MR SM"),
    (28, "AL AZ BY CY DO GT HN HU LB NI PL SV"),
    (29, "BR EG PS QA UA"),
    (30, "JO KW MU YE"),
    (31, "MT SC"),
    (32, "LC"),
    (33, "RU"),
];

pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let mut found: Vec<Match> = Vec::new();
    for at in 0..c.len() {
        let known = found.last().is_some_and(|last| at < last.chars.end);
        found.extend(end(c, at).filter(|_| !known).map(|end| Match {
            rule: RULE,
            chars: at..end,
        }));
    }
    found
}

/// Whether there's something like a number, maybe a misread one: a country, its
/// check digits, and then half as many digits as that country's numbers have
/// characters.
pub(super) fn looks_like_one(c: &[char]) -> bool {
    (0..c.len()).any(|at| {
        let starts = at == 0 || !c[at - 1].is_alphanumeric();
        let Some(length) = c.get(at..at + 2).filter(|_| starts).and_then(length) else {
            return false;
        };
        let capital = c[at..at + 2].iter().all(char::is_ascii_uppercase);
        let rest = &c[at + 2..c.len().min(at + length * 3 / 2)];
        let checked = rest.len() > 2 && rest[..2].iter().all(|c| digit(*c).is_some());
        capital && checked && 2 * rest.iter().filter(|c| c.is_ascii_digit()).count() >= length
    })
}

/// Where a number starting at `at` ends, if one does.
fn end(c: &[char], at: usize) -> Option<usize> {
    // Part of a longer number, such as `bad47ff1-3d80-47df-89d0-...`
    let before = c[..at].iter().rfind(|c| **c != '-');
    if before.is_some_and(|c| c.is_alphanumeric()) {
        return None;
    }
    let length = length(c.get(at..at + 2)?)?;
    let mut number = Vec::with_capacity(length);
    // How many characters come before each space or dash.
    let mut breaks = Vec::new();
    let mut k = at;
    while number.len() < length {
        if space(c, k) || c.get(k) == Some(&'-') {
            // The OCR puts soft spaces where there may be nothing.
            breaks.extend((c[k] != SOFT).then_some(number.len()));
            k += 1;
        }
        // A zero with a dot in it may come back as `@`.
        number.push(
            *c.get(k)
                .filter(|c| c.is_ascii_alphanumeric() || **c == '@')?,
        );
        k += 1;
    }
    let digits = number.iter().filter(|c| c.is_ascii_digit()).count();
    let after = k + usize::from(c.get(k) == Some(&'-'));
    if c.get(after).is_some_and(|c| c.is_alphanumeric()) || 2 * digits < length {
        return None;
    }
    // Most people break it into fours. Some banks do it in other places, but
    // after the first four or eight, and then the rest are digits.
    let fours = breaks.iter().all(|at| at % 4 == 0);
    let letters = number.iter().rposition(|c| digit(*c).is_none());
    if !fours && (!matches!(breaks[0], 4 | 8) || letters >= Some(8)) {
        return None;
    }
    // The OCR takes some digits for letters, and some of the bank's letters,
    // which are the first four after the check digits, for digits.
    let read = |bank: bool, digits: usize| -> Vec<char> {
        let read = |(k, &c): (usize, &char)| match digit(c) {
            Some(digit) if matches!(k, 2 | 3) || k >= digits => char::from_digit(digit, 10),
            _ if bank && matches!(k, 4..8) => Some(letter(c)),
            _ => Some(c),
        };
        number.iter().enumerate().filter_map(read).collect()
    };
    let ways = [(false, length), (false, 4), (false, 8), (true, 8)];
    let adds_up = ways
        .into_iter()
        .any(|(bank, digits)| adds_up(&read(bank, digits)));
    let capital = number[..2].iter().all(char::is_ascii_uppercase);
    let checked = number[2..4].iter().all(|c| digit(*c).is_some());
    let in_fours = fours && breaks.len() == (length - 1) / 4 && letters < Some(8);
    let words = number::words_before(c, at, NEAR);
    let named = fours && words.iter().any(|word| WORDS.contains(&word.as_str()));
    let sure = capital && (adds_up || in_fours) || named;
    (checked && sure).then_some(k)
}

/// The letter that a digit may be.
fn letter(c: char) -> char {
    match c {
        '0' => 'O',
        '1' => 'I',
        '2' => 'Z',
        '5' => 'S',
        '6' => 'G',
        '8' => 'B',
        _ => c,
    }
}

/// How long the numbers of this country are, if it has any.
fn length(country: &[char]) -> Option<usize> {
    let country: String = country.iter().map(char::to_ascii_uppercase).collect();
    let has = |countries: &str| countries.split(' ').any(|it| it == country);
    let mut lengths = LENGTHS.iter();
    lengths.find(|(_, countries)| has(countries)).map(|it| it.0)
}

/// Whether the rest is one when it's divided by 97, with its first four at the
/// end and its letters as 10 to 35.
fn adds_up(number: &[char]) -> bool {
    let (first, others) = number.split_at(4);
    let values = others.iter().chain(first).filter_map(|c| c.to_digit(36));
    values.fold(0, |rest, value| {
        (rest * if value > 9 { 100 } else { 10 } + value) % 97
    }) == 1
}

#[cfg(test)]
mod tests {
    use super::super::testing::{glued, spaced};
    use super::*;

    fn numbers(line: &str) -> Vec<String> {
        let words: Vec<&str> = line.split(' ').collect();
        let line = spaced(&words);
        let text = Text::new(&[&line]);
        let found = find(&text).into_iter();
        found.map(|found| text.string(found.chars)).collect()
    }

    /// The examples in the list of all countries' numbers
    const EXAMPLES: &[&str] = &[
        "NO93 8601 1117 947",
        "NL91 ABNA 0417 1643 00",
        "DE89 3704 0044 0532 0130 00",
        "GB29 NWBK 6016 1331 9268 19",
        "AE07 0331 2345 6789 0123 456",
        "PK36 SCBL 0000 0011 2345 6702",
        "SA03 8000 0000 6080 1016 7519",
        "TR33 0006 1005 1978 6457 8413 26",
        "FR14 2004 1010 0505 0001 3M02 606",
        "MT84 MALT 0110 0001 2345 MTLC AST0 01S",
    ];

    #[test]
    fn finds_numbers_however_they_are_written() {
        for example in EXAMPLES {
            let whole = example.replace(' ', "");
            for written in [*example, &whole, &example.replace(' ', "-")] {
                assert_eq!(numbers(written), [written], "{written}");
                let line = format!("please pay to {written}, thanks");
                assert_eq!(numbers(&line), [written], "{line}");
            }
        }
        let small = "pk36scbl0000001123456702";
        assert_eq!(numbers(&format!("my iban is {small}")), [small]);
        // Each bank has its own way.
        for line in ["GB29 NWBK 601613 31926819", "DE89 370 400 44 0532013000"] {
            assert_eq!(numbers(line), [line]);
        }
    }

    #[test]
    fn misread_letters_do_not_hide_it() {
        for line in [
            "DE8937O4OO44O532O13OOO",
            "DE893704@04405320130@0",
            "PK365CBLOOOO0011234567O2",
            "GB29 NWBK 6O1613 31926B19",
            // Any digit may be wrong if the word is there, or all the spaces.
            "iban for the rent PK36SCBI0000001123456702",
            "account DE89370400440532013006",
            "FR85 9585 6299 2386 7937 3761 862",
        ] {
            assert_eq!(numbers(line).len(), 1, "{line}");
        }
        // Windows OCR splits long numbers at narrow letters.
        let line = glued(&["DE89370400440", "53201", "3000"]);
        assert_eq!(find(&Text::new(&[&line])).len(), 1);
    }

    #[test]
    fn misread_ones_are_read_again() {
        let like = |line: &str| looks_like_one(&line.chars().collect::<Vec<_>>());
        assert!(like("Account GB34 XPLJR 7686 1343 9976 34"));
        assert!(like("FR4S 6O34 0958 5B57 36Z3 2347 735"));
        assert!(!like("DE has 22 characters, and PK 24"));
        assert!(!like("build DE12 of 2026-01-04"));
    }

    #[test]
    fn leaves_what_only_looks_like_one() {
        for line in [
            "DE89370400440532013006",
            "DE89 370400440532013006",
            "MT84 MALT 0110 0001 2345 MTLC AST0 01T",
            // Masked, or too long
            "IBAN DE89 **** **** **** 0130 00",
            "DE89 3704 0044 0532 0130 0012",
            "order DE2026010100000000000001",
            "IBAN and BIC are on the invoice from december",
            "the IBAN has 22 characters in DE and 24 in PK",
            "commit de89a704c0044f0532b0130d0",
            // These add up.
            "pk36scbl0000001123456702",
            "bad47ff1-3d80-47df-89d0-7b4d087d7c30",
            "F99DA6E5-ACD3-4FF8-BE30-E3A19C66FC88",
            "NL10 1322B NL11 1322C",
            "SA 11730 11739 NU 1173A 1173B",
            "decd811 apply 4294967297",
            "",
        ] {
            assert_eq!(numbers(line), Vec::<String>::new(), "{line}");
        }
    }
}

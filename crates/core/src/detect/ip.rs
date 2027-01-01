//! IP addresses. A version number can have the same shape (`5.12.4.169`), so
//! what's around the numbers decides: version numbers rarely start with 10
//! or more, and addresses that start lower need a sign that they are one.
//! Addresses that say nothing about anyone stay: this PC's own
//! (`127.0.0.1`), `0.0.0.0` and netmasks.

use super::number::{self, Group};
use super::{Match, SOFT, Text};

pub(super) const RULE: &str = "ip-address";
/// An address may start with a number read as letters if at least this many
/// of its digits were read as digits.
const SURE_DIGITS: usize = 6;
/// Words right before a version number, or one of a section in a document...
const VERSION_WORDS: &[&str] = &[
    "version", "ver", "v", "release", "build", "pack", "update", "firmware", "driver", "section",
];
/// ...and right before an address.
const ADDRESS_WORDS: &[&str] = &[
    "ip", "ips", "ipv4", "addr", "address", "host", "server", "gateway", "dns", "peer", "client",
    "remote", "from", "via", "inet", "ping", "pinging", "ssh",
];

pub(super) fn find(text: &Text) -> Vec<Match> {
    let c = &text.chars;
    let mut found = Vec::new();
    let mut at = 0;
    while at < c.len() {
        match v4(c, at).or_else(|| lost_dots(c, at)).or_else(|| v6(c, at)) {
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

/// Whether `header` says addresses are under it: `IP`, `Last IP`,
/// `IP address`.
pub(super) fn is_name(header: &[char]) -> bool {
    let words = number::words_before(header, header.len(), 2);
    words
        .iter()
        .any(|word| matches!(word.as_str(), "ip" | "ips" | "ipv4"))
}

/// Whether `value`, under such a header or among addresses, can be one: four
/// numbers, or what the OCR left of them.
pub(super) fn could_be(value: &str) -> bool {
    let c: Vec<char> = value.chars().collect();
    let digits = c.iter().filter(|c| c.is_ascii_digit()).count();
    let letters = c.iter().filter(|c| c.is_alphabetic()).count();
    let signs = |c: &char| c.is_alphanumeric() || " .,_:/@".contains(*c);
    let first = number::group(&c, 0).and_then(|group| self::value(&group.digits));
    digits >= 4 && 2 * letters <= digits && c.iter().all(signs) && !first.is_some_and(for_nobody)
}

/// Whether an address that starts with `first` says nothing about anyone:
/// this PC's own, `0.0.0.0` and netmasks. `283` and `293` are 203 misread (see
/// `value`).
fn for_nobody(first: u32) -> bool {
    matches!(first, 0 | 127 | 224..) && !matches!(first, 260..=269 | 280..=299)
}

/// Where an IPv4 address starting at `at` ends, if one does.
fn v4(c: &[char], at: usize) -> Option<usize> {
    let mut groups = vec![octet(c, at).or_else(|| ten(c, at))?];
    while groups.len() < 4 {
        let next = after_dot(c, last(&groups).chars.end)?;
        groups.push(octet(c, next).or_else(|| number::letters(c, next))?);
    }
    let mut octets = [0; 4];
    for (octet, group) in octets.iter_mut().zip(&groups) {
        *octet = value(&group.digits)?;
    }
    let end = last(&groups).chars.end;
    let sure: usize = groups.iter().map(|g| g.sure).sum();
    let digits: usize = groups.iter().map(|g| g.digits.len()).sum();
    let first_sure = groups[0].sure > 0 || sure >= SURE_DIGITS;
    if !first_sure || 2 * sure < digits || number::goes_on(c, end, &['.']) {
        return None;
    }
    // The dots, or what was read for them. Spaces around them could be from
    // a list, `10. 12. 14. 16`, unless a number is too long for one.
    let between = |want: char| {
        groups
            .windows(2)
            .any(|g| c[between(&g[0], &g[1])].contains(&want))
    };
    if !between('.') || (between(' ') && octets.iter().all(|&o| o < 100)) {
        return None;
    }

    let [first, rest @ ..] = octets;
    if for_nobody(first) || rest == [0, 0, 0] {
        return None;
    }
    let word = number::words_before(c, at, 1).pop().unwrap_or_default();
    let address_word = ADDRESS_WORDS.contains(&word.as_str());
    // Letters right before or after it make it part of a version, such as
    // `jdk17.0.2.8`, unless the OCR lost a space, as in `from203.0.113.9`:
    // versions don't start with a number that long.
    let in_word = at > 0 && c[at - 1].is_alphabetic();
    let suffix = c.get(end) == Some(&'-') && c.get(end + 1).is_some_and(|c| c.is_alphabetic());
    if !in_word && !number::starts(c, at, &['.']) {
        return None;
    }
    if (in_word || suffix || last(&groups).cut) && first < 100 && !address_word {
        return None;
    }
    let is_address = if first < 10 {
        address_word || host_sign(c, at, end)
    } else {
        !VERSION_WORDS.contains(&word.as_str())
    };
    is_address.then_some(end)
}

/// The digits of one of an address's four numbers. In narrow fonts the OCR
/// may split them between two ones: `172.22.1 10.240`.
fn octet(c: &[char], at: usize) -> Option<Group> {
    let mut octet = number::group(c, at)?;
    let rest = (c.get(octet.chars.end) == Some(&SOFT))
        .then(|| number::group(c, octet.chars.end + 1))
        .flatten()
        .filter(|rest| octet.digits.len() + rest.digits.len() <= 3);
    if let Some(rest) = rest {
        octet.chars.end = rest.chars.end;
        octet.digits.extend(rest.digits);
        octet.sure += rest.sure;
        octet.cut = rest.cut;
    }
    Some(octet)
}

/// 10 read as two letters, as in `HOST-IO.2.54.192` or `-h Ie.59.69.247`.
fn ten(c: &[char], at: usize) -> Option<Group> {
    matches!(c.get(at..at + 2), Some(['I' | 'l', 'O' | 'o' | 'e'])).then(|| Group {
        chars: at..at + 2,
        digits: vec![1, 0],
        sure: 0,
        cut: false,
    })
}

fn last(groups: &[Group]) -> &Group {
    &groups[groups.len() - 1]
}

/// What's between two groups of digits.
fn between(a: &Group, b: &Group) -> std::ops::Range<usize> {
    a.chars.end..b.chars.start
}

/// Where the number after the dot at `k` starts. The OCR may put a space on
/// either side of a dot, or read it as `_`.
fn after_dot(c: &[char], k: usize) -> Option<usize> {
    let skip = |k: usize| k + usize::from(number::space(c, k));
    let dot = skip(k);
    matches!(c.get(dot), Some('.' | '_')).then(|| skip(dot + 1))
}

/// The number an address may have in one of its four places. Up to 299, as
/// a slashed zero is also read as `6`, `8` or `9`: `2.283` for `2.203`.
fn value(digits: &[u32]) -> Option<u32> {
    if !matches!(digits, [_] | [1..=9, _] | [1..=9, _, _]) {
        return None;
    }
    let value = digits.iter().fold(0, |v, d| v * 10 + d);
    (value < 300).then_some(value)
}

/// Whether a user or `//` before it, or a port or a prefix length after it,
/// shows that the number in `at..end` is an address.
fn host_sign(c: &[char], at: usize, end: usize) -> bool {
    let before = &c[..at];
    let digits = c.iter().skip(end + 1).take_while(|c| c.is_ascii_digit());
    before.ends_with(&['@'])
        || before.ends_with(&['/', '/'])
        || match c.get(end) {
            Some(':') => digits.count() >= 2,
            Some('/') => matches!(digits.count(), 1..=2),
            _ => false,
        }
}

/// Where an address starting at `at` ends, if the OCR lost one or two of its
/// dots, as it does in small fonts: `192168.4.17`, `10.6776.108`. Only the
/// ranges of private networks, as other numbers rarely start so, and
/// addresses with one dot lost that start with three digits, which versions
/// don't: `203.0.113202`, `192.02.129`.
fn lost_dots(c: &[char], at: usize) -> Option<usize> {
    if !number::starts(c, at, &['.']) {
        return None;
    }
    let mut groups = vec![number::group(c, at)?];
    while let Some(group) = after_dot(c, last(&groups).chars.end)
        .filter(|_| groups.len() < 4)
        .and_then(|next| number::group(c, next))
    {
        groups.push(group);
    }
    let digits: Vec<u32> = groups.iter().flat_map(|g| g.digits.clone()).collect();
    // No number of an address starts with a 0 and goes on.
    let zero = |g: &Group| g.digits.len() > 1 && g.digits[0] == 0 && g.digits[1] != 0;
    let zero = groups.iter().any(zero);
    let long = zero || groups.iter().any(|g| g.digits.len() > 3);
    // `10.12.2026` is a date.
    let year = matches!(last(&groups).digits[..], [1, 9, _, _] | [2, 0, _, _]);
    if !matches!(groups.len(), 2 | 3)
        || !long
        || (groups.len() == 3 && year)
        || last(&groups).cut
        || !matches!(digits.len(), 8..=12)
    {
        return None;
    }
    // Four digits after the last dot are a version's: `Chrome 131.0.6778`.
    let public = groups.len() == 3
        && groups[0].digits.len() == 3
        && groups[0].sure == 3
        && (groups[1..].iter().any(|g| g.digits.len() > 4) || zero);
    // Where the dots that were read are, as a count of digits before each.
    let read: Vec<usize> = groups
        .iter()
        .scan(0, |n, g| {
            *n += g.digits.len();
            Some(*n)
        })
        .take(groups.len() - 1)
        .collect();
    let in_use = |dots: [usize; 3]| {
        let [i, j, k] = dots;
        let octets = [&digits[..i], &digits[i..j], &digits[j..k], &digits[k..]].map(value);
        octets.iter().all(Option::is_some)
            && match (octets[0], octets[1]) {
                // `10.0.26100` is a version of Windows.
                (Some(10), Some(second)) => groups.len() == 3 && second != 0,
                (Some(172), Some(16..=31)) | (Some(192), Some(168)) => true,
                (Some(100..=223), _) => public,
                _ => false,
            }
    };
    let n = digits.len();
    let found = (1..n).any(|i| {
        (i + 1..n).any(|j| {
            (j + 1..n).any(|k| read.iter().all(|dot| [i, j, k].contains(dot)) && in_use([i, j, k]))
        })
    });
    found.then(|| last(&groups).chars.end)
}

/// Where an IPv6 address starting at `at` ends, if one does: groups of up
/// to four hex digits with colons between them, eight in all unless a `::`
/// stands for the zeros left out. It has to start like an address in use
/// (`2...`, `3...`, `fe80`, `fd..`), as `a::b` is also how code writes names.
fn v6(c: &[char], at: usize) -> Option<usize> {
    if !number::starts(c, at, &[':']) || (at > 0 && c[at - 1] == ':') {
        return None;
    }
    let hex_from = |k: usize| -> String { c[k..].iter().map_while(|&c| hex(c)).collect() };
    let first = hex_from(at);
    let in_use = match first.as_bytes() {
        [b'2' | b'3', _, _, _] | [b'f', b'c' | b'd', _, _] => true,
        [b'f', b'e', third, _] => matches!(third, b'8' | b'9' | b'a' | b'b'),
        _ => false,
    };
    if !in_use {
        return None;
    }
    let (mut groups, mut skipped, mut k) = (1, 0, at + 4);
    while c.get(k) == Some(&':') {
        // The OCR may put spaces after the colons: `fe80: : 8a0: 2f80`.
        let skip = |k: usize| k + usize::from(number::space(c, k));
        let second = skip(k + 1);
        let double = c.get(second) == Some(&':');
        let next = if double { skip(second + 1) } else { second };
        let len = hex_from(next).len();
        // Or read the `%` as digits, in `fe80::1ff:fe23:4567:890a%12`.
        let zone = groups == 4 && skipped == 1 && first.starts_with("fe8") && len <= 8;
        if len == 0 || (len > 4 && !zone) {
            break;
        }
        skipped += usize::from(double);
        groups += 1;
        k = next + len;
    }
    let whole = match skipped {
        0 => groups == 8,
        1 => groups < 8,
        _ => false,
    };
    let ends = !c.get(k).is_some_and(|&c| c.is_alphanumeric() || c == ':');
    (whole && ends).then_some(k)
}

/// The hex digit `c` is or is mistaken for, lower-cased.
fn hex(c: char) -> Option<char> {
    match c {
        'o' | 'O' => Some('0'),
        'l' | 'I' | 'i' | '|' => Some('1'),
        'S' | 's' => Some('5'),
        _ => c.is_ascii_hexdigit().then(|| c.to_ascii_lowercase()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{glued, spaced};
    use super::*;
    use crate::Line;

    fn addresses(words: &[&str]) -> Vec<String> {
        addresses_in(&spaced(words))
    }

    fn addresses_in(line: &Line) -> Vec<String> {
        let text = Text::new(&[line]);
        find(&text)
            .into_iter()
            .map(|m| text.string(m.chars))
            .collect()
    }

    #[test]
    fn finds_addresses_in_text() {
        for (words, address) in [
            (&["ip=192.0.2.144"][..], "192.0.2.144"),
            (&["inet", "172.21.101.178/20", "scope"], "172.21.101.178"),
            (&["admin@203.0.113.83's", "password:"], "203.0.113.83"),
            (&["http://10.4.0.7:8080/login"], "10.4.0.7"),
            (&["Gateway:", "198.51.100.86.", "User"], "198.51.100.86"),
            (&["(203.0.113.201)"], "203.0.113.201"),
            (&["10.106.78.228"], "10.106.78.228"),
            (
                &["fe80:", ":1ff:fe23:4567:890a%12"],
                "fe80: :1ff:fe23:4567:890a",
            ),
            (
                &["fe80:", ":", "1ff:", "fe23:", "4567:", "890a9612"],
                "fe80: : 1ff: fe23: 4567: 890a9612",
            ),
        ] {
            assert_eq!(addresses(words), vec![address], "{words:?}");
        }
        assert_eq!(
            addresses(&["198.51.100.4,10.0.0.12-10.0.0.20"]),
            vec!["198.51.100.4", "10.0.0.12", "10.0.0.20"]
        );
    }

    #[test]
    fn finds_addresses_the_ocr_misread() {
        for (words, read) in [
            // Zeros read as letters and signs.
            (&["192.e.2.213"][..], "192.e.2.213"),
            (&["198.51.1@@.122"], "198.51.1@@.122"),
            (&["192.168.9.6@"], "192.168.9.6@"),
            (&["17.29.207.20S"], "17.29.207.20S"),
            // And as 6 or 8, past what an address can hold.
            (&["192.0.2.283"], "192.0.2.283"),
            // A dot read as `_`, spaces around dots, no space before.
            (&["10_106.78.228"], "10_106.78.228"),
            (&["10.", "73.", "132", ".", "251"], "10. 73. 132 . 251"),
            (&["2026-08-26", "from203.0.113.90"], "203.0.113.90"),
            (&["2026-08-26", "from10.109.124.51"], "10.109.124.51"),
            // Dots lost, in ranges only private networks use.
            (&["192168.207247"], "192168.207247"),
            (&["192.168.127167"], "192.168.127167"),
            (&["10.6776.108"], "10.6776.108"),
            (&["17229.207.20S"], "17229.207.20S"),
            // And one lost dot in any other that starts with three digits.
            (&["203.0.113202"], "203.0.113202"),
            (&["192.02.129"], "192.02.129"),
            // A whole number read as letters.
            (&["from", "198.51.", "lee.", "77"], "198.51. lee. 77"),
            (&["2e3.a.113.59"], "2e3.a.113.59"),
            (&["-h", "Ie", ".59.69.2U7", "-u"], "Ie .59.69.2U7"),
            (&["from", "283.8.113.194"], "283.8.113.194"),
            (&["from", "293.e.113.125"], "293.e.113.125"),
        ] {
            assert_eq!(addresses(words), vec![read], "{words:?}");
        }
        // The first number as letters, and the `=` as a dash.
        let line = glued(&["DB-HOST-IO", ".", "2", ".54.192"]);
        assert_eq!(addresses_in(&line), vec!["IO.2.54.192"]);
        assert_eq!(addresses(&["socket.io.4.7.2"]), Vec::<String>::new());
        // Windows OCR splits at the dots.
        let line = glued(&["IP=192", ".", "0.2", ".", "208"]);
        assert_eq!(addresses_in(&line), vec!["192.0.2.208"]);
        // And in narrow fonts, between two ones.
        let line = glued(&["172.22.1", "10.240"]);
        assert_eq!(addresses_in(&line), vec!["172.22.110.240"]);
    }

    #[test]
    fn versions_stay_unless_something_says_address() {
        for words in [
            &["APP_VERSION=5.5.0.64"][..],
            &["release", "6.7.28.248"],
            &["\"9.13.0.126\""],
            &["Version", "12.4.1.30"],
            &["v10.4.2.1"],
            &["jdk17.0.2.8"],
            &["15.2.0.1-beta"],
            &["Chrome/126.0.0.0"],
            &["10.0.26100.1362"],
            &["10.0.26100"],
            &["1.10.20.30.40"],
        ] {
            assert!(addresses(words).is_empty(), "{words:?}");
        }
        for (words, address) in [
            (&["from", "5.9.12.7"][..], "5.9.12.7"),
            (&["client_ip:", "3.15.22.108"], "3.15.22.108"),
            (&["root@5.9.12.7"], "5.9.12.7"),
            (&["8.20.4.7:443"], "8.20.4.7"),
        ] {
            assert_eq!(addresses(words), vec![address], "{words:?}");
        }
    }

    #[test]
    fn leaves_what_says_nothing_or_isnt_one() {
        for words in [
            &["127.0.0.1:3000"][..],
            &["HOST=0.0.0.0"],
            &["255.255.255.0"],
            &["10.0.0.0/8"],
            // Dates, amounts, lists.
            &["10.12.2026"],
            &["10.500.000"],
            &["1,229.92"],
            &["10.", "12.", "14.", "16"],
            &["e.g.", "1.2", "or", "3.4"],
            &["10_20_30_40"],
            // Versions and sections with a number of four digits or more.
            &["Chrome", "131.0.6778"],
            &["10.0.26100"],
            &["see", "section", "11.3.2.5"],
            // Two numbers that the OCR stuck together
            &["+442079460142192.0.2.7"],
        ] {
            assert!(addresses(words).is_empty(), "{words:?}");
        }
    }

    #[test]
    fn finds_ipv6_addresses() {
        for (words, address) in [
            (
                &["fe80::1c2b:3d4e:5f60:7182%12"][..],
                "fe80::1c2b:3d4e:5f60:7182",
            ),
            (
                &["inet6", "2001:db8:85a3::8a2e:370:7334/64"],
                "2001:db8:85a3::8a2e:370:7334",
            ),
            (&["[2001:db8:0:1:1:1:1:1]:443"], "2001:db8:0:1:1:1:1:1"),
            (&["fd00::l"], "fd00::l"),
        ] {
            assert_eq!(addresses(words), vec![address], "{words:?}");
        }
        for words in [
            &["::1"][..],
            &["std::fs::read"],
            &["face::add"],
            &["2026:12:31"],
            &["00:1a:2b:3c:4d:5e"],
            &["2001:db8:1:2"],
        ] {
            assert!(addresses(words).is_empty(), "{words:?}");
        }
    }
}

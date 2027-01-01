//! Look-alike cleanup. OCR sometimes returns a character that only looks
//! like the one on screen, such as `—` or `¯` for `-`, or `Ø` for `0`.
//! Rules see the character that was meant (docs/decisions/0008).
//!
//! On a Windows in another language, letters and signs of that language's
//! script stand for Latin ones too (docs/decisions/0040).
//!
//! Every character maps to exactly one, so positions in the cleaned text
//! still point at the same characters in the OCR's words.

use super::SOFT;

/// The character `c` most likely stands for. Letters lose their accents and
/// a few signs become letters, so a misread character inside a key or an
/// email doesn't cut it in two.
pub fn clean(c: char) -> char {
    match c {
        // Dashes, the minus sign, and the macron Windows OCR reads for `-`.
        '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{00AF}' => '-',
        'Ø' | 'ø' => '0',
        '±' => '+',
        '‘' | '’' | '‚' | '‛' | '′' => '\'',
        '“' | '”' | '„' | '‟' | '″' => '"',
        '…' => '.',
        // Signs read in place of a letter in code fonts.
        'ß' => 'B',
        '€' => 'e',
        'À'..='Å' => 'A',
        'Ç' => 'C',
        'È'..='Ë' => 'E',
        'Ì'..='Ï' => 'I',
        'Ñ' => 'N',
        'Ò'..='Ö' => 'O',
        'Ù'..='Ü' => 'U',
        'Ý' => 'Y',
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        'ý' | 'ÿ' => 'y',
        // Signs as wide as a Chinese character, and bullets.
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
        '。' => '.',
        '・' | 'ㆍ' => '•',
        _ => c,
    }
}

/// Puts Latin letters, digits and signs back into `text` where the OCR took
/// them for some of another script: `2Θ3.Θ.113.7` for `203.0.113.7`,
/// `ехатрlе.сот` for `example.com`, `555一0142` for `555-0142`. A word is only
/// changed if it's Latin from end to end then, so words in that script stay.
pub(super) fn latin(text: &mut [char]) {
    for k in 0..text.len() {
        let (before, after) = (near(text[..k].iter().rev()), near(text[k + 1..].iter()));
        text[k] = sign(text[k], before, after);
    }
    let of_word = |c: char| c.is_alphanumeric() || c == SOFT;
    for word in text.chunk_by_mut(|&a, &b| of_word(a) && of_word(b)) {
        let meant: Option<Vec<char>> = word.iter().map(|&c| twin(c)).collect();
        if let Some(meant) = meant {
            word.copy_from_slice(&meant);
        }
    }
}

/// The Latin letter or digit that looks like `c`, or `c` if there's none.
pub(super) fn latin_twin(c: char) -> char {
    twin(c).unwrap_or(c)
}

/// The first of `chars` that's no space, if at most one comes before it.
fn near<'a>(mut chars: impl Iterator<Item = &'a char>) -> char {
    let mut next = || chars.next().copied().unwrap_or(' ');
    match next() {
        ' ' | SOFT => next(),
        c => c,
    }
}

/// What `c` is between `before` and `after`: a sign, if it looks like one and
/// only a sign makes sense there.
fn sign(c: char, before: char, after: char) -> char {
    let latin = |c: char| c.is_ascii_alphanumeric();
    match c {
        // Chinese for one, and what makes a vowel long in Japanese
        '一' | 'ー' if latin(before) && latin(after) => '-',
        // Chinese for ten
        '十' if !before.is_alphanumeric() && after.is_ascii_digit() => '+',
        '·' if before.is_ascii_digit() && after.is_ascii_digit() => '.',
        _ => c,
    }
}

/// The Latin letter or digit that `c`, a Cyrillic or Greek letter, looks like
/// in the fonts of code and windows. `c` itself if it's Latin or a sign, and
/// `None` if it's any other letter. Cyrillic ones come first in each row.
fn twin(c: char) -> Option<char> {
    let twin = match c {
        'А' | 'Α' => 'A',
        'В' | 'в' | 'Β' => 'B',
        'С' => 'C',
        'Е' | 'Ε' => 'E',
        'Н' | 'Η' => 'H',
        'І' | 'Ι' => 'I',
        'Ј' => 'J',
        'К' | 'Κ' => 'K',
        'М' | 'м' | 'Μ' => 'M',
        'Ν' => 'N',
        'О' | 'Ο' => 'O',
        'Р' | 'Ρ' => 'P',
        'Ѕ' => 'S',
        'Т' | 'Τ' => 'T',
        'У' | 'Υ' => 'Y',
        'Х' | 'Χ' => 'X',
        'Ζ' => 'Z',
        'а' | 'α' => 'a',
        'Ь' | 'ь' => 'b',
        'с' | 'ς' => 'c',
        'е' | 'ε' => 'e',
        'і' | 'ι' | 'ί' => 'i',
        'ј' => 'j',
        'к' | 'κ' => 'k',
        'т' => 'm',
        'п' | 'η' => 'n',
        'о' | 'ο' => 'o',
        'р' | 'ρ' => 'p',
        'г' => 'r',
        'ѕ' => 's',
        'τ' => 't',
        'и' | 'υ' => 'u',
        'ν' => 'v',
        'х' | 'χ' => 'x',
        'у' | 'γ' => 'y',
        'Θ' | 'θ' => '0',
        'З' | 'з' => '3',
        'Ц' | 'ц' => '4',
        'б' => '6',
        _ if c.is_alphanumeric() && c > '\u{24F}' => return None,
        _ => c,
    };
    Some(twin)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cleaned(s: &str) -> String {
        s.chars().map(clean).collect()
    }

    #[test]
    fn misread_signs_become_what_was_meant() {
        assert_eq!(cleaned("granite—systems"), "granite-systems");
        assert_eq!(cleaned("4242¯4242–4242"), "4242-4242-4242");
        assert_eq!(cleaned("2Ø26"), "2026");
        assert_eq!(cleaned("“quoted” it’s"), "\"quoted\" it's");
    }

    #[test]
    fn accented_letters_lose_their_accents() {
        assert_eq!(cleaned("Zoë Müller-Ångström"), "Zoe Muller-Angstrom");
    }

    #[test]
    fn wide_signs_become_usual_ones() {
        assert_eq!(cleaned("密码：ａ１。（＋４４）"), "密码:a1.(+44)");
    }

    #[test]
    fn letters_of_other_scripts_become_what_was_meant() {
        let latin = |s: &str| {
            let mut text: Vec<char> = s.chars().collect();
            latin(&mut text);
            text.iter().collect::<String>()
        };
        for (read, meant) in [
            // Windows in Greek, and in Russian
            ("2Θ3.Θ.113.68", "203.0.113.68"),
            ("ΑΡΙ_ΚΕΥ=Θx7", "API_KEY=0x7"),
            ("293.е.113.17", "293.e.113.17"),
            ("dana@ехатрlе . сот", "dana@example . com"),
            ("the PIN is 6ц82", "the PIN is 6482"),
            // In Chinese, Japanese and Korean
            ("+1 一 303一555 ー 0154", "+1 - 303-555 - 0154"),
            ("172 · 27·197.27", "172 . 27.197.27"),
            ("(十44 20 7946 0573", "(+44 20 7946 0573"),
        ] {
            assert_eq!(latin(read), meant);
        }
        // Words in those languages stay.
        for text in [
            "пароль: hunter22",
            "κωδικός 1234",
            "第一次 · 一 dana",
            "スーパー 二十1",
        ] {
            assert_eq!(latin(text), text);
        }
    }

    #[test]
    fn plain_text_and_interface_signs_stay() {
        let text = "API_KEY=abc123 • 50% × 2 ÷ 4 © Æ";
        assert_eq!(cleaned(text), text);
    }
}

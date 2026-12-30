//! Look-alike cleanup. OCR sometimes returns a character that only looks
//! like the one on screen, such as `—` or `¯` for `-`, or `Ø` for `0`.
//! Rules see the character that was meant (docs/decisions/0008).
//!
//! Every character maps to exactly one, so positions in the cleaned text
//! still point at the same characters in the OCR's words.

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
        _ => c,
    }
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
    fn plain_text_and_interface_signs_stay() {
        let text = "API_KEY=abc123 • 50% × 2 ÷ 4 © Æ";
        assert_eq!(cleaned(text), text);
    }
}

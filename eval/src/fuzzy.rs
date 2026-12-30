//! Approximate text matching, used to score OCR output against labels.

/// Lowercases `s` and drops all whitespace, so OCR spacing doesn't count as an error.
pub fn normalize(s: &str) -> Vec<char> {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The closest match of `pattern` anywhere inside `text`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    /// Edits (insertions, deletions, substitutions) needed to turn the match into `pattern`.
    pub distance: usize,
    /// Start of the match in `text`, in chars.
    pub start: usize,
    /// End of the match in `text` (exclusive), in chars.
    pub end: usize,
}

impl Match {
    /// 1.0 for an exact match, falling toward 0.0 as edits pile up.
    pub fn similarity(&self, pattern_len: usize) -> f64 {
        if pattern_len == 0 {
            return 1.0;
        }
        1.0 - (self.distance.min(pattern_len) as f64 / pattern_len as f64)
    }
}

/// Finds the substring of `text` with the smallest edit distance to `pattern`
/// (approximate substring matching: the match may start and end anywhere).
pub fn best_match(pattern: &[char], text: &[char]) -> Match {
    let n = text.len();
    if pattern.is_empty() {
        return Match {
            distance: 0,
            start: 0,
            end: 0,
        };
    }

    // Row i holds, for each end position j, the cost of matching pattern[..i]
    // ending at text[..j], and where that match started. Row 0 is free anywhere.
    let mut prev_cost: Vec<usize> = vec![0; n + 1];
    let mut prev_start: Vec<usize> = (0..=n).collect();
    let mut cost = vec![0; n + 1];
    let mut start = vec![0; n + 1];

    for (i, &p) in pattern.iter().enumerate() {
        cost[0] = i + 1;
        start[0] = 0;
        for j in 1..=n {
            let substitute = prev_cost[j - 1] + usize::from(p != text[j - 1]);
            let skip_pattern_char = prev_cost[j] + 1;
            let skip_text_char = cost[j - 1] + 1;

            if substitute <= skip_pattern_char && substitute <= skip_text_char {
                cost[j] = substitute;
                start[j] = prev_start[j - 1];
            } else if skip_pattern_char <= skip_text_char {
                cost[j] = skip_pattern_char;
                start[j] = prev_start[j];
            } else {
                cost[j] = skip_text_char;
                start[j] = start[j - 1];
            }
        }
        std::mem::swap(&mut prev_cost, &mut cost);
        std::mem::swap(&mut prev_start, &mut start);
    }

    let (end, &distance) = prev_cost
        .iter()
        .enumerate()
        .min_by_key(|&(_, c)| *c)
        .expect("row has at least one cell");
    Match {
        distance,
        start: prev_start[end],
        end,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn exact_substring_costs_nothing() {
        let m = best_match(&chars("abc"), &chars("xxabcxx"));
        assert_eq!(
            m,
            Match {
                distance: 0,
                start: 2,
                end: 5
            }
        );
    }

    #[test]
    fn one_misread_char_costs_one() {
        // OCR reading a lowercase L as the digit 1.
        let m = best_match(&chars("hello@mail.com"), &chars("to: he1lo@mail.com ok"));
        assert_eq!(m.distance, 1);
        assert_eq!(m.similarity(14), 1.0 - 1.0 / 14.0);
    }

    #[test]
    fn missing_text_costs_the_whole_pattern() {
        assert_eq!(best_match(&chars("abc"), &[]).distance, 3);
    }

    #[test]
    fn empty_pattern_always_matches() {
        assert_eq!(best_match(&[], &chars("abc")).distance, 0);
    }

    #[test]
    fn normalize_drops_spaces_and_case() {
        assert_eq!(
            normalize("  Linus.Fontaine @ Mail.io "),
            chars("linus.fontaine@mail.io")
        );
    }
}

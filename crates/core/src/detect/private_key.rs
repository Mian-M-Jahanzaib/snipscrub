//! Private keys in PEM form, as key files and terminals show them: the lines
//! between `-----BEGIN ... PRIVATE KEY-----` and its END line. The body is
//! covered as one block, so a line the OCR missed in the middle, or the part
//! of a line it missed, is covered too. The BEGIN and END lines say nothing
//! secret.

use std::ops::Range;

use super::{Hit, SOFT, Text, Wraps};
use crate::Rect;

const RULE: &str = "private-key";
/// The dashes in front of `BEGIN`, which OCR often drops some of. Where the
/// key's lines start is this many characters left of `BEGIN`.
const DASHES: f32 = 5.0;
/// How far, in line heights, a body line may start from where the key's
/// lines start...
const ALIGN: f32 = 1.0;
/// ...and may sit below the line above it. Editors leave more than a letter's
/// height between lines, and the OCR may have missed one.
const LINE_GAP: f32 = 4.0;
/// Body lines hold 64 characters, or 70 in OpenSSH keys: text starting past
/// this many characters from the key's left edge is in another column.
const LINE_CHARS: f32 = 72.0;
/// Only the last body line, right before END, is shorter than this...
const FULL_LINE: usize = 16;
/// ...and none is shorter than this.
const MIN_LINE: usize = 4;

/// What a BEGIN line says about the key below it.
struct Begin {
    /// Where the key's lines start: the first dash before `BEGIN`.
    left: f32,
    /// Where `BEGIN` starts.
    word: f32,
    char_width: f32,
}

/// A line of the key's body: its pieces, and the box around them.
struct Row {
    parts: Vec<(usize, Range<usize>)>,
    rect: Rect,
}

pub(super) fn find(texts: &[Text], wraps: &Wraps) -> Vec<Hit> {
    let mut lines: Vec<(usize, Rect)> = texts
        .iter()
        .enumerate()
        .filter_map(|(i, text)| Some((i, text.bounds()?)))
        .collect();
    lines.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));

    let mut hits = Vec::new();
    for (n, &(begin_line, begin_box)) in lines.iter().enumerate() {
        let Some(begin) = begin(&texts[begin_line]) else {
            continue;
        };
        if let Some(chars) = on_one_line(&texts[begin_line]) {
            // It may go on in the rows after it.
            let wrapped = wraps.from(texts, begin_line).and_then(|line| {
                let chars = on_one_line(&line.text)?;
                Some(line.parts(&chars))
            });
            hits.push(Hit {
                rule: RULE,
                parts: wrapped.unwrap_or_else(|| vec![(begin_line, chars)]),
                boxes: None,
            });
            continue;
        }
        let height = begin_box.height;
        let right_edge = begin.left + LINE_CHARS * begin.char_width;
        let mut rows: Vec<Row> = Vec::new();
        let mut ended = false;
        for &(line, bounds) in &lines[n + 1..] {
            // Beside the key: line numbers, another column, or more of the
            // BEGIN line's row.
            if bounds.right() <= begin.left - height
                || bounds.x >= right_edge
                || same_row(&bounds, &begin_box)
            {
                continue;
            }
            let text = &texts[line];
            if bounds.x < begin.word && line_number(text) {
                continue;
            }
            if let Some(row) = rows.last_mut().filter(|row| same_row(&bounds, &row.rect)) {
                // Another piece of a line, read apart from the rest.
                if let Some(range) = body(text) {
                    add(row, text, line, range);
                }
                continue;
            }
            let above = rows.last().map_or(begin_box, |row| row.rect);
            if bounds.y - above.bottom() > LINE_GAP * height {
                break;
            }
            let folded = fold(text);
            if marker(&folded, "END").is_some() {
                ended = true;
                break;
            }
            // The headers of an old encrypted key.
            let start: String = folded.iter().take(8).map(|&(_, c)| c).collect();
            if start.starts_with("PROCTYPE") || start.starts_with("DEKINFO") {
                continue;
            }
            // The window may be too narrow for the last letters of a line.
            let full = rows
                .last()
                .is_some_and(|row| length(texts, row) >= FULL_LINE);
            let end = 0..text.chars.len();
            let end = (full && end.len() < MIN_LINE && base64(text, &end, 1)).then_some(end);
            let Some(range) = body(text).or(end) else {
                break;
            };
            let Some(rect) = text.rect(range.clone()) else {
                break;
            };
            let lined_up = if rows.is_empty() {
                // The box for `BEGIN` may take in the dashes, where a font
                // draws them as one long line. After `KEY="-----BEGIN ...`,
                // the lines start where that one does.
                let slack = ALIGN * height;
                let from_start = (rect.x - begin_box.x).abs() <= slack;
                from_start || rect.x >= begin.left - slack && rect.x <= begin.word + slack
            } else {
                // On the left with the lines above, or on the right for a
                // line the OCR read only the end of.
                let left = rows.iter().map(|r| r.rect.x).fold(f32::INFINITY, f32::min);
                let right = rows
                    .iter()
                    .map(|r| r.rect.right())
                    .fold(f32::NEG_INFINITY, f32::max);
                (rect.x - left).abs() <= ALIGN * height
                    || (rect.right() - right).abs() <= ALIGN * height
            };
            if !lined_up {
                break;
            }
            rows.push(Row {
                parts: vec![(line, range)],
                rect,
            });
        }
        // With no END after them, short lines were ordinary text.
        if !ended {
            while rows
                .last()
                .is_some_and(|row| length(texts, row) < FULL_LINE)
            {
                rows.pop();
            }
        }
        if let Some(boxes) = block(&rows) {
            hits.push(Hit {
                rule: RULE,
                parts: rows.into_iter().flat_map(|row| row.parts).collect(),
                boxes: Some(boxes),
            });
        }
    }
    hits
}

/// Whether `text` is an editor's line number, read apart from its line.
fn line_number(text: &Text) -> bool {
    let mut chars = text.chars.iter();
    chars.all(|c| c.is_ascii_digit() || *c == SOFT)
}

/// If `text` is a private key's BEGIN line, what it says about the key.
fn begin(text: &Text) -> Option<Begin> {
    let folded = fold(text);
    let at = marker(&folded, "BEGIN")?;
    let word = text.char_x(folded[at].0)?;
    // Taken from the line's words, but not a line number in front.
    let (width, count) = text
        .words
        .iter()
        .filter(|w| !w.text.chars().all(|c| c.is_ascii_digit()))
        .fold((0.0, 0), |(width, count), w| {
            (width + w.rect.width, count + w.text.chars().count())
        });
    if count == 0 {
        return None;
    }
    let char_width = width / count as f32;
    Some(Begin {
        left: word - DASHES * char_width,
        word,
        char_width,
    })
}

/// A key on one line, from its BEGIN on to its END or as far as the line
/// shows, as JSON and `.env` files have it: with `\n` for the ends of lines.
fn on_one_line(text: &Text) -> Option<Range<usize>> {
    let folded = fold(text);
    let begin = marker(&folded, "BEGIN")?;
    let rest = &folded[begin..];
    let key = rest
        .windows(3)
        .position(|w| w[0].1 == 'K' && w[2].1 == 'Y')?;
    let body = begin + key + 3;
    let end = marker(&folded[body..], "END").map_or(folded.len(), |end| body + end);
    // Without the `n` of a `\n`
    let signs = |c: char| c.is_ascii_alphanumeric() || "+/=\\".contains(c);
    let of_key = folded[body..end]
        .iter()
        .take_while(|(_, c)| signs(*c))
        .count();
    // `\nXXXX\nXXXX\n` in a manual only stands for one.
    let mut lines = folded[body..body + of_key].split(|(_, c)| *c == '\\');
    let whole = lines.any(|line| line.len() >= FULL_LINE);
    let last = folded[..body + of_key].last()?.0;
    let dash = |k: &usize| matches!(text.chars[*k], '-' | ' ' | SOFT);
    let start = (0..folded[begin].0).rev().take_while(dash).last();
    whole.then(|| start.unwrap_or(folded[begin].0)..last + 1)
}

/// The line's letters, upper case, with the look-alikes OCR reads for `I`
/// and `O` undone, and where each is in the text. Spaces and dashes are
/// left out.
fn fold(text: &Text) -> Vec<(usize, char)> {
    text.chars
        .iter()
        .enumerate()
        .filter(|(_, c)| !matches!(**c, ' ' | SOFT | '-'))
        .map(|(k, &c)| {
            let c = match c {
                'l' | '1' | '|' => 'I',
                '0' => 'O',
                c => c.to_ascii_uppercase(),
            };
            (k, c)
        })
        .collect()
}

/// If a folded line is a private key's BEGIN or END line (`word` says
/// which), where `word` starts in it: `word`, then `PRIVATE` and `KEY`,
/// one letter of which may be misread.
fn marker(folded: &[(usize, char)], word: &str) -> Option<usize> {
    let chars: Vec<char> = folded.iter().map(|&(_, c)| c).collect();
    let find = |what: &str, from: usize| {
        let what: Vec<char> = what.chars().collect();
        let last = chars.len().checked_sub(what.len())?;
        (from..=last).find(|&i| chars[i..i + what.len()] == what[..])
    };
    let at = find(word, 0)?;
    let private = find("PRIVATE", at + word.len())?;
    let key = chars.get(private + 7..private + 10)?;
    let alike = key
        .iter()
        .zip("KEY".chars())
        .filter(|(a, b)| **a == *b)
        .count();
    (alike >= 2).then_some(at)
}

/// The base64 text on a body line, past any line number in front: its first
/// piece, and the long pieces after it if the OCR split the line.
fn body(text: &Text) -> Option<Range<usize>> {
    let mut pieces = text
        .tokens()
        .into_iter()
        .skip_while(|t| text.chars[t.clone()].iter().all(char::is_ascii_digit));
    let first = pieces.next()?;
    if !base64(text, &first, MIN_LINE) {
        return None;
    }
    let mut range = first;
    for piece in pieces {
        if !base64(text, &piece, FULL_LINE) {
            break;
        }
        range.end = piece.end;
    }
    Some(range)
}

/// Whether a piece of text is base64 and `min` characters long or more,
/// allowing one misread character in ten.
fn base64(text: &Text, piece: &Range<usize>, min: usize) -> bool {
    let chars: Vec<char> = text.chars[piece.clone()]
        .iter()
        .copied()
        .filter(|&c| c != SOFT)
        .collect();
    let misread = chars
        .iter()
        .filter(|c| !(c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=')))
        .count();
    chars.len() >= min && misread <= chars.len() / 10
}

fn add(row: &mut Row, text: &Text, line: usize, range: Range<usize>) {
    if let Some(rect) = text.rect(range.clone()) {
        row.rect = row.rect.union(&rect);
    }
    row.parts.push((line, range));
}

fn length(texts: &[Text], row: &Row) -> usize {
    row.parts
        .iter()
        .map(|(line, range)| texts[*line].string(range.clone()).chars().count())
        .sum()
}

/// The boxes over the key's body. Every line but the last is as long as
/// the longest, so one box covers them all, from the left edge of the
/// leftmost to the right edge of the rightmost and down to the last line,
/// which gets its own.
fn block(rows: &[Row]) -> Option<Vec<Rect>> {
    let (last, full) = rows.split_last()?;
    let left = rows.iter().map(|r| r.rect.x).fold(f32::INFINITY, f32::min);
    let mut boxes = Vec::new();
    if let (Some(first), Some(end)) = (full.first(), full.last()) {
        let right = full
            .iter()
            .map(|r| r.rect.right())
            .fold(f32::NEG_INFINITY, f32::max);
        let bottom = end.rect.bottom().max(last.rect.y);
        boxes.push(Rect {
            x: left,
            y: first.rect.y,
            width: right - left,
            height: bottom - first.rect.y,
        });
    }
    boxes.push(Rect {
        x: left,
        width: last.rect.right() - left,
        ..last.rect
    });
    Some(boxes)
}

/// Whether two boxes are mostly at the same height.
fn same_row(a: &Rect, b: &Rect) -> bool {
    let overlap = a.bottom().min(b.bottom()) - a.y.max(b.y);
    overlap > 0.5 * a.height.min(b.height)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{CHAR, key, layout, shifted};
    use super::super::{Hit, Text};
    use super::*;
    use crate::Line;

    /// Lines 14 px apart, each a real space between its words.
    fn page(rows: &[Vec<&str>]) -> Vec<Line> {
        rows.iter()
            .enumerate()
            .map(|(i, words)| layout(words, 8.0, 14.0 * i as f32))
            .collect()
    }

    /// Built at run time, so no scanner sees a key file in the source.
    fn marker_line(word: &str) -> String {
        format!("-----{word} RSA PRIVATE KEY-----")
    }

    fn hits(lines: &[Line]) -> (Vec<Text<'_>>, Vec<Hit>) {
        let texts: Vec<Text> = lines.iter().map(|line| Text::new(&[line])).collect();
        let hits = find(&texts, &Wraps::new(&texts));
        (texts, hits)
    }

    fn found(lines: &[Line]) -> Vec<Vec<(usize, String)>> {
        let (texts, hits) = hits(lines);
        hits.into_iter()
            .map(|Hit { parts, .. }| {
                parts
                    .into_iter()
                    .map(|(line, r)| (line, texts[line].string(r)))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn covers_the_body_between_begin_and_end() {
        let (begin, end) = (marker_line("BEGIN"), marker_line("END"));
        let (a, b) = (key("MIIE", 60), key("", 64));
        let lines = page(&[
            vec!["$", "cat", "id_rsa"],
            vec![begin.as_str()],
            vec![a.as_str()],
            vec![b.as_str()],
            vec!["Wg=="],
            vec![end.as_str()],
            vec!["$"],
        ]);
        assert_eq!(
            found(&lines),
            vec![vec![
                (2, a.clone()),
                (3, b.clone()),
                (4, "Wg==".to_string())
            ]]
        );
    }

    #[test]
    fn its_lines_may_wrap() {
        let (begin, end) = (marker_line("BEGIN"), marker_line("END"));
        let (a, b) = (key("MIIE", 60), key("", 62));
        let rows = [&*begin, &a, "zI", &b, "52", "Wg==", &end];
        let lines = page(&rows.map(|row| vec![row]));
        let found = &found(&lines)[0];
        let shown: Vec<&str> = found.iter().map(|(_, text)| text.as_str()).collect();
        // `52` may be a line's number, but one box covers them all.
        assert_eq!(shown, vec![&*a, "zI", &b, "Wg=="]);
    }

    #[test]
    fn finds_keys_on_one_line() {
        let (begin, end) = (marker_line("BEGIN"), marker_line("END"));
        let (a, b) = (key("MIIE", 60), key("", 30));
        // As JSON has it, whole and cut off by the window's edge
        let whole = format!("\"private_key\":·\"{begin}\\n{a}\\n{b}==\\n{end}\\n\",");
        let cut = format!("PRIVATE_KEY=\"{begin}\\n{a}");
        for line in [whole, cut] {
            let words: Vec<&str> = line.split([' ', '·']).collect();
            let shown = found(&page(&[words]));
            assert_eq!(shown.len(), 1, "{line}");
            let key = &shown[0][0].1;
            assert!(key.starts_with("-----BEGIN"), "{key}");
            assert!(key.contains(&a) && line.contains(key.as_str()), "{key}");
        }
        let manual = format!("key=\"{begin}\\nXXXX\\nXXXX\\nXXXX\\nXXXX\\n{end}\"");
        let words: Vec<&str> = manual.split(' ').collect();
        assert!(found(&page(&[words])).is_empty());
    }

    #[test]
    fn the_lines_can_start_left_of_begin() {
        let begin = format!("PRIVATE_KEY=\"{}", marker_line("BEGIN"));
        let (a, b) = (key("MIIE", 60), key("", 64));
        let lines = page(&[vec![begin.as_str()], vec![a.as_str()], vec![b.as_str()]]);
        assert_eq!(found(&lines), vec![vec![(1, a.clone()), (2, b.clone())]]);
    }

    #[test]
    fn dashes_drawn_as_one_line_are_part_of_begin() {
        let (begin, a, b) = (marker_line("BEGIN"), key("MIIE", 60), key("", 64));
        let mut lines = page(&[vec![begin.as_str()], vec![a.as_str()], vec![b.as_str()]]);
        // Read without its dashes, in the box they're in.
        lines[0].words[0].text = "BEGIN RSA PRIVATE KEY".to_string();
        assert_eq!(found(&lines), vec![vec![(1, a.clone()), (2, b.clone())]]);
    }

    #[test]
    fn one_box_covers_the_full_lines_and_what_the_ocr_missed() {
        let (begin, end) = (marker_line("BEGIN"), marker_line("END"));
        let (a, b, c) = (key("MIIE", 60), key("", 64), key("", 64));
        let mut lines = page(&[
            vec![begin.as_str()],
            vec![a.as_str()],
            vec![b.as_str()],
            vec![c.as_str()],
            vec!["Wg=="],
            vec![end.as_str()],
        ]);
        // The OCR missed the third line, and read only the end of the second.
        lines.remove(3);
        lines[2] = shifted(layout(&[&b[40..]], 8.0, 28.0), 40.0 * CHAR);
        let (_, hits) = hits(&lines);
        let boxes = hits[0].boxes.clone().unwrap();
        let full = Rect {
            x: 0.0,
            y: 14.0,
            width: 64.0 * CHAR,
            height: 14.0 * 3.0,
        };
        let last = Rect {
            x: 0.0,
            y: 56.0,
            width: 4.0 * CHAR,
            height: 10.0,
        };
        assert_eq!(boxes, vec![full, last]);
    }

    #[test]
    fn lines_numbers_dropped_dashes_and_misread_markers_are_fine() {
        // An editor's line numbers, and `I` read as `l` in the markers.
        let begin = "-----BEGlN OPENSSH PRlVATE KEY-----";
        let end = "-----END OPENSSH PRlVATE KEY-----";
        let body = key("b3BlbnNzaC1rZXk", 55);
        let lines = page(&[vec!["1", begin], vec!["2", body.as_str()], vec!["3", end]]);
        assert_eq!(found(&lines), vec![vec![(1, body.clone())]]);

        // The numbers read apart, before the lines they're beside. The first
        // dashes were read as one sign, and the key's first line was missed.
        let (a, b) = (key("", 64), key("", 64));
        let lines = vec![
            layout(&["12"], 8.0, 14.0),
            layout(&["13"], 8.0, 28.0),
            shifted(
                layout(&["_BEGIN RSA PRIVATE KEY-----"], 8.0, 0.0),
                4.0 * CHAR,
            ),
            shifted(layout(&[a.as_str()], 8.0, 28.0), 4.0 * CHAR),
            layout(&["14"], 8.0, 42.0),
            shifted(layout(&[b.as_str()], 8.0, 42.0), 4.0 * CHAR),
        ];
        assert_eq!(found(&lines), vec![vec![(3, a.clone()), (5, b.clone())]]);

        // Three of the five dashes dropped, and `KEY` read as `REY`: the key
        // still starts five characters left of `BEGIN`.
        let body = key("MIIE", 60);
        let lines = vec![
            shifted(
                layout(&["--BEGIN", "RSA", "PRIVATE", "REY"], CHAR, 0.0),
                3.0 * CHAR,
            ),
            layout(&[body.as_str()], 8.0, 14.0),
        ];
        assert_eq!(found(&lines), vec![vec![(1, body.clone())]]);
    }

    #[test]
    fn stops_at_text_that_isnt_part_of_a_key() {
        let begin = marker_line("BEGIN");
        let body = key("MIIE", 60);
        let lines = page(&[
            vec![begin.as_str()],
            vec![body.as_str()],
            vec!["Press", "any", "key"],
        ]);
        assert_eq!(found(&lines), vec![vec![(1, body.clone())]]);
        let nothing = page(&[vec![begin.as_str()], vec!["Press", "any", "key"]]);
        assert!(found(&nothing).is_empty());
    }

    #[test]
    fn text_beside_the_key_is_skipped() {
        let begin = marker_line("BEGIN");
        let (a, b) = (key("MIIE", 60), key("", 64));
        let mut lines = page(&[vec![begin.as_str()], vec![a.as_str()], vec![b.as_str()]]);
        // A note in a panel to the right, level with the first body line.
        let note = shifted(layout(&["Saved", "2", "minutes", "ago"], 8.0, 14.0), 1000.0);
        lines.insert(1, note);
        assert_eq!(found(&lines), vec![vec![(2, a.clone()), (3, b.clone())]]);
    }

    #[test]
    fn public_keys_are_left_alone() {
        let body = key("MIIB", 60);
        let lines = page(&[
            vec!["-----BEGIN", "PUBLIC", "KEY-----"],
            vec![body.as_str()],
        ]);
        assert!(found(&lines).is_empty());
    }
}

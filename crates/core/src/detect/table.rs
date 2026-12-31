//! Tables: a column holds one kind of thing. A cell the OCR garbled, such as
//! `10217 4592` between `10.86.250.15` and `10.4.0.7`, is what the cells
//! above and below it are. And under a header such as `Password` or `Mobile`
//! are passwords and phone numbers, which often have no shape of their own.

use std::ops::Range;

use super::{Hit, SOFT, THIN, Text, card, ip, looks, named, phone};
use crate::Rect;

/// The rules whose marks can tell what a column holds.
const SHAPED: &[&str] = &["email", ip::RULE, card::RULE, phone::RULE];
/// How many marks it takes.
const ENOUGH: usize = 3;
/// How far from a column's left edge its cells may start, in line heights.
const ALIGN: f32 = 0.4;
/// A gap wider than this between two words, in line heights, ends a cell.
const GAP: f32 = 1.2;
/// A garbled cell is between two that aren't, or this many times the least
/// space between two of them above the first or below the last.
const BEYOND: f32 = 1.5;
/// The space between two rows of a table, at most, in line heights.
const ROW_GAP: f32 = 5.0;
/// A header has no more words than this.
const HEADER_WORDS: usize = 3;
/// This many cells that look like nothing but a password make a column of them.
const SURE: usize = 2;
/// How far past the end of a row's last header a cell under it may start, in
/// line heights, where numbers line up on the right.
const WIDE: f32 = 8.0;

/// A word on the screen: its run, and its characters in it.
struct Place {
    run: usize,
    chars: Range<usize>,
    rect: Rect,
}

#[derive(Clone)]
struct Cell {
    run: usize,
    chars: Range<usize>,
    rect: Rect,
}

pub(super) fn find(texts: &[Text], hits: &[Hit]) -> Vec<Hit> {
    let words = words(texts);
    let mut found = garbled(texts, &words, hits);
    found.extend(under_headers(texts, &words));
    found
}

fn words(texts: &[Text]) -> Vec<Place> {
    let mut places = Vec::new();
    for (run, text) in texts.iter().enumerate() {
        let mut start = 0;
        while start < text.from.len() {
            let Some((word, _)) = text.from[start] else {
                start += 1;
                continue;
            };
            let same = |from: &&Option<(usize, usize)>| from.is_some_and(|(w, _)| w == word);
            let end = start + text.from[start..].iter().take_while(same).count();
            places.push(Place {
                run,
                chars: start..end,
                rect: text.words[word].rect,
            });
            start = end;
        }
    }
    places
}

/// The cell that starts at `words[first]`: up to a wide gap, or to the next
/// column, which starts at `next`.
fn cell(words: &[Place], first: usize, next: f32) -> Cell {
    let start = &words[first];
    let mut cell = Cell {
        run: start.run,
        chars: start.chars.clone(),
        rect: start.rect,
    };
    for word in &words[first + 1..] {
        let gap = word.rect.x - cell.rect.right();
        if word.run != cell.run || gap > GAP * cell.rect.height || word.rect.x >= next {
            break;
        }
        cell.chars.end = word.chars.end;
        cell.rect = cell.rect.union(&word.rect);
    }
    cell
}

fn middle(rect: &Rect) -> f32 {
    rect.y + rect.height / 2.0
}

/// A column of values a rule marked.
struct Column {
    left: f32,
    /// Where the longest of them ends.
    right: f32,
    /// How high they are on average.
    height: f32,
    /// From where to where the middle of a cell's row can be.
    rows: Range<f32>,
    /// How many digits they usually have.
    digits: usize,
}

/// The cells in a column of marks that look like the OCR garbled them.
fn garbled(texts: &[Text], words: &[Place], hits: &[Hit]) -> Vec<Hit> {
    let mut found = Vec::new();
    for &rule in SHAPED {
        let of_rule = hits.iter().filter(|hit| hit.rule == rule);
        let marks = of_rule.filter_map(|hit| {
            let [(run, chars)] = &hit.parts[..] else {
                return None;
            };
            let rect = texts[*run].rect(chars.clone())?;
            Some((rect, digits(&texts[*run].string(chars.clone()))))
        });
        for column in columns(marks.collect()) {
            let starts = words.iter().enumerate().filter(|(_, word)| {
                (word.rect.x - column.left).abs() <= ALIGN * column.height
                    && column.rows.contains(&middle(&word.rect))
            });
            for (first, _) in starts {
                let cell = cell(words, first, column.right);
                let marked = hits.iter().flat_map(|hit| &hit.parts).any(|(run, chars)| {
                    *run == cell.run && chars.start < cell.chars.end && cell.chars.start < chars.end
                });
                let text = texts[cell.run].string(cell.chars.clone());
                if !marked && could_be(rule, &text, column.digits) {
                    found.push(Hit {
                        rule,
                        parts: vec![(cell.run, cell.chars)],
                        boxes: None,
                    });
                }
            }
        }
    }
    found
}

/// The columns that `marks` make: each one's box, and how many digits it has.
fn columns(mut marks: Vec<(Rect, usize)>) -> Vec<Column> {
    marks.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    let mut columns = Vec::new();
    while let Some((first, _)) = marks.first() {
        let edge = first.x + ALIGN * first.height;
        let count = marks.iter().take_while(|(rect, _)| rect.x <= edge).count();
        columns.extend(Column::of(marks.drain(..count).collect()));
    }
    columns
}

impl Column {
    fn of(mut marks: Vec<(Rect, usize)>) -> Option<Self> {
        if marks.len() < ENOUGH {
            return None;
        }
        marks.sort_by_key(|(_, digits)| *digits);
        let digits = marks[marks.len() / 2].1;
        let height = marks.iter().map(|(rect, _)| rect.height).sum::<f32>() / marks.len() as f32;
        let mut rows: Vec<f32> = marks.iter().map(|(rect, _)| middle(rect)).collect();
        rows.sort_by(f32::total_cmp);
        let gaps = rows.windows(2).map(|pair| pair[1] - pair[0]);
        let least = gaps.filter(|gap| *gap > height).reduce(f32::min)?;
        Some(Column {
            left: marks.iter().map(|(rect, _)| rect.x).sum::<f32>() / marks.len() as f32,
            right: marks
                .iter()
                .map(|(rect, _)| rect.right())
                .fold(0.0, f32::max),
            height,
            rows: rows[0] - BEYOND * least..rows[rows.len() - 1] + BEYOND * least,
            digits,
        })
    }
}

fn digits(text: &str) -> usize {
    text.chars().filter(char::is_ascii_digit).count()
}

/// Whether `cell` could be what `rule` marks in the rest of its column,
/// where they have `usual` digits.
fn could_be(rule: &str, cell: &str, usual: usize) -> bool {
    let digits = digits(cell);
    let letters = cell.chars().filter(|c| c.is_alphabetic()).count();
    if rule == "email" {
        let host = cell.rsplit('.').next().unwrap_or_default();
        let dot = host.len() < cell.len() && host.chars().filter(|c| c.is_alphabetic()).count() > 1;
        return letters > 5 && (dot || cell.contains('@')) && !cell.contains(['/', '\\', ' ']);
    }
    // A time is no address.
    let address = rule != ip::RULE || (ip::could_be(cell) && !cell.contains(['/', ':']));
    2 * digits >= usual && 2 * letters <= digits && address
}

/// What's under headers that name a secret, a phone or card number or an
/// address, in tables: more than one header on the row, and cells of other
/// columns beside.
fn under_headers(texts: &[Text], words: &[Place]) -> Vec<Hit> {
    let mut found = Vec::new();
    // The words that start a cell.
    let starts: Vec<usize> = (0..words.len())
        .filter(|&k| {
            k == 0 || words[k - 1].run != words[k].run || {
                let gap = words[k].rect.x - words[k - 1].rect.right();
                gap > GAP * words[k].rect.height
            }
        })
        .collect();
    let cells: Vec<Cell> = starts
        .iter()
        .map(|&first| cell(words, first, f32::INFINITY))
        .collect();
    for header in &cells {
        let Some(rule) = rule_of(&texts[header.run], &header.chars) else {
            continue;
        };
        // The `...` before Python's `pass` is no header.
        let has_words = |cell: &Cell| {
            let text = &texts[cell.run].chars[cell.chars.clone()];
            text.iter().any(|c| c.is_alphanumeric())
        };
        let others: Vec<&Cell> = cells
            .iter()
            .filter(|other| same_row(&other.rect, &header.rect) && !std::ptr::eq(*other, header))
            .filter(|other| has_words(other))
            .collect();
        // `STRIPE_SECRET_KEY=...` with its `_` read as spaces is no header, nor
        // is `name: SMTP_PASSWORD`.
        if others.iter().any(|cell| {
            let text = &texts[cell.run].chars[cell.chars.clone()];
            text.contains(&'=') || text.ends_with(&[':'])
        }) {
            continue;
        }
        let right = others.iter().map(|other| other.rect.x);
        let next = right
            .filter(|x| *x > header.rect.x)
            .fold(f32::INFINITY, f32::min);
        let align = ALIGN * header.rect.height;
        let under = |rect: &Rect, head: &Rect| (rect.x - head.x).abs() <= align;

        let below = |rect: &Rect| rect.y > header.rect.bottom();
        let mut column: Vec<Cell> = (0..words.len())
            .filter(|&k| under(&words[k].rect, &header.rect) && below(&words[k].rect))
            .map(|k| cell(words, k, next - align))
            .collect();
        // Numbers line up on the right, and some tables center everything:
        // what's alone on its row between this header and the next.
        let far = (header.rect.right() + WIDE * header.rect.height).min(next - align);
        let between: Vec<&Cell> = cells
            .iter()
            .filter(|cell| below(&cell.rect) && cell.rect.right() < next)
            .filter(|cell| (header.rect.x..far).contains(&cell.rect.x))
            .collect();
        for cell in &between {
            let on_row = between.iter().filter(|c| same_row(&c.rect, &cell.rect));
            let taken = column.iter().any(|c| same_row(&c.rect, &cell.rect));
            if !taken && on_row.count() == 1 {
                column.push((*cell).clone());
            }
        }
        // Those wider than their header start before it and end where it does.
        let ends = |rect: &Rect| (rect.right() - header.rect.right()).abs() <= align;
        for cell in cells.iter().filter(|c| below(&c.rect) && ends(&c.rect)) {
            if !column.iter().any(|c| same_row(&c.rect, &cell.rect)) {
                column.push(cell.clone());
            }
        }
        column.sort_by(|a, b| a.rect.y.total_cmp(&b.rect.y));
        // The rows go on as long as any column does: a cell of this one may
        // be empty, or a mask the OCR didn't read.
        let mut rows: Vec<&Rect> = cells
            .iter()
            .filter(|cell| below(&cell.rect))
            .filter(|cell| others.iter().any(|head| under(&cell.rect, &head.rect)))
            .map(|cell| &cell.rect)
            .collect();
        rows.sort_by(|a, b| a.y.total_cmp(&b.y));
        let mut bottom = header.rect.bottom();
        for row in rows {
            if row.y - bottom > ROW_GAP * header.rect.height {
                break;
            }
            bottom = bottom.max(row.bottom());
        }
        let mut values = column;
        values.retain(|value| {
            let beside = cells.iter().any(|other| {
                same_row(&other.rect, &value.rect)
                    && others.iter().any(|head| under(&other.rect, &head.rect))
            });
            value.rect.y < bottom && beside
        });
        let text = |value: &Cell| texts[value.run].string(value.chars.clone());
        let secret = !SHAPED.contains(&rule);
        let filled = |value: &&Cell| {
            let text = text(value);
            !looks::stands_in(&text) && !(secret && looks::is_plain(&text))
        };
        let filled = values.iter().filter(filled).count();
        values.retain(|value| match rule {
            phone::RULE => phone::could_be(&text(value)),
            card::RULE => card::could_be(&text(value)),
            ip::RULE => ip::could_be(&text(value)),
            _ => {
                let remark = remark(rule, &texts[value.run].chars[value.chars.clone()]);
                let text = text(value);
                let dated = rule == named::PASSWORD && word_and_year(&text);
                let whole = !text.contains(' ') || lost_signs(&text);
                looks::could_be(&text) && (dated || !remark && whole)
            }
        });
        // Words such as `postgres` are passwords too, among others that
        // look like one.
        let made_up = |text: &str| match rule {
            named::PASSWORD => looks::is_password(text),
            _ => looks::looks_made_up(text),
        };
        let sure = |value: &&Cell| !secret || made_up(&text(value));
        let count = values.iter().filter(sure).count();
        let surest = |value: &&Cell| {
            let shape = looks::shape(&text(value));
            matches!(shape, Some(looks::Shape::Sure | looks::Shape::Password))
        };
        let surest = rule == named::PASSWORD && values.iter().filter(surest).count() >= SURE;
        if count > 0 && 2 * count >= filled || surest {
            found.extend(values.into_iter().map(|value| Hit {
                rule,
                parts: vec![(value.run, value.chars)],
                boxes: None,
            }));
        }
    }
    found
}

/// Whether a cell says something about a secret: `Expires in 14 days`,
/// `2 active`. The OCR may have read the spaces as narrow ones.
fn remark(rule: &str, cell: &[char]) -> bool {
    let words = cell.split(|c| matches!(*c, ' ' | SOFT));
    let mut words = words.filter(|word| !word.is_empty());
    // `1 etmein`: a password that starts with a thin letter
    let thin = matches!(cell, [first, SOFT, ..] if THIN.contains(first));
    if thin && rule == named::PASSWORD {
        return false;
    }
    let word = |word: &[char]| {
        let (first, rest) = word.split_first().unwrap_or((&' ', &[]));
        first.is_alphabetic() && rest.iter().all(|c| c.is_lowercase())
            || word.iter().all(char::is_ascii_digit)
    };
    words.clone().count() > 1 && words.all(word)
}

/// Whether `text`, in a column of passwords, is `letmein 2026`, an `_` read
/// as a space.
fn word_and_year(text: &str) -> bool {
    text.split_once(' ').is_some_and(|(word, year)| {
        let year = year.len() == 4 && year.chars().all(|c| c.is_ascii_digit());
        year && word.len() >= 4 && word.chars().all(|c| c.is_ascii_alphabetic())
    })
}

/// Whether `text`, in a column of secrets, has spaces in it because the OCR
/// lost an `_` or two, and not because it's a remark.
fn lost_signs(text: &str) -> bool {
    let mut pieces = text.split(' ');
    pieces.clone().count() <= 3 && looks::no_words(text) && !pieces.any(looks::pair)
}

/// The rule for what's under a header, if it names something sensitive.
fn rule_of(text: &Text, header: &Range<usize>) -> Option<&'static str> {
    let c = &text.chars[header.clone()];
    let count = c.split(|c| matches!(*c, ' ' | SOFT)).count();
    let plain = |c: &char| c.is_alphanumeric() || matches!(*c, ' ' | SOFT | '-' | '_' | '.');
    if count > HEADER_WORDS || !c.iter().all(plain) {
        return None;
    }
    let secret = named::name_before(c, c.len()).map(|(rule, _)| rule);
    secret
        .or_else(|| phone::is_name(c).then_some(phone::RULE))
        .or_else(|| card::is_name(c).then_some(card::RULE))
        .or_else(|| ip::is_name(c).then_some(ip::RULE))
}

/// Whether two boxes are mostly at the same height.
fn same_row(a: &Rect, b: &Rect) -> bool {
    let shared = a.bottom().min(b.bottom()) - a.y.max(b.y);
    shared > 0.5 * a.height.min(b.height)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{CHAR, layout, shifted};
    use super::super::{Finding, WordList, detect};
    use crate::{Line, Reading};

    /// What's marked in a table, each row's cells `width` px apart, and rows
    /// 20 px. A cell's words are a space apart.
    fn marked(rows: &[&[&str]], width: f32) -> Vec<(&'static str, String)> {
        let lines: Vec<Line> = rows
            .iter()
            .enumerate()
            .flat_map(|(y, cells)| {
                cells.iter().enumerate().map(move |(x, cell)| {
                    let words: Vec<&str> = cell.split(' ').collect();
                    shifted(layout(&words, CHAR, 20.0 * y as f32), width * x as f32)
                })
            })
            .filter(|line| !line.words[0].text.is_empty())
            .collect();
        let reading = Reading {
            lines,
            ..Reading::default()
        };
        let found = detect(&reading, &WordList::default()).into_iter();
        found
            .map(|Finding { rule, text, .. }| (rule, text))
            .collect()
    }

    #[test]
    fn a_garbled_cell_is_what_its_column_holds() {
        let rows: &[&[&str]] = &[
            &["Name", "Last IP", "Order"],
            &["Ada Moreau", "203.0.113.177", "0713-7870"],
            &["Ivo Costa", "10217 4592", "1217 4592"],
            &["Zoe Rossi", "198.51.100.24", "0713-7872"],
            &["Kim Abebe", "unknown", "0713-7873"],
            &["Lia Ortiz", "10.86.250.15", "0713-7874"],
            &["Mask", "255.255.255.@", "0713-7874"],
            &["Raj Mehta", "192_0,2118", "0713-7875"],
        ];
        let found = marked(rows, 200.0);
        let texts: Vec<&str> = found.iter().map(|(_, text)| text.as_str()).collect();
        assert!(found.iter().all(|(rule, _)| *rule == "ip-address"));
        for cell in ["10217 4592", "192_0,2118"] {
            assert!(texts.contains(&cell), "{cell}: {texts:?}");
        }
        assert_eq!(found.len(), 5, "{found:?}");
        // Two are no column yet.
        assert_eq!(marked(&[rows[1], rows[2], rows[3]], 200.0).len(), 2);
    }

    #[test]
    fn a_garbled_email_is_found_by_its_column() {
        let found = marked(
            &[
                &["Email", "Role"],
                &["lena@example.com", "admin"],
                &["aiko_larssonaplumeria.test", "admin.user"],
                &["omar@example.org", "owner"],
                &["not set", "owner"],
                &["noor@example.net", "guest"],
            ],
            200.0,
        );
        let texts: Vec<&str> = found.iter().map(|(_, text)| text.as_str()).collect();
        assert!(texts.contains(&"aiko_larssonaplumeria.test"), "{texts:?}");
        assert_eq!(texts.len(), 4, "{texts:?}");
    }

    #[test]
    fn a_header_names_what_is_under_it() {
        let found = marked(
            &[
                &["Service", "Username", "Admin password", "Mobile", "Changed"],
                &["Wi-Fi", "guest", "Winter2026!", "300 1234567", "2026-08-26"],
                &["Printer", "admin", "postgres", "3001234568", "2026-08-27"],
                &["Router", "root", "k2h8#Qx9", "555 014 01", "2026-08-28"],
                &["NAS", "root", "qDsh#s-E nAcT6Lxuu!", "none", "2026-08-28"],
                &["Camera", "viewer", "********", "none", "2026-08-29"],
                &["Door", "front", "not set", "", "2026-08-30"],
                &["VPN", "front", "ID=7x Qk2", "", "2026-08-30"],
            ],
            120.0,
        );
        let of = |name: &str| -> Vec<&str> {
            let of_rule = found.iter().filter(|(rule, _)| *rule == name);
            let mut of_rule: Vec<&str> = of_rule.map(|(_, text)| text.as_str()).collect();
            of_rule.sort();
            of_rule
        };
        assert_eq!(
            of("password"),
            vec!["Winter2026!", "k2h8#Qx9", "postgres", "qDsh#s-E nAcT6Lxuu!"]
        );
        assert_eq!(
            of("phone-number"),
            vec!["300 1234567", "3001234568", "555 014 01"]
        );
        assert_eq!(found.len(), 7, "{found:?}");
    }

    #[test]
    fn a_column_goes_on_after_empty_cells() {
        let found = marked(
            &[
                &["System", "User", "Password"],
                &["Router", "admin", "Winter2026!"],
                &["Camera", "guest", ""],
                &["Printer", "guest", ""],
                &["Door", "front", ""],
                &["NAS", "root", "k2h8#Qx9"],
            ],
            120.0,
        );
        let mut found: Vec<&str> = found.iter().map(|(_, text)| text.as_str()).collect();
        found.sort();
        assert_eq!(found, vec!["Winter2026!", "k2h8#Qx9"]);
    }

    #[test]
    fn a_few_passwords_vouch_for_the_words_in_their_column() {
        let found = marked(
            &[
                &["Service", "User", "Password"],
                &["Printer", "admin", "printer"],
                &["Camera", "admin", "swordfish"],
                &["VPN", "admin", "willow"],
                &["CRM", "guest", "Winter2026!"],
                &["Backup", "root", "changeme"],
                &["Portal", "root", "Summer2026!"],
            ],
            150.0,
        );
        assert_eq!(found.len(), 6, "{found:?}");
        // An `_` read as a space.
        let found = marked(
            &[
                &["Service", "Password"],
                &["Printer", "letmein 2026"],
                &["VPN", "Winter2026!"],
                &["CRM", "Expires soon"],
            ],
            150.0,
        );
        let mut found: Vec<&str> = found.iter().map(|(_, text)| text.as_str()).collect();
        found.sort();
        assert_eq!(found, vec!["Winter2026!", "letmein 2026"]);
        // Most rows have none.
        let token = "3f7a9b2c4d5e6f70".repeat(2);
        let found = marked(
            &[
                &["name", "reset_token", "id"],
                &["dana", "NULL", "67011"],
                &["lena", &token, "67012"],
                &["omar", "NULL", "67013"],
                &["noor", "NULL", "67014"],
            ],
            250.0,
        );
        assert_eq!(found, vec![("secret", token.clone())]);
    }

    #[test]
    fn numbers_may_line_up_on_the_right() {
        // As a spreadsheet shows phone numbers typed as digits.
        let rows = [
            ("Aiko Mehta", "2125550142"),
            ("Omar Rossi", "442079460036"),
            ("Lia Ortiz", "7012"),
            ("Kim Abebe", "3001234568"),
        ];
        let at = |text: &str, x: f32, y: f32| shifted(layout(&[text], CHAR, y), x);
        for headers in [&["Name", "Mobile", "Order"][..], &["Name", "Mobile"]] {
            let mut lines: Vec<Line> = headers
                .iter()
                .enumerate()
                .map(|(n, header)| at(header, 160.0 * n as f32, 0.0))
                .collect();
            for (n, (name, number)) in rows.iter().enumerate() {
                let y = 20.0 * (n + 1) as f32;
                let name: Vec<&str> = name.split(' ').collect();
                lines.push(layout(&name, CHAR, y));
                lines.push(at(number, 310.0 - CHAR * number.len() as f32, y));
            }
            let reading = Reading {
                lines,
                ..Reading::default()
            };
            let found = detect(&reading, &WordList::default()).into_iter();
            let found: Vec<String> = found.map(|finding| finding.text).collect();
            assert_eq!(found, vec!["2125550142", "442079460036", "3001234568"]);
        }
    }

    #[test]
    fn numbers_may_be_wider_than_their_header() {
        // Both end at the same place, as in most database tools.
        let at = |text: &str, end: f32, y: f32| {
            let line = layout(&[text], CHAR, y);
            shifted(line, end - CHAR * text.len() as f32)
        };
        let mut lines = vec![
            layout(&["name"], CHAR, 0.0),
            at("phone", 240.0, 0.0),
            at("orders", 360.0, 0.0),
        ];
        let rows = [
            ("aiko", "12125550142", "10217000412"),
            ("omar", "442079460036", "30012345687"),
        ];
        for (n, (name, phone, orders)) in rows.iter().enumerate() {
            let y = 20.0 * (n + 1) as f32;
            lines.push(layout(&[name], CHAR, y));
            lines.push(at(phone, 240.0, y));
            lines.push(at(orders, 360.0, y));
        }
        let reading = Reading {
            lines,
            ..Reading::default()
        };
        let found = detect(&reading, &WordList::default()).into_iter();
        let found: Vec<String> = found.map(|finding| finding.text).collect();
        assert_eq!(found, vec!["12125550142", "442079460036"]);
    }

    #[test]
    fn a_header_vouches_for_numbers_with_no_sure_shape() {
        let found = marked(
            &[
                &["Card number", "IP address", "Version"],
                &["4242 4242 4242 4212", "3.120.45.6", "3.120.45.6"],
                &["•••• 4242", "127.0.0.1", "3.120.45.7"],
            ],
            200.0,
        );
        assert_eq!(
            found,
            vec![
                ("card-number", "4242 4242 4242 4212".to_string()),
                ("ip-address", "3.120.45.6".to_string()),
            ]
        );
    }

    #[test]
    fn other_tables_and_lists_stay() {
        for rows in [
            // What the header says about passwords, not passwords.
            &[
                &["User", "Password", "Token"][..],
                &["ada", "Never", "none"],
                &["ivo", "Expired", "revoked"],
                &["zoe", "Enabled", "active"],
            ][..],
            &[
                &["User", "Password", "Token"],
                &["ada", "Reset 2 days ago", "2 active"],
                &["ivo", "Expires in 14 days", "Expires in 9 days"],
            ],
            // Lines of a file, one below the other
            &[
                &["name:", "SMTP_PASSWORD"],
                &["name:", "TRACE_ID"],
                &["value:", "8f14b71b-c26f-444f-9f04-4423c70696aa"],
            ],
            // A settings page: nothing says it's a table.
            &[
                &["Password"],
                &["Two-factor"],
                &["Sessions-2"],
                &["Recovery"],
            ],
            // Names of secrets.
            &[
                &["Secret", "Version"],
                &["my-tls-cert-2026", "3"],
                &["smtp-login-2", "1"],
            ],
            // A file with its `_` read as spaces.
            &[
                &["STRIPE", "SECRET", "KEY=", "#", "live"],
                &["PUBLIC", "IP=192.", "0.2.", "", ""],
            ],
        ] {
            assert_eq!(marked(rows, 150.0), vec![], "{rows:?}");
        }
    }
}

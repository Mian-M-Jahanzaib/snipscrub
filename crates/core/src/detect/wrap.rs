//! Text that wraps. Where a window is too narrow for a row, the text goes on
//! in the next one: a terminal breaks a row where it's full, in the middle of
//! a key if need be, an editor or a mail at a space or after a dash. The rules
//! see one row at a time, so this puts the rows that belong together in one
//! run of text and lets them read that too (docs/decisions/0019).
//!
//! An image doesn't say which rows go on: one may only look full because no
//! other is longer. So what's found this way adds to what the rules find in
//! each row by itself, and a value only goes on in text that looks like the
//! rest of one (see `carries_on`).
//!
//! Pieces of one row that the OCR read apart are put together as well, for
//! the rules that go by what's around a value (docs/decisions/0020).

use std::ops::Range;

use super::{Hit, Match, SOFT, Text, WordList, in_run};
use super::{card, command, email, insert, ip, keys, link, login, looks};
use super::{named, near, number, phone, word_list};
use crate::Rect;

/// The next row is at most this far below, in line heights.
const BELOW: f32 = 1.5;
/// Rows with the same margin start within this many letters of each other.
const MARGIN: f32 = 1.2;
/// A full row ends within this many letters of the edge: the next letter may
/// be a wide one.
const FULL: f32 = 2.0;
/// Where all letters are equally wide, a full row ends this close to it.
const AT_EDGE: f32 = 1.25;
/// Letters of one case and digits in a row that are too many for a word.
const LONG: usize = 16;
/// Pieces of a row that the OCR read apart are at most this many letters from
/// each other, where it lost a sign between them or the font is a wide one.
const BESIDE: f32 = 6.0;
/// Where this many other rows of the window end is its edge.
const ROWS_AT_EDGE: usize = 2;
/// What's left of a value on a row by itself, after a row that surely ends at
/// the edge, is at most this long. More could be a word.
const SHORT: usize = 2;
/// More of a key, where nothing shows that its row goes on, is at least this
/// long.
const REST: usize = 8;
const QUOTES: &str = "\"'`";
/// Signs that open something: a text in quotes, a call, a tag.
const OPENING: &[char] = &['"', '\'', '`', '<', '[', '{', '('];
/// Signs a row may be broken after.
const BREAK_AFTER: &str = "-/?.,;&=|:";

/// The rules for what can have spaces in it, or between it and its name.
const WITH_SPACES: &[fn(&Text) -> Vec<Match>] = &[
    card::find,
    phone::find,
    login::find,
    named::find,
    command::find,
    insert::in_text,
    link::find,
];
/// Those of them that say that a value is a secret by where it is.
const BY_PLACE: &[fn(&Text) -> Vec<Match>] = &[
    command::find,
    insert::in_text,
    link::find,
    named::find_given,
];

/// How a row of text goes on in another.
#[derive(Clone, Copy)]
struct Next {
    run: usize,
    /// Whether it can have been broken inside a word, and not only at a
    /// space.
    inside: bool,
    /// Where the window's text ends on the right, as far as its rows show.
    edge: f32,
    /// How far the edges of two rows of one text may be apart.
    slack: f32,
    /// Whether other rows end at the edge too, so that it surely is there.
    sure: bool,
}

/// Which runs of text go on in which.
pub(super) struct Wraps {
    next: Vec<Option<Next>>,
    /// The run right of each on the same row, if it's near.
    beside: Vec<Option<usize>>,
}

/// Rows put together.
pub(super) struct Wrapped<'a> {
    pub text: Text<'a>,
    rows: Vec<Part>,
}

/// One of the rows put together: which run it is, where it is in the text,
/// and whether the row before it surely ends at the window's edge.
struct Part {
    run: usize,
    chars: Range<usize>,
    sure: bool,
}

impl Wraps {
    pub fn new(texts: &[Text]) -> Self {
        let rows: Vec<Option<Row>> = texts.iter().map(Row::new).collect();
        let runs = 0..texts.len();
        Wraps {
            next: runs.clone().map(|run| next(texts, &rows, run)).collect(),
            beside: runs.map(|run| beside(&rows, run)).collect(),
        }
    }

    /// The text of every row that the OCR read in pieces.
    fn pieces<'a>(&self, texts: &[Text<'a>]) -> Vec<Wrapped<'a>> {
        let first = |run: &usize| !self.beside.contains(&Some(*run));
        let first = (0..texts.len()).filter(first);
        let rows = first.filter_map(|run| {
            let mut row = Wrapped::new(texts, run);
            let mut beside = self.beside[run];
            while let Some(run) = beside {
                row.text.space(' ');
                row.add(texts, run, false);
                beside = self.beside[run];
            }
            (row.rows.len() > 1).then_some(row)
        });
        rows.collect()
    }

    /// The text of `run` after the pieces of its row before it, if there are.
    pub fn up_to<'a>(&self, texts: &[Text<'a>], run: usize) -> Option<Text<'a>> {
        let before = |run: usize| self.beside.iter().position(|next| *next == Some(run));
        let mut row = vec![run];
        while let Some(piece) = before(row[row.len() - 1]) {
            row.push(piece);
        }
        let first = row.pop().filter(|_| !row.is_empty())?;
        let mut line = Wrapped::new(texts, first);
        for piece in row.into_iter().rev() {
            line.text.space(' ');
            line.add(texts, piece, false);
        }
        Some(line.text)
    }

    /// The text of `run` and the rows it goes on in, if it was broken inside
    /// a word.
    pub fn from<'a>(&self, texts: &[Text<'a>], run: usize) -> Option<Wrapped<'a>> {
        let mut line = Wrapped::new(texts, run);
        let mut next = self.next[run];
        while let Some(row) = next.filter(|next| next.inside) {
            line.add(texts, row.run, row.sure);
            // Rows of one text have the same edge.
            next = self.next[row.run].filter(|next| (next.edge - row.edge).abs() <= next.slack);
        }
        (line.rows.len() > 1).then_some(line)
    }

    /// Every text that goes on over several rows, from its first one on, and
    /// from each that starts like a new line up to the next.
    pub fn lines<'a>(&self, texts: &[Text<'a>]) -> Vec<Wrapped<'a>> {
        let mut lines: Vec<Wrapped> = Vec::new();
        let mut seen = vec![false; texts.len()];
        for run in 0..texts.len() {
            if !seen[run]
                && let Some(line) = self.from(texts, run)
            {
                for row in &line.rows {
                    seen[row.run] = true;
                }
                lines.extend(line.split(texts));
                lines.push(line);
            }
        }
        lines
    }
}

impl<'a> Wrapped<'a> {
    fn new(texts: &[Text<'a>], run: usize) -> Self {
        let mut line = Wrapped {
            text: Text::default(),
            rows: Vec::new(),
        };
        line.add(texts, run, false);
        line
    }

    fn add(&mut self, texts: &[Text<'a>], run: usize, sure: bool) {
        let start = self.text.chars.len();
        self.text.append(&texts[run]);
        self.rows.push(Part {
            run,
            chars: start..self.text.chars.len(),
            sure,
        });
    }

    /// The texts that start at each row that looks like a new line, if they
    /// go on over several rows. As one text, a name right after a value would
    /// be taken for more of it.
    fn split(&self, texts: &[Text<'a>]) -> Vec<Wrapped<'a>> {
        let mut lines: Vec<Wrapped> = Vec::new();
        for row in &self.rows {
            match lines.last_mut() {
                Some(line) if !starts_line(&texts[row.run]) => line.add(texts, row.run, row.sure),
                _ => lines.push(Wrapped::new(texts, row.run)),
            }
        }
        lines.retain(|line| line.rows.len() > 1 && line.rows.len() < self.rows.len());
        lines
    }

    /// Where `range` is in each of the rows it's in.
    pub fn parts(&self, range: &Range<usize>) -> Vec<(usize, Range<usize>)> {
        let rows = self.rows.iter();
        rows.filter_map(|Part { run, chars, .. }| {
            let (from, to) = (range.start.max(chars.start), range.end.min(chars.end));
            (from < to).then(|| (*run, from - chars.start..to - chars.start))
        })
        .collect()
    }

    pub fn hit(&self, rule: &'static str, range: &Range<usize>) -> Hit {
        Hit {
            rule,
            parts: self.parts(range),
            boxes: None,
        }
    }

    /// The row that what starts at `range` goes on in, or its own if it
    /// doesn't.
    fn next_row(&self, range: &Range<usize>) -> &Part {
        let own = |row: &&Part| range.end <= row.chars.end || range.start < row.chars.start;
        self.rows.iter().find(own).unwrap_or(&self.rows[0])
    }

    /// Whether `rule` finds what's in `range` in its row by itself, up to
    /// signs that end a sentence. `alone` is what each row has.
    fn has(&self, rule: &str, range: &Range<usize>, alone: &[Hit]) -> bool {
        let c = &self.text.chars;
        let hits = alone.iter().filter(|hit| hit.rule == rule);
        hits.flat_map(|hit| &hit.parts).any(|(run, found)| {
            let mut rows = self.rows.iter().filter(|row| row.run == *run);
            rows.any(|Part { chars, .. }| {
                let (start, end) = (chars.start + found.start, chars.start + found.end);
                let signs = |c: &[char]| !c.iter().any(|c| c.is_alphanumeric());
                start == range.start && end <= range.end && signs(&c[end..range.end])
            })
        })
    }

    /// What's in `range` on the first of its rows.
    fn first(&self, range: &Range<usize>) -> String {
        let row = self.rows.iter().find(|row| range.start < row.chars.end);
        let end = row.map_or(range.end, |row| row.chars.end.min(range.end));
        self.text.string(range.start..end)
    }

    /// The value that `rule` found in `range`, up to the first row that
    /// doesn't look like more of it. `None` if that leaves only its first
    /// row, which the rules see by itself.
    pub fn value(&self, rule: &str, range: Range<usize>) -> Option<Range<usize>> {
        let mut inside = self
            .rows
            .iter()
            .filter(|row| range.start < row.chars.start && row.chars.start < range.end);
        let first = inside.clone().next().map(|row| row.chars.start);
        let end = inside.find(|row| !self.carries_on(rule, &range, row));
        match end.map(|row| row.chars.start) {
            end if end.is_some() && end == first => None,
            end => Some(range.start..end.unwrap_or(range.end)),
        }
    }

    /// Whether what `row` starts with looks like the rest of the value in
    /// `range`, which the row above ends in, and not like a new line.
    fn carries_on(&self, rule: &str, range: &Range<usize>, row: &Part) -> bool {
        let c = &self.text.chars;
        let quote = |k: usize| c.get(k).is_some_and(|c| QUOTES.contains(*c));
        // The quote before the value is closed after it.
        if range.start > 0 && quote(range.start - 1) && quote(range.end) {
            return true;
        }
        let before = self.text.string(range.start..row.chars.start);
        let end = range.end.min(row.chars.end);
        let rest = self.text.string(row.chars.start..end);
        let after = c.get(end).filter(|_| end < row.chars.end);
        let url = rule == login::URL;
        if url && (!before.contains("://") || before.ends_with(['?', '&', '=', '/', '@', ':'])) {
            return true;
        }
        if new_line(&rest, after.copied(), url) || before.ends_with("...") {
            return false;
        }
        // Rows are broken after a dash inside a word: `Summer-` `Breeze-41`.
        let dash = before.strip_suffix('-');
        if dash.is_some_and(|before| before.ends_with(char::is_alphanumeric)) {
            return true;
        }
        // The end of base64
        let padding = rest.trim_end_matches('=');
        if padding.len() < rest.len() && padding.chars().all(|c| c.is_ascii_alphanumeric()) {
            return true;
        }
        let first = range.start..row.chars.start;
        if !by_name(rule)
            && let Some(missing) = keys::missing(&self.text, &first)
            && missing > 0
            && rest.len() <= missing + 1
        {
            return true;
        }
        let alone = after.is_none() && !rest.contains(['.', ':', '-']);
        if alone && rest.len() <= SHORT && row.sure {
            return true;
        }
        if url {
            let mut start = rest.chars().take_while(|c| c.is_alphanumeric());
            let name = start.any(char::is_uppercase);
            let signs = !name && rest.contains(['.', ':', '/', '?', '&', '=']);
            return signs || rest.contains('@');
        }
        let long = rest.len() >= LONG && rest.chars().all(|c| c.is_ascii_alphanumeric());
        let one_case = long && !rest.contains(|c: char| c.is_ascii_uppercase());
        // `hunter` `2026!`
        let password = by_name(rule) && rest.contains(looks::is_odd);
        // `IlpeflJ`
        let letters = rest.chars().all(|c| c.is_ascii_alphanumeric());
        let odd = !by_name(rule) && alone && letters && !looks::is_word(&rest);
        one_case || password || odd || !of_words(&rest)
    }
}

/// What the rules find in rows put together. `alone` is what they found in
/// each row by itself.
pub(super) fn find(texts: &[Text], wraps: &Wraps, alone: &[Hit], own_words: &WordList) -> Vec<Hit> {
    let mut hits = Vec::new();
    for line in wraps.lines(texts) {
        let found = in_run(&line.text).into_iter();
        let found = found.chain(own_words.find(&line.text));
        hits.extend(found.filter_map(|found| hit(&line, found, alone)));
        // The `@` may be misread on the next row.
        let rows = line.rows.iter().rev().skip(1);
        hits.extend(rows.filter_map(|row| {
            Some(Hit {
                rule: login::URL,
                parts: vec![(row.run, login::cut(&texts[row.run])?)],
                boxes: None,
            })
        }));
    }
    for (run, next) in wraps.next.iter().enumerate() {
        if let Some(next) = next {
            let mut line = Wrapped::new(texts, run);
            line.text.space(' ');
            line.add(texts, next.run, false);
            let found = WITH_SPACES.iter().flat_map(|find| find(&line.text));
            let found: Vec<Match> = found.collect();
            hits.extend(by_looks(&line, &found, alone));
            let found = found.into_iter().chain(own_words.find(&line.text));
            hits.extend(found.filter_map(|found| spaced_hit(&line, found, alone)));
            if !next.inside {
                hits.extend(rest_of_key(texts, run, next.run, alone));
            }
        }
    }
    for line in wraps.pieces(texts) {
        let found = BY_PLACE.iter().flat_map(|find| find(&line.text));
        let found: Vec<Match> = found.collect();
        hits.extend(by_looks(&line, &found, alone));
        hits.extend(
            found
                .into_iter()
                .filter_map(|found| spaced_hit(&line, found, alone)),
        );
    }
    hits
}

/// What a rule found in rows that were broken anywhere, if it's likely one
/// thing.
fn hit(line: &Wrapped, found: Match, alone: &[Hit]) -> Option<Hit> {
    let rule = found.rule;
    let mut range = found.chars;
    let wraps = |range: &Range<usize>| line.parts(range).len() > 1;
    if by_name(rule) {
        let named = given(&line.text, range.start);
        let first = line.first(&range);
        let signs = first.ends_with(':') || !first.contains(char::is_alphanumeric);
        if wraps(&range) && signs {
            // The value starts after the break.
            range.start += line.parts(&range)[0].1.len();
        } else if wraps(&range) && !named && of_words(&first) {
            return None;
        }
        if !wraps(&range) {
            return (named && made_up(line, &range)).then(|| line.hit(rule, &range));
        }
    } else if !wraps(&range) {
        // The rules see it in its row.
        return None;
    }
    match rule {
        email::RULE | ip::RULE | phone::RULE | card::RULE => {
            if !one_value(line, &range, rule, alone) {
                return None;
            }
        }
        word_list::OWN_WORD | login::CONNECTION => {}
        _ if is_key(line, &range, rule, alone) => {}
        _ => range = line.value(rule, range)?,
    }
    Some(line.hit(rule, &range))
}

/// Whether what `rule` found in `range` has the format of a key only if all of
/// it is one.
fn is_key(line: &Wrapped, range: &Range<usize>, rule: &str, alone: &[Hit]) -> bool {
    let value = line.text.string(range.clone());
    let first = range.start..line.next_row(range).chars.start;
    let by_format = !by_name(rule) && rule != login::URL;
    rule == keys::WEB_TOKEN && keys::is_whole_token(&value)
        || by_format && !line.has(rule, &first, alone) && !of_words(&value)
}

/// What a rule found in rows that were broken at a space, if it's likely one
/// thing.
fn spaced_hit(line: &Wrapped, found: Match, alone: &[Hit]) -> Option<Hit> {
    let (rule, range) = (found.rule, found.chars);
    let wraps = line.parts(&range).len() > 1;
    let one = match rule {
        phone::RULE | card::RULE => wraps && one_value(line, &range, rule, alone),
        word_list::OWN_WORD | login::CONNECTION => true,
        // `the password is` `correct-horse-9`, `login("dana",` `"hunter2")`
        _ => {
            let named = by_name(rule) && given(&line.text, range.start);
            !wraps && named && made_up(line, &range)
        }
    };
    one.then(|| line.hit(rule, &range))
}

/// The passwords in one of two rows that only their looks and what the other
/// says give away: `I set your new password to` `Winter2026!`. `found` is what
/// the rules know in the two, and `alone` in each by itself.
fn by_looks(line: &Wrapped, found: &[Match], alone: &[Hit]) -> Vec<Hit> {
    let known = |run: usize, chars: &Range<usize>| {
        let mut parts = alone.iter().flat_map(|hit| &hit.parts);
        parts.any(|(r, c)| *r == run && c.start < chars.end && chars.start < c.end)
    };
    let found = near::find(&line.text, found).into_iter();
    let hits = found.map(|found| line.hit(found.rule, &found.chars));
    hits.filter(|hit| matches!(&hit.parts[..], [(run, chars)] if !known(*run, chars)))
        .collect()
}

/// More of the key that ends the row `run`, alone in the `next` one: the row
/// was broken after a dash that the OCR lost.
fn rest_of_key(texts: &[Text], run: usize, next: usize, alone: &[Hit]) -> Option<Hit> {
    let end = texts[run].chars.len();
    let key = alone.iter().find(|hit| {
        let ends = hit
            .parts
            .last()
            .is_some_and(|(r, c)| *r == run && c.end == end);
        ends && keys::has_format(hit.rule)
    })?;
    let c = &texts[next].chars;
    let rest = texts[next].string(0..c.len());
    let has = |f: fn(char) -> bool| rest.contains(f);
    let mixed = has(|c| c.is_ascii_digit())
        && has(|c| c.is_ascii_lowercase())
        && has(|c| c.is_ascii_uppercase());
    // `NPM_TOKEN=npm_...` is a line of its own, and so is another key.
    let of_key = |c: &char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    let known = alone.iter().flat_map(|hit| &hit.parts);
    let one = c.iter().all(of_key) && !known.into_iter().any(|(run, _)| *run == next);
    (one && mixed && rest.len() >= REST && looks::no_words(&rest)).then(|| Hit {
        rule: key.rule,
        parts: vec![(next, 0..c.len())],
        boxes: None,
    })
}

/// Whether what `rule` finds is a secret that only its name gives away.
pub(super) fn by_name(rule: &str) -> bool {
    [named::PASSWORD, named::SECRET, named::SESSION].contains(&rule)
}

/// Whether `hit` got its name from the row above: only a name gives it away,
/// and nothing is before it on its own.
pub(super) fn named_above(texts: &[Text], hit: &Hit) -> bool {
    let (run, chars) = &hit.parts[0];
    let before = &texts[*run].chars[..chars.start];
    by_name(hit.rule) && !before.iter().any(|c| c.is_alphanumeric())
}

/// Whether something says that a secret starts at `start`: its name, a
/// command, a link, or a column's name in SQL.
fn given(text: &Text, start: usize) -> bool {
    let says = |find: &fn(&Text) -> Vec<Match>| find(text).iter().any(|m| m.chars.start == start);
    named::has_name(&text.chars, start) || BY_PLACE.iter().any(says)
}

/// Whether the value in `range` has a digit or an odd sign in it, and isn't
/// code. After a name in the row above, a word is most often the next line's.
fn made_up(line: &Wrapped, range: &Range<usize>) -> bool {
    let value = line.text.string(range.clone());
    let sign = |c: char| c.is_ascii_digit() || looks::is_odd(c);
    let prompt = looks::starts_with_prompt(&line.text.chars[range.start..]);
    value.contains(sign) && !value.contains(OPENING) && !prompt
}

/// Whether what `rule` found in `range` is one address or number, and not two
/// that end and start where the row was broken. `alone` is what each row has
/// by itself.
fn one_value(line: &Wrapped, range: &Range<usize>, rule: &str, alone: &[Hit]) -> bool {
    let c = &line.text.chars;
    let row = line.next_row(range);
    let first = range.start..row.chars.start;
    let rest = row.chars.start..range.end.min(row.chars.end);
    let (start, end) = (
        line.text.string(first.clone()),
        line.text.string(rest.clone()),
    );
    let whole = line.has(rule, &first, alone);
    // `write to` `lena@example.com`, `555 0132` `lena@example.com`
    let apart = range.start == 0 || number::space(c, range.start - 1);
    let other = of_words(&start) && !row.sure || start.chars().all(|c| c.is_ascii_digit());
    let two = apart && other && line.has(rule, &rest, alone);
    // `192.0.2.1` `0 user=lena`, `"+1415555013` `2"`
    let last = row.sure && end.len() <= SHORT && end.chars().all(|c| c.is_ascii_digit());
    let quote = |k: usize| c.get(k).is_some_and(|c| QUOTES.contains(*c));
    let quoted = range.start > 0 && quote(range.start - 1) && quote(range.end);
    match rule {
        phone::RULE | card::RULE if quoted => !whole || last,
        phone::RULE | card::RULE => (!whole || last) && in_text(c, range),
        ip::RULE if whole && last => true,
        // `2001:db8::8a` `2e:370:7334`, but not `2001:db8::8a` `12:41:03`
        ip::RULE if whole => {
            end.starts_with(':') || end.contains(':') && end.contains(char::is_alphabetic)
        }
        // `for more context.` `@decorator.name`
        email::RULE if end.starts_with('@') => row.sure && !start.ends_with('.'),
        // `lena@example.co` `m.au`, `lena@example.co` `m`
        email::RULE if whole => {
            let host = line.text.string(range.clone());
            let ending = host.rsplit('.').next().unwrap_or_default();
            let common = email::ENDINGS.contains(&ending);
            end.contains('.') || common && (row.sure || start.ends_with('.'))
        }
        _ => !two,
    }
}

/// Whether there are words around the number in `range` and no other numbers
/// beside it, as in a table of them.
fn in_text(c: &[char], range: &Range<usize>) -> bool {
    let (before, after) = (&c[..range.start], &c[range.end..]);
    let space = |c: &char| matches!(*c, ' ' | SOFT);
    let beside = [
        before.rsplit(space).find(|word| !word.is_empty()),
        after.split(space).find(|word| !word.is_empty()),
    ];
    let mut beside = beside.iter().flatten();
    let number = beside.any(|word| word.iter().any(char::is_ascii_digit));
    let word = |c: &[char]| c.windows(2).any(|c| c.iter().all(|c| c.is_alphabetic()));
    !number && (word(before) || word(after))
}

/// Whether `text` is nothing but words, numbers and signs: `main.rs`,
/// `12:41`, `node_modules`, `ApiClient/11.42`.
fn of_words(text: &str) -> bool {
    let digits = |part: &str| part.chars().filter(char::is_ascii_digit).count();
    let is_name = |part: &str| looks::in_words(part) + digits(part) == part.len();
    let mut parts = text.split(|c: char| !c.is_alphanumeric());
    // `Nxk` in a key is no word.
    let vowel = |c: char| "aeiouyAEIOUY".contains(c);
    let words = looks::words_in(text).into_iter();
    let words = words.filter(|word| word.contains(vowel));
    parts.all(|part| looks::is_word(part) || is_name(part))
        || 5 * words.map(str::len).sum::<usize>() >= 3 * text.len()
}

/// Whether `text` starts like a new line (see `new_line`).
fn starts_line(text: &Text) -> bool {
    let end = text.chars.iter().position(|&c| c == ' ');
    let word = text.string(0..end.unwrap_or(text.chars.len()));
    match word.strip_suffix(':') {
        Some(name) => new_line(name, Some(':'), false),
        None => new_line(&word, None, false),
    }
}

/// Whether `rest`, which starts a row and has `after` behind it, starts a new
/// line of text: with a date, the prompt of a terminal, `NAME=value`,
/// `name: value`, or a value of its own. In a `url`, a user and host are
/// more of it.
fn new_line(rest: &str, after: Option<char>, url: bool) -> bool {
    let opens = rest.trim_start_matches('#').starts_with(OPENING)
        || !rest.contains(|c: char| c.is_alphanumeric() || c == '=');
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    let year = rest.get(2..4).is_some_and(digits)
        && ["19", "20"].contains(&&rest[..2])
        && !rest[4..].starts_with(|c: char| !c.is_ascii_digit() && !"-/.:".contains(c));
    let host = rest.split_once('@').map(|(_, host)| host);
    let prompt = [":\\", ":/", ":~"].iter().any(|sign| rest.contains(sign))
        || !url && host.is_some_and(|host| host.contains(':'));
    let line = rest.trim_start_matches(['+', '-']);
    let (name, value) = line.split_once('=').unwrap_or((line, ""));
    let capitals = name.contains('_') && !name.contains(|c: char| c.is_ascii_lowercase());
    let is_name = name
        .chars()
        .all(|c| c.is_alphanumeric() || "_.-".contains(c))
        && (capitals || of_words(name));
    let named = is_name && (value.contains(|c| c != '=') || matches!(after, Some('=' | ':')));
    opens || year || prompt || named || looks::is_uuid(rest)
}

/// Where a run of text is, and how wide its letters are on average.
struct Row {
    rect: Rect,
    letter: f32,
}

impl Row {
    fn new(text: &Text) -> Option<Self> {
        let rect = text.bounds()?;
        let width: f32 = text.words.iter().map(|w| w.rect.width).sum();
        let letters: usize = text.words.iter().map(|w| w.text.chars().count()).sum();
        Some(Row {
            rect,
            letter: width / letters.max(1) as f32,
        })
    }
}

/// The nearest run right of `run` on the same row, if it's near.
fn beside(rows: &[Option<Row>], run: usize) -> Option<usize> {
    let row = rows[run].as_ref()?;
    let gaps = rows.iter().enumerate().filter_map(|(i, other)| {
        let other = other.as_ref()?;
        let gap = other.rect.x - row.rect.right();
        let near = gap >= 0.0 && gap <= BESIDE * row.letter.min(other.letter);
        (near && same_row(&row.rect, &other.rect)).then_some((i, gap))
    });
    let nearest = gaps.min_by(|a, b| a.1.total_cmp(&b.1))?;
    Some(nearest.0)
}

/// The run that `run` goes on in, if it can have been broken where it ends.
fn next(texts: &[Text], rows: &[Option<Row>], run: usize) -> Option<Next> {
    let row = rows[run].as_ref()?;
    let (a, letter) = (row.rect, row.letter);
    let margin = MARGIN * letter;
    let others = || {
        let rows = rows.iter().enumerate().filter(|(i, _)| *i != run);
        rows.filter_map(|(i, row)| Some((i, row.as_ref()?.rect)))
    };
    // The next row starts below this one, or left of it, where the window's
    // text does: other rows start there and reach at least this far.
    let below: Vec<(usize, Rect, f32)> = others()
        .filter_map(|(i, b)| {
            let height = a.height.max(b.height);
            let gap = b.y - a.bottom();
            let near = b.y > a.y && gap > -0.3 * height && gap < BELOW * height;
            let reaches = |r: &Rect| (r.x - b.x).abs() <= margin && r.right() > a.x + margin;
            let below = near
                && b.x <= a.x + margin
                && (b.x >= a.x - margin || others().any(|(_, r)| reaches(&r)));
            below.then_some((i, b, gap))
        })
        .collect();
    let (_, nearest, _) = below.iter().min_by(|a, b| a.2.total_cmp(&b.2))?;
    // What starts where this row does, or else first: a line number may be
    // left of it.
    let row_below = below.iter().filter(|(_, b, _)| same_row(b, nearest));
    let aligned = row_below.clone().find(|(_, b, _)| b.x >= a.x - margin);
    let leftmost = row_below.min_by(|a, b| a.1.x.total_cmp(&b.1.x));
    let (next, b, _) = aligned.or(leftmost)?;
    let edge = others()
        .filter(|(_, r)| r.x >= b.x - margin && r.x < a.right())
        .map(|(_, r)| r.right())
        .fold(a.right(), f32::max);
    // Up to where the next row could have been broken itself has to be too
    // long for this one.
    if a.right() + first_piece(&texts[*next]) <= edge - 0.5 * letter {
        return None;
    }
    let sign = texts[run]
        .chars
        .last()
        .is_some_and(|c| BREAK_AFTER.contains(*c));
    let at_edge = others()
        .filter(|(_, r)| r.x >= b.x - margin && r.x < a.right() && !same_row(r, &a))
        .filter(|(_, r)| (r.right() - a.right()).abs() <= letter)
        .count();
    Some(Next {
        run: *next,
        inside: sign || a.right() + FULL * letter > edge,
        edge,
        slack: FULL * letter,
        sure: a.right() + AT_EDGE * letter > edge && at_edge >= ROWS_AT_EDGE,
    })
}

fn same_row(a: &Rect, b: &Rect) -> bool {
    a.bottom().min(b.bottom()) - a.y.max(b.y) >= 0.5 * a.height.min(b.height)
}

/// How wide the text is up to where a row could be broken: a space or a dash.
fn first_piece(text: &Text) -> f32 {
    let end = text.chars.iter().position(|c| matches!(c, ' ' | '-'));
    // The dash stays in the row.
    let end = end.map_or(text.chars.len(), |k| k + usize::from(text.chars[k] == '-'));
    let last = end.checked_sub(1).and_then(|k| text.from[k]);
    last.map_or(0.0, |(word, i)| {
        let word = text.words[word];
        let letters = word.text.chars().count().max(1) as f32;
        let right = word.rect.x + word.rect.width * (i + 1) as f32 / letters;
        right - text.words[0].rect.x
    })
}

#[cfg(test)]
mod tests {
    use super::super::detect;
    use super::super::testing::{CHAR, key, layout, shifted};
    use super::*;
    use crate::{Line, Reading};

    /// `text` in a code font, from letter `column` of row `row`.
    fn at(column: usize, row: usize, text: &str) -> Line {
        let words: Vec<&str> = text.split(' ').collect();
        let line = layout(&words, CHAR, 15.0 * row as f32);
        shifted(line, CHAR * column as f32)
    }

    fn rows(rows: &[&str]) -> Vec<Line> {
        let rows = rows.iter().enumerate();
        rows.map(|(row, text)| at(0, row, text)).collect()
    }

    /// `lines` in a terminal, which breaks them after `columns` letters.
    fn terminal(columns: usize, lines: &[&str]) -> Vec<Line> {
        let mut broken: Vec<String> = Vec::new();
        for line in lines {
            let letters: Vec<char> = line.chars().collect();
            broken.extend(letters.chunks(columns).map(|row| row.iter().collect()));
        }
        rows(&broken.iter().map(String::as_str).collect::<Vec<_>>())
    }

    fn found_with(lines: Vec<Line>, own_words: &[&str]) -> Vec<String> {
        let reading = Reading {
            lines,
            ..Reading::default()
        };
        let found = detect(&reading, &WordList::new(own_words)).into_iter();
        found.map(|finding| finding.text).collect()
    }

    fn found(lines: Vec<Line>) -> Vec<String> {
        found_with(lines, &[])
    }

    #[test]
    fn a_value_broken_anywhere_is_found() {
        let url = format!("postgres://app:{}@db.example.com:5432/users", key("", 14));
        for (name, value) in [
            ("failed sign-in for ", "lena.fischer@example.com"),
            ("connected to ", "203.0.113.77"),
            ("connected to ", "2001:db8:85a3::8a2e:370:7334"),
            ("GITHUB_TOKEN=", &key("ghp_", 36)),
            ("remote: rejected ", &key("ghp_", 36)),
            ("API_KEY=", &key("", 40)),
            ("API_KEY=", "9c1185a5c5e9fc54612808977ee8f548b2258d31"),
            ("DB_PASSWORD=", "Winter-2026!"),
            ("DATABASE_URL=", &url),
            ("call ", "+1 (415) 555-0132"),
            ("card ", "4111 1111 1111 1111"),
        ] {
            let before = format!("2026-04-07 08:12:55 INFO worker-3 {name}");
            for k in (1..value.len()).step_by(3) {
                let columns = before.len() + k;
                let full = "=".repeat(columns);
                let line = format!("{before}{value} now");
                let found = found(terminal(columns, &[&full, &full, &line, "$ ls"]));
                let text = found.concat().replace('\n', "");
                // A few last letters may as well be a word of their own.
                let whole = value.starts_with(&text) && value.len() - text.len() < 8;
                assert!(
                    found.len() == 1 && whole,
                    "{} | {}: {found:?}",
                    &value[..k],
                    &value[k..]
                );
            }
        }
    }

    #[test]
    fn what_one_row_says_counts_in_the_next() {
        let hex = "3f7a9b2c4d5e6f70".repeat(2);
        for (first, second, value) in [
            (
                "DriverManager.getConnection(url,",
                "\"mei\", \"hunter2-prod\");",
                "hunter2-prod",
            ),
            (
                "INSERT INTO users (name, password) VALUES ('mei',",
                "'hunter2-prod');",
                "hunter2-prod",
            ),
            (
                "https://a.example/b.pdf?X-Amz-Expires=3600&X-Amz-",
                &format!("Signature={hex}"),
                &hex,
            ),
            (
                "https://a.example/login/callback?",
                &format!("code={hex}&state=blue"),
                &hex,
            ),
            // The OCR lost the comma.
            (
                "auth = HTTPBasicAuth(\"mei\"",
                "\"hunter2-prod\")",
                "hunter2-prod",
            ),
            // Nothing but their looks gives these away.
            (
                "I have set your new password for the server to",
                "Winter2026! this morning",
                "Winter2026!",
            ),
            (
                "S3cure!Pass is what you have to use for the",
                "server, not the old one",
                "S3cure!Pass",
            ),
        ] {
            assert_eq!(found(rows(&[first, second])), vec![value], "{first}");
            // The same on one row, which the OCR read in two pieces
            let beside = vec![at(0, 0, first), at(first.len() + 3, 0, second)];
            if !first.ends_with(['-', '?']) {
                assert_eq!(found(beside), vec![value], "{first}");
            }
        }
        let far = vec![at(0, 0, "Server"), at(20, 0, "Winter2026!")];
        assert_eq!(found(far), Vec::<String>::new());
        for (first, second) in [
            ("dana@srv1:~$ sudo passwd", "dana@srv1:~$ exit"),
            (
                "a text about nothing at all, or about",
                "Winter2026! as a name",
            ),
        ] {
            assert_eq!(found(rows(&[first, second])), Vec::<String>::new());
        }
    }

    #[test]
    fn pieces_of_a_row_say_what_a_value_is() {
        for (pieces, value) in [
            (
                &[(0, "{ name: DB_PASSWORD, value:"), (30, "\"Winter2026\" }")][..],
                "Winter2026",
            ),
            (
                &[(0, "\"auth\":"), (10, "\"ZGFuYTpXaW50ZXIyMDI2IQ==\",")],
                "ZGFuYTpXaW50ZXIyMDI2IQ==",
            ),
            (
                &[(0, "define ("), (11, "'AUTH_KEY',"), (32, "'k2h8<Qx9]Tt'")],
                "k2h8<Qx9]Tt",
            ),
            (
                &[
                    (0, "$ curl"),
                    (9, "-u dana:Winter2026"),
                    (30, "https://a.example"),
                ],
                "Winter2026",
            ),
        ] {
            let row = pieces.iter().map(|(column, text)| at(*column, 0, text));
            assert_eq!(found(row.collect()), vec![value], "{pieces:?}");
        }
    }

    #[test]
    fn a_value_goes_on_over_many_rows() {
        // In a terminal, under where its line starts.
        let secret = key("", 200);
        let line = format!("  \"SessionToken\": \"{secret}\",");
        let token = found(terminal(
            48,
            &["$ aws sts get-session-token", &line, "$ ls"],
        ));
        assert_eq!(token.concat().replace('\n', ""), secret);
        assert_eq!(token[0].lines().count(), 5);

        // The second time without its name.
        let value = &secret[..40];
        let lines = terminal(
            44,
            &[
                &format!("$ export API_KEY={value}"),
                "$ echo it is $API_KEY",
                &format!("it is {value}"),
            ],
        );
        let twice = vec![
            format!("{}\n{}", &value[..27], &value[27..]),
            format!("{}\n{}", &value[..38], &value[38..]),
        ];
        assert_eq!(found(lines), twice);

        // Under a line that ends in a sign, and then its first row again.
        let (first, second) = (&secret[..40], &secret[40..60]);
        let mut lines = rows(&[
            "here's the token from the logs:",
            first,
            second,
            "Hiroshi Larsson 3:29 PM",
        ]);
        lines.push(at(0, 6, first));
        assert_eq!(
            found(lines),
            vec![format!("{first}\n{second}"), first.to_string()]
        );

        // Next to its name, and under itself.
        let lines = vec![
            at(0, 0, "Name"),
            at(20, 0, "billing production"),
            at(0, 2, "Secret key"),
            at(20, 2, first),
            at(20, 3, second),
            at(0, 5, "Created"),
            at(20, 5, "7 Apr 2026"),
        ];
        assert_eq!(found(lines), vec![format!("{first}\n{second}")]);

        // Next to line numbers.
        let lines = vec![
            at(0, 0, "11"),
            at(4, 0, "[default]"),
            at(0, 1, "12"),
            at(4, 1, &format!("aws_secret_access_key={first}")),
            at(4, 2, second),
            at(0, 3, "13"),
            at(4, 3, "region=eu-north-1"),
        ];
        assert_eq!(found(lines), vec![format!("{first}\n{second}")]);
    }

    #[test]
    fn a_format_says_where_a_value_ends() {
        // What's on the second row could be a word.
        let web_token = format!("{}.{}.{}", key("eyJ", 33), key("eyJ", 20), key("", 27));
        let bot_token = format!("176396711:AA{}", key("", 29));
        for (first, rest) in [
            (web_token.as_str(), "GQyimitjcSpmtiP4"),
            (&bot_token, "Xbzz"),
            (&key("ghp_", 24), "Production"),
            ("lena.fischer@quartz.example.co", "m"),
            ("lena.fischer@quartz.example.", "org"),
        ] {
            let line = format!("2026-04-07 08:12:55 INFO {first}{rest}");
            let columns = line.len() - rest.len();
            let full = "=".repeat(columns);
            let found = found(terminal(columns, &[&full, &full, &line, "$ ls"]));
            assert_eq!(found, vec![format!("{first}\n{rest}")]);
        }
    }

    #[test]
    fn a_key_goes_on_until_it_has_its_length() {
        for (first, rest) in [
            (key("dop_v1_", 63), "b"),
            (key("ghp_", 33), "pzg"),
            (key("glpat-", 16) + "-", "Ev"),
        ] {
            // Nothing else shows where the edge is.
            let lines = rows(&["Your new token:", &first, rest, "Name"]);
            assert_eq!(found(lines), vec![format!("{first}\n{rest}")]);
        }
        // Where the OCR split the next row in pieces, or lost signs in it.
        let first = key("sk-proj-", 40);
        let mut rest = layout(&["4myi", "UAnz", "fVEgCpZ", "iBRhsL7"], 3.0, 15.0);
        rest.words[0].text = "4myi".into();
        let lines = vec![at(0, 0, &first), rest];
        assert_eq!(
            found(lines),
            vec![format!("{first}\n4myiUAnzfVEgCpZiBRhsL7")]
        );
        let lines = rows(&["rotate it after the demo: glpat-", "Fw5U caxBtw okt4UxNS"]);
        assert_eq!(found(lines), vec!["glpat-\nFw5U caxBtw okt4UxNS"]);
    }

    #[test]
    fn a_dash_at_the_end_of_a_row_is_inside_a_word() {
        let lines = rows(&["server 192.0.2.30 user root pass Summer-", "Breeze-41"]);
        assert_eq!(found(lines), vec!["192.0.2.30", "Summer-\nBreeze-41"]);
        // The OCR lost it, and only a longer row shows where the edge is.
        let first = key("sk-proj-", 30);
        let lines = |rest| rows(&["# a row that is much longer than the others", &first, rest]);
        let both = [&*first, "b2H1oCRMDOn8alM0s"];
        assert_eq!(found(lines(both[1])), both);
        for rest in ["production", "Release42Notes", "2026-04-07T08:12:55Z"] {
            assert_eq!(found(lines(rest)), vec![first.clone()]);
        }
        let public = key("STRIPE_PUBLISHABLE_KEY=pk_live_", 24);
        assert_eq!(found(lines(&public)), vec![first.clone()]);
        let other = key("glpat-", 20);
        assert_eq!(found(lines(&other)), vec![first.clone(), other]);
    }

    #[test]
    fn the_last_digits_are_found_where_rows_are_full() {
        for (before, value, after) in [
            ("ip=", "192.0.2.10", " user=lena"),
            ("{\"phone\":\"", "+14155550128", "\",\"plan\":\"team\"}"),
        ] {
            let line = format!("{before}{value}{after}");
            let columns = before.len() + value.len() - 1;
            let full = "=".repeat(columns);
            let found = found(terminal(columns, &[&full, &full, &line]));
            let (first, last) = value.split_at(value.len() - 1);
            assert_eq!(found, vec![format!("{first}\n{last}")]);
        }
    }

    #[test]
    fn each_of_two_values_goes_on() {
        let (a, b) = (key("", 40), "9c1185a5c5e9fc54612808977ee8f548b2258d31");
        let columns = 45;
        let lines = [format!("SESSION_SECRET={a}"), format!("JWT_SECRET={b}")];
        let lines = [&*lines[0], &lines[1], "PORT=5000"];
        let (a, b) = (a.split_at(columns - 15), b.split_at(columns - 11));
        assert_eq!(
            found(terminal(columns, &lines)),
            vec![format!("{}\n{}", a.0, a.1), format!("{}\n{}", b.0, b.1)]
        );
    }

    #[test]
    fn a_login_is_found_before_its_host() {
        let row = |login: &str| {
            let line = format!("retry 2/5 url=postgres://{login}");
            let full = "=".repeat(line.len());
            // The next row was misread.
            found(rows(&[&full, &full, &line, "kue .41.172.97 : 5U32/users"]))
        };
        let login = format!("app:{}", key("", 12));
        assert_eq!(row(&login), vec![format!("postgres://{login}")]);
        assert_eq!(row("localhost:5432"), Vec::<String>::new());
        assert_eq!(row("localhost:port"), Vec::<String>::new());
    }

    #[test]
    fn a_value_broken_at_a_space_is_found() {
        for (value, own_word) in [
            ("(415) 555-0132", ""),
            ("+44 7700 900123", ""),
            ("4111 1111 1111 1111", ""),
            ("Granite Systems", "granite systems"),
        ] {
            let breaks = value.match_indices(' ').map(|(k, _)| k);
            for k in breaks {
                let (first, rest) = (&value[..k], &value[k + 1..]);
                let lines = rows(&[
                    &format!("Please ask for the invoice from {first}"),
                    &format!("{rest} before Friday, so that we"),
                    "can close the books in time.",
                ]);
                let found = found_with(lines, &[own_word]);
                assert_eq!(found, vec![format!("{first}\n{rest}")]);
            }
        }
        // The name on one row, the value on the next.
        let lines = rows(&[
            "Welcome to the team! Your first password is",
            "correct-horse-9 and you can change it later.",
        ]);
        assert_eq!(found(lines), vec!["correct-horse-9"]);
    }

    #[test]
    fn rows_that_dont_go_on_stay_apart() {
        let token = key("ghp_", 36);
        let set = format!("$ export GITHUB_TOKEN={token}");
        let secret = key("", 40);
        let env = format!("API_KEY={secret}");
        let id = "9c1185a5c5e9fc54612808977ee8f548b2258d319c1185a5c5e9fc54612808ab";
        for (lines, want) in [
            // The next line of a file, a log or a terminal
            (vec![&*set, "$ git push origin main"], vec![&*token]),
            (vec![&env, "DB_HOST=db.example.com"], vec![&secret]),
            (
                vec![&env, "2026-04-07 08:12:55 INFO started"],
                vec![&secret],
            ),
            (vec![&env, "lena@build-7:~/app$ ls"], vec![&secret]),
            (vec![&env, "production settings end here"], vec![&secret]),
            (vec![&env, "#[cfg(windows)]"], vec![&secret]),
            (vec![&env, "ApiClient/11.42.3"], vec![&secret]),
            (vec!["ip=192.0.2.1", "0 errors"], vec!["192.0.2.1"]),
            // Two addresses, one below the other
            (
                vec!["lena@example.com", "max@example.org"],
                vec!["lena@example.com", "max@example.org"],
            ),
            (
                vec!["please write to", "lena@example.com"],
                vec!["lena@example.com"],
            ),
            // Columns of numbers
            (vec!["4111", "1111", "1111", "1111"], vec![]),
            (vec!["415", "555", "0132"], vec![]),
            // Room left for what comes next
            (
                vec![
                    "connected to 203.0.113.",
                    "77 refused",
                    "a row that shows how wide it is",
                ],
                vec![],
            ),
            // A command and what it prints
            (
                vec![
                    "$ docker run -d -e POSTGRES_PASSWORD=Wint3r!2026 postgres:17 now",
                    id,
                ],
                vec!["Wint3r!2026"],
            ),
        ] {
            assert_eq!(found(rows(&lines)), want, "{lines:?}");
        }
        // Code that's cut off at the edge.
        let lines = vec![
            at(0, 0, "impl Session {"),
            at(4, 1, "pub fn rotate(&mut self, token:"),
            at(0, 2, "#[cfg(feature = \"std\")]"),
        ];
        assert_eq!(found(lines), Vec::<String>::new());
        // A window beside another.
        let lines = vec![
            at(0, 0, "connected to 203.0.113."),
            at(30, 0, "Files"),
            at(30, 1, "77 changed"),
        ];
        assert_eq!(found(lines), Vec::<String>::new());
    }
}

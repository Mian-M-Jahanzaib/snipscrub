//! The detect step: rules that mark sensitive text in what the read step
//! found, and the boxes to cover.
//!
//! Rules see one run of text at a time: a line's words, joined with what
//! other passes read right beside them on the same row, after look-alike
//! cleanup (`clean`). Where a row goes on in the next one, they see those
//! together too (`wrap`). `private_key` sees every run, as a key spans many
//! lines. A rule matches a value's shape (a known prefix, a length, the
//! characters it's made of) rather than exact text, so a misread character
//! inside a key doesn't stop it being found (docs/decisions/0008, 0010).
//!
//! One rule per file: `email`, `keys` (keys and tokens with a known format),
//! `private_key`, `ip`, `card`, `iban` (bank accounts), `recovery` (keys of
//! encrypted drives), `id_number`, `phone`, `login` (URLs and connection strings with a
//! password in them), `link` (secrets in links), `one_time` (codes in messages),
//! `named` (secrets that only their name gives away), `noted` (a user and a
//! password noted down together), `command` (passwords given to commands and
//! functions), `insert` (secrets in SQL), `table` (what a column's other
//! cells or its header say is sensitive), `near` (passwords that only their
//! looks and the rest of the line give away) and `word_list` (the user's own
//! words). `between` reads what stands between a name and its value, `looks`
//! judges a value by itself, and `number` reads digits. `again` tells the read
//! step which lines to read again.

pub(crate) mod again;
mod between;
mod card;
mod clean;
mod command;
mod email;
mod formats;
mod iban;
mod id_number;
mod insert;
mod ip;
mod keys;
mod link;
mod login;
mod looks;
mod named;
mod near;
mod noted;
mod number;
mod one_time;
mod phone;
mod private_key;
mod recovery;
mod table;
mod word_list;
mod wrap;

use std::ops::Range;

use crate::{Line, Pass, Reading, Rect, Word};

pub use clean::clean;
pub use word_list::WordList;
use wrap::Wraps;

/// Gaps between two words, in line heights, under which Windows OCR split
/// one piece of text in two: under `TIGHT` always, and under `GLUED` when a
/// symbol sits at the split, as Windows OCR splits glued code (`KEY=value`)
/// at its symbols. A real space in a code font leaves `GLUED` or more.
const TIGHT: f32 = 0.15;
const GLUED: f32 = 0.5;
/// The symbols Windows OCR splits glued text at.
const JOINERS: &[char] = &[
    '@', '.', '=', ':', '/', '_', '-', '+', '%', '&', '?', '#', '~',
];
/// Words of a code line closer than this, in line heights, with no symbol
/// between them were placed by the line model, which saw a space there:
/// Windows OCR's words keep apart.
const TOUCHING: f32 = 0.05;
/// Pieces of a row that different passes read are one run when they're this
/// close, in line heights or in letter widths, whichever is more: a space
/// between two words leaves up to about 0.95 heights, or 1.4 letters in a
/// code font whose letters are wide, and columns are further apart.
const SAME_RUN: f32 = 1.0;
const SAME_RUN_LETTERS: f32 = 1.6;
/// A soft space (see `SOFT`) narrower than this many letters, or than this
/// share of the usual gap on a line of `USUAL_WORDS` words or more, is no
/// space at all but a word cut in two: `fai` `led`.
const CUT_LETTERS: f32 = 0.3;
const CUT_USUAL: f32 = 0.5;
const USUAL_WORDS: usize = 4;
/// In a narrow font, a gap that's at least this share of the usual one is a
/// real space, on a row with this many gaps without a sign beside them (see
/// `Text::narrow`).
const NARROW: f32 = 0.7;
const NARROW_GAPS: usize = 2;
/// The narrowest space between two words, in letter widths. What's nearer to
/// a word is more of it.
const SPACE: f32 = 0.35;
/// Letters so thin that where two passes' pieces of a row meet, one may be
/// the edge of the letter before, read again: `SG` `i.ZRr9`.
const THIN: &[char] = &['i', 'l', '|', '1', 'I', '!'];
/// Put between words closer than `GLUED` with no symbol between them.
/// Windows OCR splits long codes like that, at narrow letters (`sk_l` `ive_`),
/// but a narrow font's real spaces are as wide. The rules for keys read
/// across it; the email rule takes it as a space, unless it's in `cuts`.
const SOFT: char = '\u{2009}';

/// The rules that see one run of text at a time.
const RULES: &[fn(&Text) -> Vec<Match>] = &[
    email::find,
    keys::find,
    ip::find,
    card::find,
    iban::find,
    recovery::find,
    id_number::find,
    phone::find,
    login::find,
    one_time::find,
    named::find,
    noted::find,
    command::find,
    link::find,
];

/// Sensitive text a rule found, and the boxes to cover.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// The rule that found it, such as `email` or `github-token`.
    pub rule: &'static str,
    /// The text it matched after look-alike cleanup, `\n` between lines.
    pub text: String,
    /// The boxes to cover, in image pixels: one for each line the text is
    /// on, or one around a block of lines, such as a private key's.
    pub rects: Vec<Rect>,
}

/// Runs every rule over everything the read step found, and looks for the
/// user's own words.
pub fn detect(reading: &Reading, own_words: &WordList) -> Vec<Finding> {
    let texts = runs(reading);
    let wraps = Wraps::new(&texts);
    let mut hits = private_key::find(&texts, &wraps);
    hits.extend(in_runs(&texts, &wraps, own_words));
    hits.extend(named::find_apart(&texts, &wraps));
    hits.extend(one_time::find_apart(&texts));
    hits.extend(card::find_apart(&texts));
    hits.extend(insert::find(&texts));
    hits.extend(table::find(&texts, &hits));
    hits.extend(named::find_again(&texts, &wraps, &hits));
    findings(&texts, hits)
}

/// What still shows in an image where `hidden` is painted over, given its
/// reading. The rules run as in `detect`, except those that look for a value
/// apart from its name or its column's header: with their values painted
/// over, the names left would each take the next text beside or below them
/// for theirs. So would a name right before a painted box.
pub fn detect_left(reading: &Reading, own_words: &WordList, hidden: &[Finding]) -> Vec<Finding> {
    let texts = runs(reading);
    let wraps = Wraps::new(&texts);
    let mut hits = private_key::find(&texts, &wraps);
    hits.extend(in_runs(&texts, &wraps, own_words));
    hits.retain(|hit| !wrap::named_above(&texts, hit) && !after_hidden(&texts, hit, hidden));
    findings(&texts, hits)
}

/// Whether only a name gives `hit` away, but its value was the text that's
/// `hidden` between the two. What's left of a value starts right at the box.
fn after_hidden(texts: &[Text], hit: &Hit, hidden: &[Finding]) -> bool {
    let (run, chars) = &hit.parts[0];
    let Some(rect) = texts[*run].rect(chars.clone()) else {
        return false;
    };
    let letter = rect.width / chars.len() as f32;
    let next_word = |b: &Rect| {
        let shared = b.bottom().min(rect.bottom()) - b.y.max(rect.y);
        let gap = rect.x - b.right();
        shared >= 0.5 * b.height.min(rect.height) && gap > SPACE * letter && gap < 3.0 * letter
    };
    let mut boxes = hidden.iter().flat_map(|found| &found.rects);
    wrap::by_name(hit.rule) && boxes.any(next_word)
}

/// What the rules find in one run of text. Where none knows a value, `near`
/// goes by its looks.
fn in_run(text: &Text) -> Vec<Match> {
    let mut found: Vec<Match> = RULES.iter().flat_map(|find| find(text)).collect();
    let more = near::find(text, &found);
    found.extend(more);
    found
}

/// What the rules that see one run of text at a time find, in each run and in
/// those that go on in the next row.
fn in_runs(texts: &[Text], wraps: &Wraps, own_words: &WordList) -> Vec<Hit> {
    let mut hits = Vec::new();
    for (run, text) in texts.iter().enumerate() {
        let mut found = in_run(text);
        found.extend(own_words.find(text));
        if let Some((narrow, at)) = text.narrow() {
            let more = in_run(&narrow).into_iter();
            found.extend(more.map(|Match { rule, chars }| Match {
                rule,
                chars: at[chars.start]..at[chars.end - 1] + 1,
            }));
        }
        hits.extend(found.into_iter().map(|found| Hit {
            rule: found.rule,
            parts: vec![(run, found.chars)],
            boxes: None,
        }));
    }
    hits.extend(wrap::find(texts, wraps, &hits, own_words));
    hits
}

fn findings(texts: &[Text], hits: Vec<Hit>) -> Vec<Finding> {
    drop_contained(hits)
        .iter()
        .map(|hit| finding(texts, hit))
        .collect()
}

/// The runs of text the rules read, top to bottom, to check what they saw.
/// A soft space (see `SOFT`) shows as `·`.
pub fn run_texts(reading: &Reading) -> Vec<String> {
    runs(reading)
        .iter()
        .map(|text| {
            text.chars
                .iter()
                .map(|&c| if c == SOFT { '·' } else { c })
                .collect()
        })
        .collect()
}

/// Characters a rule matched in one run of text.
struct Match {
    rule: &'static str,
    chars: Range<usize>,
}

/// What a rule matched: characters in one run of text or more.
struct Hit {
    rule: &'static str,
    /// (index of the run, its characters), in reading order.
    parts: Vec<(usize, Range<usize>)>,
    /// The boxes to cover, if not the parts' own boxes.
    boxes: Option<Vec<Rect>>,
}

/// One run of text after look-alike cleanup, and where each character came
/// from.
#[derive(Default)]
struct Text<'a> {
    words: Vec<&'a Word>,
    /// The cleaned characters. Words are joined by a space, by `SOFT`, or by
    /// nothing where the OCR split glued text (see `join`).
    chars: Vec<char>,
    /// For each character, its word and its place in the word; `None` for a
    /// space put between words.
    from: Vec<Option<(usize, usize)>>,
    /// Thin letters starting a piece that touches the one before (see
    /// `THIN`), which the rules for keys may skip.
    stray: Vec<usize>,
    /// The soft spaces too narrow to be one (see `CUT_LETTERS`).
    cuts: Vec<usize>,
}

impl<'a> Text<'a> {
    /// The text of `pieces`: lines on one row, left to right, each starting
    /// where the one before ends or a little after.
    fn new(pieces: &[&'a Line]) -> Self {
        let mut text = Text::default();
        let words = pieces.iter().flat_map(|line| &line.words);
        let height = words.map(|word| word.rect.height).fold(0.0, f32::max);
        // The last word, and which piece it's in.
        let mut before: Option<(&Word, usize)> = None;
        for (p, line) in pieces.iter().enumerate() {
            let usual = usual_gap(line);
            for word in &line.words {
                let mut skip = 0;
                if let Some((last, piece)) = before {
                    let same_line = piece == p;
                    match join(last, word, same_line.then_some(line.pass), height) {
                        Join::Glued if !same_line => {
                            skip = read_twice(last, word);
                            if skip == 0 && thin_start(last, word) {
                                text.stray.push(text.chars.len());
                            }
                        }
                        Join::Glued => {}
                        Join::Soft => {
                            if same_line && cut(last, word, usual) {
                                text.cuts.push(text.chars.len());
                            }
                            text.space(SOFT);
                        }
                        Join::Space => text.space(' '),
                    }
                }
                let w = text.words.len();
                text.words.push(word);
                let c: Vec<char> = word.text.chars().collect();
                for (i, &ch) in c.iter().enumerate().skip(skip) {
                    // The OCR reads a `:` as `•.` at times. `•••.` is a mask.
                    let colon =
                        |k: usize| k > 0 && c[k..].starts_with(&['•', '.']) && c[k - 1] != '•';
                    if i > 0 && colon(i - 1) {
                        continue;
                    }
                    text.chars.push(if colon(i) { ':' } else { clean(ch) });
                    text.from.push(Some((w, i)));
                }
                before = Some((word, p));
            }
        }
        clean::latin(&mut text.chars);
        text
    }

    fn space(&mut self, c: char) {
        self.chars.push(c);
        self.from.push(None);
    }

    /// Puts the text of `next`, a row further down, after this one's.
    fn append(&mut self, next: &Text<'a>) {
        let (words, chars) = (self.words.len(), self.chars.len());
        let from = next.from.iter();
        self.from
            .extend(from.map(|from| from.map(|(word, i)| (words + word, i))));
        self.words.extend(&next.words);
        self.chars.extend(&next.chars);
        self.stray.extend(next.stray.iter().map(|k| chars + k));
        self.cuts.extend(next.cuts.iter().map(|k| chars + k));
    }

    /// This text with a space in every gap that's about as wide as the row's
    /// usual one, and for each of its characters the one here. The narrow
    /// fonts of windows and messages have no wider spaces, and next to a sign
    /// they were taken for none: `Password` `for` `Mei:` `hunter2`. `None` if
    /// there's no such gap.
    fn narrow(&self) -> Option<(Text<'a>, Vec<usize>)> {
        let mut gaps = vec![None; self.chars.len()];
        let mut last = None;
        for (k, from) in self.from.iter().enumerate() {
            let Some((word, _)) = *from else { continue };
            if let Some(last) = last.replace(word).filter(|last| *last != word) {
                let gap = self.words[word].rect.x - self.words[last].rect.right();
                gaps[k] = Some(gap);
            }
        }
        // Gaps without a sign beside them are spaces most of the time.
        let apart = |k: &usize| matches!(self.chars[k - 1], ' ' | SOFT);
        let known = (1..gaps.len()).filter(apart).filter_map(|k| gaps[k]);
        let mut known: Vec<f32> = known.collect();
        known.sort_by(f32::total_cmp);
        let usual = *known
            .get(known.len() / 2)
            .filter(|_| known.len() >= NARROW_GAPS)?;
        let gap = |k: usize| gaps.get(k).copied().flatten();
        let wide = |k: usize| gap(k).is_some_and(|gap| gap >= NARROW * usual);
        let mut narrow = Text {
            words: self.words.clone(),
            ..Text::default()
        };
        let mut at = Vec::new();
        let mut changed = false;
        for (k, &c) in self.chars.iter().enumerate() {
            if wide(k) && !apart(&k) {
                narrow.space(' ');
                at.push(k);
                changed = true;
            }
            if self.stray.contains(&k) {
                narrow.stray.push(narrow.chars.len());
            }
            let soft = c == SOFT && wide(k + 1);
            if self.cuts.contains(&k) && !soft {
                narrow.cuts.push(narrow.chars.len());
            }
            narrow.chars.push(if soft { ' ' } else { c });
            narrow.from.push(self.from[k]);
            at.push(k);
            changed |= soft;
        }
        changed.then_some((narrow, at))
    }

    /// The characters in `range`, soft spaces left out.
    fn string(&self, range: Range<usize>) -> String {
        self.chars[range].iter().filter(|&&c| c != SOFT).collect()
    }

    /// The box around the run's words.
    fn bounds(&self) -> Option<Rect> {
        self.words.iter().map(|w| w.rect).reduce(|a, b| a.union(&b))
    }

    /// The ranges of the pieces between spaces. Soft spaces don't split.
    fn tokens(&self) -> Vec<Range<usize>> {
        let mut tokens = Vec::new();
        let mut start = None;
        for (k, &c) in self.chars.iter().enumerate() {
            match (c == ' ', start) {
                (false, None) => start = Some(k),
                (true, Some(s)) => {
                    tokens.push(s..k);
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(s) = start {
            tokens.push(s..self.chars.len());
        }
        tokens
    }

    /// The box to cover for the characters in `range`: the parts of the
    /// words they're in, and the gaps between those words.
    fn rect(&self, range: Range<usize>) -> Option<Rect> {
        let mut covered: Option<Rect> = None;
        let mut k = range.start;
        while k < range.end {
            if let Some((word, first)) = self.from[k] {
                let mut last = first;
                while k + 1 < range.end {
                    match self.from[k + 1] {
                        Some((w, i)) if w == word => {
                            last = i;
                            k += 1;
                        }
                        _ => break,
                    }
                }
                let part = part(self.words[word], first, last);
                covered = Some(covered.map_or(part, |c| c.union(&part)));
            }
            k += 1;
        }
        covered
    }

    /// Where character `k` starts, taking the characters of its word as
    /// equally wide.
    fn char_x(&self, k: usize) -> Option<f32> {
        let (word, i) = self.from.get(k).copied().flatten()?;
        let word = self.words[word];
        let count = word.text.chars().count().max(1);
        Some(word.rect.x + word.rect.width * i as f32 / count as f32)
    }
}

/// The runs of text the rules read: each line, joined with the lines other
/// passes read right beside it on the same row, as they can cut a word in
/// two. Top to bottom, then left to right.
fn runs(reading: &Reading) -> Vec<Text<'_>> {
    let mut pieces: Vec<(&Line, Rect)> = reading
        .lines
        .iter()
        .filter_map(|line| {
            let bounds = line
                .words
                .iter()
                .map(|w| w.rect)
                .reduce(|a, b| a.union(&b))?;
            Some((line, bounds))
        })
        .collect();
    pieces.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    // Each run's pieces, and the box of the last piece, reaching as far
    // right as any piece of the run.
    let mut runs: Vec<(Vec<&Line>, Rect)> = Vec::new();
    for (line, rect) in pieces {
        let letter = letter_width(line);
        let carried_on = runs.iter_mut().find(|(run, end)| {
            let narrower = run
                .last()
                .map_or(letter, |last| letter_width(last).min(letter));
            beside(end, &rect, narrower)
        });
        match carried_on {
            Some((run, end)) => {
                run.push(line);
                let right = end.right().max(rect.right());
                *end = Rect {
                    width: right - rect.x,
                    ..rect
                };
            }
            None => runs.push((vec![line], rect)),
        }
    }
    let mut texts: Vec<Text> = runs.iter().map(|(run, _)| Text::new(run)).collect();
    let top_left = |t: &Text| t.bounds().map_or((0.0, 0.0), |b| (b.y, b.x));
    texts.sort_by(|a, b| {
        top_left(a)
            .partial_cmp(&top_left(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    texts
}

/// Whether a line in box `b` carries on the text of the line in box `a`:
/// mostly at the same height, starting less than a space's width (see
/// `SAME_RUN`) after it ends, or before it ends, where the two overlap.
/// `letter` is how wide the letters of the narrower of the two are.
fn beside(a: &Rect, b: &Rect, letter: f32) -> bool {
    let shared = a.bottom().min(b.bottom()) - a.y.max(b.y);
    let space = (SAME_RUN * a.height.max(b.height)).max(SAME_RUN_LETTERS * letter);
    shared >= 0.5 * a.height.min(b.height) && b.x > a.x && b.x - a.right() < space
}

/// How wide a letter of `line` is on average.
fn letter_width(line: &Line) -> f32 {
    let width: f32 = line.words.iter().map(|w| w.rect.width).sum();
    let letters: usize = line.words.iter().map(|w| w.text.chars().count()).sum();
    width / letters.max(1) as f32
}

/// The usual gap between the words of `line`, if there are enough to tell.
fn usual_gap(line: &Line) -> Option<f32> {
    let mut gaps: Vec<f32> = line
        .words
        .windows(2)
        .map(|w| w[1].rect.x - w[0].rect.right())
        .collect();
    gaps.sort_by(f32::total_cmp);
    (line.words.len() >= USUAL_WORDS).then(|| gaps[gaps.len() / 2])
}

/// Whether the gap between `a` and `b` is too narrow for a space (see
/// `CUT_LETTERS`), on a line where gaps are usually `usual` wide.
fn cut(a: &Word, b: &Word, usual: Option<f32>) -> bool {
    let gap = b.rect.x - a.rect.right();
    let letters = a.text.chars().count() + b.text.chars().count();
    let letter = (a.rect.width + b.rect.width) / letters.max(1) as f32;
    gap < CUT_LETTERS * letter || usual.is_some_and(|usual| gap < CUT_USUAL * usual)
}

/// How two words, read one after the other on a row, join up.
enum Join {
    Glued,
    Soft,
    Space,
}

/// How words `a` and `b` join up. `line` is the pass of the line holding
/// both, if one does, and `row` how high the highest word of their row is.
fn join(a: &Word, b: &Word, line: Option<Pass>, row: f32) -> Join {
    // The line model put its spaces where it saw them.
    if line == Some(Pass::Model) {
        return Join::Space;
    }
    // A dash on its own separates things, as in `Inbox - Mail`.
    if lone_dash(a) || lone_dash(b) {
        return Join::Space;
    }
    // Beside a dot, the two may both be low: `lena@example` `.` `com`.
    let dot = a.text == "." || b.text == ".";
    let height = if dot {
        row
    } else {
        a.rect.height.max(b.rect.height)
    };
    let gap = (b.rect.x - a.rect.right()) / height;
    let joiner = |c: Option<char>| c.is_some_and(|c| JOINERS.contains(&clean(c)));
    let symbol = joiner(a.text.chars().last()) || joiner(b.text.chars().next());
    if line == Some(Pass::CodeLine) && gap < TOUCHING && !symbol {
        Join::Space
    } else if gap < TIGHT || (gap < GLUED && symbol) {
        Join::Glued
    } else if gap < GLUED {
        Join::Soft
    } else {
        Join::Space
    }
}

fn lone_dash(word: &Word) -> bool {
    let mut chars = word.text.chars().map(clean);
    chars.next() == Some('-') && chars.next().is_none()
}

/// How many characters `b` starts with that end `a` too, as two passes both
/// read what's where their pieces of a row overlap: `example.` `.org`,
/// `10.200.0.` `.0.194`. A letter or digit by itself may well be there twice.
fn read_twice(a: &Word, b: &Word) -> usize {
    let overlap = a.rect.right() - b.rect.x;
    if overlap <= 0.0 {
        return 0;
    }
    let [a_text, b_text] = [a, b].map(|word| word.text.chars().map(clean).collect::<Vec<_>>());
    let letters = overlap * a_text.len() as f32 / a.rect.width;
    let same = |n: &usize| a_text.ends_with(&b_text[..*n]);
    let there = |n: &usize| (letters - *n as f32).abs() <= 1.0;
    let sign = |n: &usize| *n == 1 && !b_text[0].is_alphanumeric();
    (1..=b_text.len())
        .rev()
        .find(|n| same(n) && (sign(n) || *n > 1 && there(n)))
        .unwrap_or(0)
}

/// Whether `b` starts with a thin letter right where `a` ends (see `THIN`).
fn thin_start(a: &Word, b: &Word) -> bool {
    let height = a.rect.height.max(b.rect.height);
    let touching = b.rect.x - a.rect.right() < TIGHT * height;
    let first = b.text.chars().next().map(clean);
    let before = a.text.chars().last().map(clean);
    touching
        && first.is_some_and(|c| THIN.contains(&c))
        && before.is_some_and(char::is_alphanumeric)
}

/// The part of `word`'s box that holds its characters `first..=last`. The
/// OCR doesn't say where each character is, so this takes them as equally
/// wide and goes half a character further on each side it cuts.
fn part(word: &Word, first: usize, last: usize) -> Rect {
    let count = word.text.chars().count();
    let char_width = word.rect.width / count.max(1) as f32;
    let x0 = if first == 0 {
        word.rect.x
    } else {
        word.rect.x + char_width * (first as f32 - 0.5)
    };
    let x1 = if last + 1 >= count {
        word.rect.right()
    } else {
        word.rect.x + char_width * (last as f32 + 1.5)
    };
    Rect {
        x: x0,
        width: x1 - x0,
        ..word.rect
    }
}

/// Drops hits that lie wholly inside another, such as a key-shaped piece of
/// a longer token, so each piece of text is reported once.
fn drop_contained(hits: Vec<Hit>) -> Vec<Hit> {
    let inside = |a: &Hit, b: &Hit| {
        a.parts.iter().all(|(run, r)| {
            b.parts
                .iter()
                .any(|(other, s)| other == run && s.start <= r.start && r.end <= s.end)
        })
    };
    let size = |h: &Hit| h.parts.iter().map(|(_, r)| r.len()).sum::<usize>();
    let keep: Vec<bool> = hits
        .iter()
        .enumerate()
        .map(|(i, hit)| {
            !hits.iter().enumerate().any(|(j, other)| {
                j != i
                    && inside(hit, other)
                    && (size(other) > size(hit) || (size(other) == size(hit) && j < i))
            })
        })
        .collect();
    hits.into_iter()
        .zip(keep)
        .filter_map(|(hit, keep)| keep.then_some(hit))
        .collect()
}

fn finding(texts: &[Text], hit: &Hit) -> Finding {
    let text = hit
        .parts
        .iter()
        .map(|(run, r)| texts[*run].string(r.clone()))
        .collect::<Vec<_>>()
        .join("\n");
    let rects = hit.boxes.clone().unwrap_or_else(|| {
        hit.parts
            .iter()
            .filter_map(|(run, r)| texts[*run].rect(r.clone()))
            .collect()
    });
    Finding {
        rule: hit.rule,
        text,
        rects,
    }
}

/// Lines to test rules on.
#[cfg(test)]
mod testing {
    use crate::{Line, Pass, Rect, Word};

    /// Every character is this wide; every line is 10 px high.
    pub const CHAR: f32 = 6.0;

    /// A line of words a real space apart, at the top of the image.
    pub fn spaced(words: &[&str]) -> Line {
        layout(words, 8.0, 0.0)
    }

    /// A line of words 3 px apart, as Windows OCR splits glued code.
    pub fn glued(words: &[&str]) -> Line {
        layout(words, 3.0, 0.0)
    }

    /// A line of words `gap` px apart, `y` px from the top.
    pub fn layout(words: &[&str], gap: f32, y: f32) -> Line {
        let mut x = 0.0;
        let words = words
            .iter()
            .map(|text| {
                let width = CHAR * text.chars().count() as f32;
                let word = Word {
                    text: text.to_string(),
                    rect: Rect {
                        x,
                        y,
                        width,
                        height: 10.0,
                    },
                };
                x += width + gap;
                word
            })
            .collect();
        Line {
            words,
            pass: Pass::First,
        }
    }

    /// `line` moved `dx` px to the right.
    pub fn shifted(mut line: Line, dx: f32) -> Line {
        for word in &mut line.words {
            word.rect.x += dx;
        }
        line
    }

    /// `line` moved `dy` px down.
    pub fn lowered(mut line: Line, dy: f32) -> Line {
        for word in &mut line.words {
            word.rect.y += dy;
        }
        line
    }

    /// A key-shaped string, built at run time so that no secret scanner
    /// finds a key in the source: `prefix` and then `len` letters and digits.
    pub fn key(prefix: &str, len: usize) -> String {
        let body: String = "AbCd2345EfGh6789".chars().cycle().take(len).collect();
        format!("{prefix}{body}")
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{CHAR, glued, layout, lowered, shifted, spaced};
    use super::*;

    fn text_of(line: &Line) -> String {
        Text::new(&[line]).chars.iter().collect()
    }

    #[test]
    fn words_split_at_a_symbol_join_up_and_real_spaces_stay() {
        assert_eq!(text_of(&glued(&["KEY", "=", "value"])), "KEY=value");
        assert_eq!(
            text_of(&glued(&["lena", "@example.com"])),
            "lena@example.com"
        );
        assert_eq!(text_of(&spaced(&["KEY", "=", "value"])), "KEY = value");
        // Close, but letters on both sides: a code split at a narrow letter,
        // or a space in a narrow font.
        assert_eq!(text_of(&glued(&["sk_l", "ive"])), "sk_l\u{2009}ive");
    }

    #[test]
    fn the_line_models_spaces_and_lone_dashes_stay_apart() {
        let mut line = glued(&["To:", "lena@example.com"]);
        line.pass = Pass::Model;
        assert_eq!(text_of(&line), "To: lena@example.com");
        assert_eq!(
            text_of(&glued(&["Inbox", "-", "lena@example.com", "-", "Mail"])),
            "Inbox - lena@example.com - Mail"
        );
    }

    #[test]
    fn pieces_of_a_row_read_apart_join_up() {
        // The line model read the end of a row that Windows OCR read the
        // start of, cutting a word in two. Far to the right is another run.
        let start = layout(&["KEY=sk_l"], 8.0, 0.0);
        let mut end = shifted(layout(&["ive_abc", "x"], 8.0, 1.0), 8.0 * CHAR + 1.0);
        end.pass = Pass::Model;
        let far = shifted(layout(&["Saved"], 8.0, 0.0), 500.0);
        // Two passes that both read the dot where their pieces overlap.
        let address = layout(&["lena@example."], 8.0, 30.0);
        let tld = shifted(layout(&[".org"], 8.0, 30.0), 12.0 * CHAR);
        // And more of the text.
        let address_start = layout(&["ip=10.200.0."], 8.0, 90.0);
        let address_end = shifted(layout(&[".0.194", "ok"], 8.0, 90.0), 9.0 * CHAR);
        // A dot by itself, before letters that are all low.
        let name = layout(&["max@example"], 8.0, 60.0);
        let mut com = shifted(layout(&[".", "com"], 4.0, 60.0), 11.0 * CHAR + 4.0);
        for (word, height) in com.words.iter_mut().zip([2.0, 5.0]) {
            word.rect.y += word.rect.height - height;
            word.rect.height = height;
        }
        let reading = Reading {
            lines: vec![
                far,
                tld,
                end,
                com,
                address,
                name,
                start,
                address_end,
                address_start,
            ],
            ..Reading::default()
        };
        assert_eq!(
            run_texts(&reading),
            vec![
                "KEY=sk_live_abc x",
                "Saved",
                "lena@example.org",
                "max@example.com",
                "ip=10.200.0.194 ok",
            ]
        );
    }

    #[test]
    fn a_bullet_and_a_dot_are_a_colon() {
        let line = spaced(&["pw•.", "5432•.5432", "•••.", "•.", "•.NET"]);
        assert_eq!(text_of(&line), "pw: 5432:5432 •••. •. •.NET");
    }

    #[test]
    fn a_narrow_fonts_spaces_are_spaces() {
        let narrow = |words: &[&str]| {
            let line = glued(words);
            let text = Text::new(&[&line]);
            let narrow = text.narrow();
            narrow.map(|(text, _)| text.chars.iter().collect::<String>())
        };
        assert_eq!(
            narrow(&["Password", "for", "our", "Mei:", "hunter2"]).as_deref(),
            Some("Password for our Mei: hunter2")
        );
        // Too few gaps to tell
        assert_eq!(narrow(&["Password:", "hunter2"]), None);
        // The others are wider.
        let mut line = spaced(&["on", "12:30:", "dana", "is", "here"]);
        for word in &mut line.words[2..] {
            word.rect.x -= 5.0;
        }
        assert!(Text::new(&[&line]).narrow().is_none());

        let found = |words: &[&str]| -> Vec<String> {
            let reading = Reading {
                lines: vec![glued(words)],
                ..Reading::default()
            };
            let found = detect(&reading, &WordList::default());
            found.into_iter().map(|found| found.text).collect()
        };
        for (words, password) in [
            (
                "use RapidRiver5657 as the password for now",
                "RapidRiver5657",
            ),
            ("Password for our Mei: hunter2-prod", "hunter2-prod"),
            ("login is fatima / MightyMaple1114", "MightyMaple1114"),
            ("for user sofia, pass _WNHjwf6EXrRMm", "_WNHjwf6EXrRMm"),
        ] {
            let words: Vec<&str> = words.split(' ').collect();
            assert_eq!(found(&words), vec![password], "{words:?}");
        }
    }

    #[test]
    fn look_alikes_are_cleaned_in_the_text() {
        assert_eq!(
            text_of(&spaced(&["granite—systems", "2Ø26"])),
            "granite-systems 2026"
        );
    }

    #[test]
    fn finds_what_windows_reads_in_other_languages() {
        for (words, value) in [
            // Chinese, where each sign is a word of its own
            ("from 192 ． 168 ． 20 ． 158", "192 . 168 . 20 . 158"),
            ("call + 1 一 303 一 555 一 0154", "1 - 303 - 555 - 0154"),
            // Russian and Greek
            ("write to dana@ехатрlе.сот", "dana@example.com"),
            ("ping 2Θ3.Θ.113.68", "203.0.113.68"),
        ] {
            let words: Vec<&str> = words.split(' ').collect();
            let reading = Reading {
                lines: vec![spaced(&words)],
                ..Reading::default()
            };
            let found = detect(&reading, &WordList::default());
            let found: Vec<String> = found.into_iter().map(|found| found.text).collect();
            assert_eq!(found, vec![value], "{words:?}");
        }
    }

    #[test]
    fn a_box_covers_whole_words_and_cut_ones_with_a_margin() {
        let line = spaced(&["Token", "KEY=abcdef"]);
        let text = Text::new(&[&line]);
        let word = line.words[1].rect;
        // "abcdef" is the end of the second word, from its fifth character.
        let cut = text.rect(10..16).unwrap();
        assert_eq!(cut.x, word.x + CHAR * 3.5);
        assert_eq!(cut.right(), word.right());
        // Both words, and the space between them.
        let both = text.rect(0..16).unwrap();
        assert_eq!((both.x, both.right()), (0.0, word.right()));
        assert!(text.rect(5..6).is_none(), "the space alone has no box");
    }

    #[test]
    fn tokens_are_the_space_separated_pieces() {
        let line = spaced(&["12", "MIIE", "x"]);
        assert_eq!(Text::new(&[&line]).tokens(), vec![0..2, 3..7, 8..9]);
        // A soft space doesn't split a piece.
        let line = glued(&["MII", "Ex"]);
        assert_eq!(Text::new(&[&line]).tokens(), vec![0..6]);
    }

    #[test]
    fn detect_reports_what_matched_and_where() {
        let reading = Reading {
            lines: vec![spaced(&["Mail", "lena@example.com", "today"])],
            ..Reading::default()
        };
        let found = |words: &[&str]| detect(&reading, &WordList::new(words));
        let email = Finding {
            rule: "email",
            text: "lena@example.com".into(),
            rects: vec![reading.lines[0].words[1].rect],
        };
        assert_eq!(found(&[]), vec![email.clone()]);
        // The user's own words come on top.
        let own = Finding {
            rule: "own-word",
            text: "today".into(),
            rects: vec![reading.lines[0].words[2].rect],
        };
        assert_eq!(found(&["Today", "lena"]), vec![email, own]);
    }

    #[test]
    fn a_name_whose_value_is_painted_over_takes_no_other() {
        let below = |line| lowered(line, 15.0);
        let rules = |found: Vec<Finding>| found.iter().map(|f| f.rule).collect::<Vec<_>>();
        let none = WordList::default();
        for lines in [
            vec![
                spaced(&["Bearer"]),
                below(spaced(&["build-7f3a9c5e7b1d"])),
                below(shifted(spaced(&["lena@example.com"]), 300.0)),
            ],
            // At the end of a full row
            vec![
                spaced(&["08:12:55", "Authorization:", "Bearer"]),
                below(spaced(&["build-7f3a9c5e7b1d", "lena@example.com"])),
            ],
        ] {
            let reading = Reading {
                lines,
                ..Reading::default()
            };
            assert_eq!(rules(detect(&reading, &none)), vec!["email", "secret"]);
            assert_eq!(rules(detect_left(&reading, &none, &[])), vec!["email"]);
        }
    }

    #[test]
    fn the_word_after_a_painted_password_is_not_one() {
        let line = spaced(&["zip", "-P", "swordfish", "files.zip", "a.txt"]);
        let reading = |line: Line| Reading {
            lines: vec![line],
            ..Reading::default()
        };
        let none = WordList::default();
        let found = detect(&reading(line.clone()), &none);
        let texts = |found: &[Finding]| -> Vec<String> {
            found.iter().map(|found| found.text.clone()).collect()
        };
        assert_eq!(texts(&found), vec!["swordfish"]);
        // Painted over, and nothing of it left
        let mut painted = line.clone();
        painted.words.remove(2);
        assert_eq!(
            texts(&detect_left(&reading(painted), &none, &found)),
            Vec::<String>::new()
        );
        // The end of it still shows.
        let mut painted = line;
        let rest = &mut painted.words[2];
        rest.text = "ordfish".into();
        rest.rect.x += 2.0 * CHAR;
        rest.rect.width -= 2.0 * CHAR;
        let mut short = found.clone();
        short[0].rects[0].width = 2.0 * CHAR;
        assert_eq!(
            texts(&detect_left(&reading(painted), &none, &short)),
            vec!["ordfish"]
        );
    }

    /// A rule that panics leaves a screenshot uncleaned, so no text may make
    /// one do that. The pages are random, but the same in every run.
    #[test]
    fn no_text_makes_the_rules_panic() {
        const PAGES: u64 = 100;
        #[rustfmt::skip]
        const PARTS: &[&str] = &[
            "password", "Password for", "token", "API_KEY", "auth", "Basic", "secret (", "name", "value", "user",
            "login", "define(", "mysql", "-p", "curl", "-u", "echo", "| passwd", "INSERT INTO users (", ") VALUES (",
            "https://", "?sig=", "/reset-password/", "@", "a.example", "dana", "Winter2026!", "k2h8Qx9Tt", "hunter2",
            "ZGFuYTpXaW50ZXIyMDI2IQ==", "BEGIN RSA PRIVATE KEY-----", "sk_live_", "eyJhbGciOi", "192.168.", "10.0",
            "+44 20", "(212)", "555-0142", "4111 1111", "0", "7", "l", "é", "密码", "•", "—", "¯", "“", "\"", "'", "`",
            "=", ":", ";", ",", ".", "-", "_", "/", "\\", "(", ")", "[", "{", "}", "<", ">", "$", "%", "#", "!", "*", "&", "|", " ",
        ];
        for page in 0..PAGES {
            let mut state = page + 1;
            let mut pick = |n: usize| {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                (state >> 33) as usize % n
            };
            let mut lines = Vec::new();
            for row in 0..pick(6) {
                let mut x = [0.0, 0.0, 40.0, 200.0][pick(4)];
                let y = row as f32 * [15.0, 15.0, 4.0][pick(3)];
                let mut line = layout(&[], 0.0, y);
                line.pass = [Pass::First, Pass::Second, Pass::Model][pick(3)];
                for _ in 0..pick(10) {
                    let text: String = (0..1 + pick(4)).map(|_| PARTS[pick(PARTS.len())]).collect();
                    let mut word = shifted(layout(&[&text], 0.0, y), x).words.remove(0);
                    word.rect.width *= [1.0, 1.0, 0.6][pick(3)];
                    x = word.rect.right() + [-6.0, 0.0, 1.5, 3.0, 5.0, 8.0, 30.0][pick(7)];
                    line.words.push(word);
                }
                lines.push(line);
            }
            let reading = Reading {
                lines,
                ..Reading::default()
            };
            println!("page {page}: {:?}", run_texts(&reading));
            let own_words = WordList::new(["dana", "Quartz Labs"]);
            let found = detect(&reading, &own_words);
            assert!(
                found
                    .iter()
                    .all(|found| !found.text.is_empty() && !found.rects.is_empty())
            );
            detect_left(&reading, &own_words, &found);
        }
    }

    #[test]
    fn a_hit_inside_another_is_dropped() {
        let hit = |line, chars: Range<usize>| Hit {
            rule: "test",
            parts: vec![(line, chars)],
            boxes: None,
        };
        let kept = drop_contained(vec![
            hit(0, 2..5),
            hit(0, 0..10),
            hit(1, 2..5),
            hit(0, 0..10),
        ]);
        let parts: Vec<_> = kept.iter().map(|h| h.parts[0].clone()).collect();
        assert_eq!(parts, vec![(0, 0..10), (1, 2..5)]);
    }
}

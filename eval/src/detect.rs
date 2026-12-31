//! `snipscrub-eval detect`: how well the rules (the detect step) do on the
//! readings an `ocr` run saved. For each labeled value: how much of its box
//! the rules' boxes cover. For each thing the rules marked: whether it lies
//! on labeled text, on a look-alike that should have been left alone, or
//! somewhere else.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::time::Instant;

use anyhow::{Result, bail};
use snipscrub_core::detect::{Finding, WordList, detect, run_texts};
use snipscrub_core::{Reading, Rect};

use crate::{FLAGGED, Record, Span, covered_share, in_v01, load_records, pages, saved};

/// Labels the rules are meant to find so far (ScreenLeak labels keys with a
/// known format `secret`).
pub const RULED: &[&str] = &[
    "private_email",
    "api_key",
    "jwt",
    "private_key",
    "secret",
    "ip_address",
    "card_number",
    "private_phone",
    "password",
    "env_secret",
    "db_url",
];
/// A labeled value counts as found when the rules' boxes cover at least this
/// share of its width...
const FOUND: f32 = 0.5;
/// ...and as covered from this share up.
pub const COVERED: f32 = 0.9;
/// A mark lies on a value when this share of the smaller of the two (one
/// of the mark's boxes, or the value's) is where they overlap.
const ON: f32 = 0.25;
/// Marks reaching past labeled text by more than this many line heights
/// (about two characters) are listed.
const PAST: f32 = 1.0;
/// Rows each list in the report shows at most.
pub const LIST: usize = 80;

#[derive(Default)]
struct LabelScore {
    values: usize,
    found: usize,
    covered: usize,
    coverage_sum: f64,
}

#[derive(Default)]
struct RuleScore {
    marks: usize,
    on_values: usize,
    on_look_alikes: usize,
    elsewhere: usize,
}

/// A labeled value the rules didn't cover well.
struct Miss {
    image: String,
    label: String,
    text: String,
    coverage: f32,
    /// Whether the read step flagged its area for review.
    flagged: bool,
    read: String,
}

/// Something the rules marked, worth a look.
struct Mark {
    image: String,
    rule: &'static str,
    text: String,
    note: String,
}

#[derive(Default)]
struct Score {
    images: usize,
    labels: BTreeMap<String, LabelScore>,
    /// Values given to the user's word list, and those it found.
    own_words: usize,
    own_found: usize,
    own_misses: Vec<Miss>,
    rules: BTreeMap<&'static str, RuleScore>,
    misses: Vec<Miss>,
    on_look_alikes: Vec<Mark>,
    elsewhere: Vec<Mark>,
    past: Vec<Mark>,
    without_box: usize,
    cut: usize,
    /// Rows of values that wrap, the first of each and the ones after it: how
    /// many there are, and how many are covered.
    wrapped: [(usize, usize); 2],
    ms: Vec<f64>,
}

pub fn run(data: &Path, out: &Path, scale: f32, model: bool, show: Option<&str>) -> Result<()> {
    let records = load_records(data)?;
    let readings = saved::load(&saved::path(out, data, scale, model))?;
    if let Some(id) = show {
        return print_image(&records, &readings, id);
    }
    let mut score = Score::default();
    for record in &records {
        let Some(reading) = readings.get(&record.id) else {
            bail!(
                "the saved readings have nothing for {}: run `ocr` again",
                record.id
            );
        };
        let started = Instant::now();
        let findings = detect(reading, &WordList::default());
        score.ms.push(started.elapsed().as_secs_f64() * 1000.0);
        score.add(record, reading, &findings);
        score.add_own_words(record, reading);
    }

    let name = saved::run_name(data, scale, model);
    let report_path = out.join(format!("detect-{name}.md"));
    fs::write(&report_path, score.report(&name))?;
    print!("{}", score.summary(&name));
    println!("\nFull report: {}", report_path.display());
    Ok(())
}

/// What the rules saw and marked in one image, and what's labeled there.
fn print_image(records: &[Record], readings: &BTreeMap<String, Reading>, id: &str) -> Result<()> {
    let (Some(record), Some(reading)) = (records.iter().find(|r| r.id == id), readings.get(id))
    else {
        bail!("no image {id} in the labels and saved readings");
    };
    println!("Text the rules read (· is a soft space):");
    for text in run_texts(reading) {
        println!("  {text}");
    }
    println!("\nMarked:");
    for finding in detect(reading, &WordList::default()) {
        let boxes: Vec<String> = finding.rects.iter().map(format_rect).collect();
        println!(
            "  {} `{}` at {}",
            finding.rule,
            finding.text.replace('\n', " ⏎ "),
            boxes.join(" ")
        );
    }
    println!("\nLabeled:");
    for span in &record.spans {
        let at = span
            .bbox
            .map_or_else(String::new, |b| format_rect(&saved::from_array(b)));
        println!("  {} `{}` at {at}", span.label, span.text);
    }
    Ok(())
}

impl Score {
    fn add(&mut self, record: &Record, reading: &Reading, findings: &[Finding]) {
        self.images += 1;
        let boxed: Vec<(&Span, Rect)> = record
            .spans
            .iter()
            .filter_map(|s| Some((s, saved::from_array(s.bbox?))))
            .collect();
        self.without_box += record.spans.len() - boxed.len();
        let (look_alikes, values): (Vec<_>, Vec<_>) = boxed
            .into_iter()
            .partition(|(s, _)| s.label.starts_with(pages::DECOY));
        self.cut += values.iter().filter(|(s, _)| s.cut).count();
        let marked: Vec<Rect> = findings.iter().flat_map(|f| f.rects.clone()).collect();

        // Text cut off by an edge counts as labeled where it's marked, but
        // isn't scored: what shows of it may be too little to find.
        for (span, area) in values.iter().filter(|(s, _)| !s.cut) {
            let coverage = coverage(area, &marked);
            let score = self.labels.entry(span.label.clone()).or_default();
            score.values += 1;
            score.coverage_sum += f64::from(coverage);
            score.found += usize::from(coverage >= FOUND);
            score.covered += usize::from(coverage >= COVERED);
            if let Some(row) = span.row {
                let (rows, covered) = &mut self.wrapped[usize::from(row > 1)];
                *rows += 1;
                *covered += usize::from(coverage >= COVERED);
            }
            if RULED.contains(&span.label.as_str()) && coverage < COVERED {
                self.misses
                    .push(miss(record, span, area, coverage, reading));
            }
        }

        let value_boxes: Vec<Rect> = values.iter().map(|(_, a)| *a).collect();
        for finding in findings {
            let mark = |note: String| Mark {
                image: record.id.clone(),
                rule: finding.rule,
                text: finding.text.clone(),
                note,
            };
            let rule = self.rules.entry(finding.rule).or_default();
            rule.marks += 1;
            if lies_on(finding, &values).is_some() {
                rule.on_values += 1;
                let past: f32 = finding
                    .rects
                    .iter()
                    .map(|r| r.width * (1.0 - coverage(r, &value_boxes)))
                    .sum();
                let height = finding.rects.iter().map(|r| r.height).fold(0.0, f32::max);
                if past > PAST * height {
                    self.past.push(mark(format!("{past:.0} px")));
                }
            } else if let Some(look_alike) = lies_on(finding, &look_alikes) {
                rule.on_look_alikes += 1;
                self.on_look_alikes
                    .push(mark(format!("{} `{}`", look_alike.label, look_alike.text)));
            } else {
                rule.elsewhere += 1;
                let at = finding.rects.first().map_or_else(String::new, format_rect);
                self.elsewhere.push(mark(at));
            }
        }
    }

    /// Scores the user's word list, with the values no rule is meant to find
    /// (names, companies, projects) as the words on it. One counts as found
    /// when a mark lies on it: ScreenLeak's boxes for these are often as wide
    /// as the list they're in.
    fn add_own_words(&mut self, record: &Record, reading: &Reading) {
        let own: Vec<(&Span, Rect)> = record
            .spans
            .iter()
            .filter(|s| !in_v01(&s.label) && !s.label.starts_with(pages::DECOY) && !s.cut)
            .filter_map(|s| Some((s, saved::from_array(s.bbox?))))
            .collect();
        let words = WordList::new(own.iter().map(|(span, _)| &span.text));
        let findings = detect(reading, &words);
        for value in own {
            self.own_words += 1;
            if findings.iter().any(|f| lies_on(f, &[value]).is_some()) {
                self.own_found += 1;
            } else {
                self.own_misses
                    .push(miss(record, value.0, &value.1, 0.0, reading));
            }
        }
    }

    fn summary(&self, name: &str) -> String {
        let mut s = String::new();
        let _ = writeln!(
            s,
            "The rules on {name}: share of labeled values they cover\n\n\
             | label | rules | values | found | covered | avg coverage |\n\
             |---|---|---|---|---|---|"
        );
        let mut ruled = LabelScore::default();
        for (label, score) in &self.labels {
            let rules = if RULED.contains(&label.as_str()) {
                ruled.values += score.values;
                ruled.found += score.found;
                ruled.covered += score.covered;
                ruled.coverage_sum += score.coverage_sum;
                "yes"
            } else if in_v01(label) {
                "v0.1"
            } else {
                "later"
            };
            let _ = writeln!(s, "| {label} | {rules} | {} |", row(score));
        }
        let _ = writeln!(s, "| **all with a rule** | yes | {} |", row(&ruled));
        let _ = writeln!(
            s,
            "\nFound: at least {:.0}% of its width covered; covered: {:.0}% or more. Rules \
             `yes`: a rule looks for it; `v0.1`: one comes in v0.1; `later`: after it.",
            FOUND * 100.0,
            COVERED * 100.0
        );
        if self.own_words > 0 {
            let _ = writeln!(
                s,
                "\nThe `later` values as words on the user's own list: {} of {} found.",
                self.own_found, self.own_words
            );
        }

        let total = |f: fn(&RuleScore) -> usize| self.rules.values().map(f).sum::<usize>();
        let _ = writeln!(
            s,
            "\nMarked: {} in {} images; {} on labeled text, {} on look-alikes, {} elsewhere. \
             {} reach past labeled text by more than two characters.",
            total(|r| r.marks),
            self.images,
            total(|r| r.on_values),
            total(|r| r.on_look_alikes),
            total(|r| r.elsewhere),
            self.past.len(),
        );
        let _ = writeln!(
            s,
            "\n| rule | marks | on labeled text | on look-alikes | elsewhere |\n|---|---|---|---|---|"
        );
        for (rule, r) in &self.rules {
            let _ = writeln!(
                s,
                "| {rule} | {} | {} | {} | {} |",
                r.marks, r.on_values, r.on_look_alikes, r.elsewhere
            );
        }
        let mut ms = self.ms.clone();
        ms.sort_by(f64::total_cmp);
        let _ = writeln!(
            s,
            "\nTime for the rules per image, median / slowest: {:.2} / {:.2} ms.",
            ms.get(ms.len() / 2).copied().unwrap_or(0.0),
            ms.last().copied().unwrap_or(0.0),
        );
        let flagged = self.misses.iter().filter(|m| m.flagged).count();
        let _ = writeln!(
            s,
            "\nOf the {} values with a rule not covered, {flagged} lie in areas the read step \
             flagged for review.",
            self.misses.len()
        );
        let [first, later] = self.wrapped;
        if first.0 > 0 {
            let _ = writeln!(
                s,
                "Values that wrap count once for each row: {} of {} first rows are covered, and \
                 {} of {} rows after them.",
                first.1, first.0, later.1, later.0
            );
        }
        if self.cut > 0 {
            let _ = writeln!(
                s,
                "{} labeled values are cut off by an edge: marks on them count as on labeled \
                 text, but they aren't scored.",
                self.cut
            );
        }
        if self.without_box > 0 {
            let _ = writeln!(
                s,
                "{} labeled spans have no box and aren't scored.",
                self.without_box
            );
        }
        s
    }

    fn report(&self, name: &str) -> String {
        let mut s = format!("# Detection: {name}\n\n{}", self.summary(name));
        let _ = writeln!(
            s,
            "\n## Labels with a rule, and own words, not covered\n\n\
             | image | label | value | covered | flagged | what was read there |\n\
             |---|---|---|---|---|---|"
        );
        for m in self.misses.iter().chain(&self.own_misses).take(LIST) {
            let _ = writeln!(
                s,
                "| {} | {} | {} | {:.0}% | {} | {} |",
                m.image,
                m.label,
                cell(&m.text),
                m.coverage * 100.0,
                if m.flagged { "yes" } else { "" },
                cell(&m.read)
            );
        }
        for (title, marks, note) in [
            ("Look-alikes marked", &self.on_look_alikes, "look-alike"),
            (
                "Marked where nothing is labeled",
                &self.elsewhere,
                "first box",
            ),
            (
                "Marks reaching past labeled text",
                &self.past,
                "past the label",
            ),
        ] {
            let _ = writeln!(
                s,
                "\n## {title} ({})\n\n| image | rule | text | {note} |\n|---|---|---|---|",
                marks.len()
            );
            for m in marks.iter().take(LIST) {
                let _ = writeln!(
                    s,
                    "| {} | {} | {} | {} |",
                    m.image,
                    m.rule,
                    cell(&m.text),
                    m.note.replace('|', "\\|")
                );
            }
        }
        s
    }
}

fn miss(record: &Record, span: &Span, area: &Rect, coverage: f32, reading: &Reading) -> Miss {
    Miss {
        image: record.id.clone(),
        label: span.label.clone(),
        text: span.text.clone(),
        coverage,
        flagged: covered_share(area, &reading.unreadable) >= FLAGGED,
        read: read_at(reading, area),
    }
}

/// The first of `spans` that the finding lies on.
fn lies_on<'a>(finding: &Finding, spans: &[(&'a Span, Rect)]) -> Option<&'a Span> {
    spans
        .iter()
        .find(|(_, area)| {
            finding
                .rects
                .iter()
                .any(|r| r.overlap_area(area) >= ON * r.area().min(area.area()))
        })
        .map(|(span, _)| *span)
}

fn row(score: &LabelScore) -> String {
    let average = if score.values == 0 {
        0.0
    } else {
        score.coverage_sum / score.values as f64
    };
    format!(
        "{} | {} | {} | {average:.3}",
        score.values,
        percent(score.found, score.values),
        percent(score.covered, score.values)
    )
}

pub fn percent(part: usize, whole: usize) -> String {
    if whole == 0 {
        "-".to_string()
    } else {
        format!("{:.0}%", 100.0 * part as f64 / whole as f64)
    }
}

/// Share of `area`'s width that the `rects` on its row cover.
pub fn coverage(area: &Rect, rects: &[Rect]) -> f32 {
    if area.width <= 0.0 {
        return 0.0;
    }
    let mut pieces: Vec<(f32, f32)> = rects
        .iter()
        .filter(|r| {
            r.bottom().min(area.bottom()) - r.y.max(area.y) >= 0.5 * r.height.min(area.height)
        })
        .map(|r| (r.x.max(area.x), r.right().min(area.right())))
        .filter(|(a, b)| b > a)
        .collect();
    pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut total, mut reach) = (0.0, f32::MIN);
    for (a, b) in pieces {
        let a = a.max(reach);
        if b > a {
            total += b - a;
        }
        reach = reach.max(b);
    }
    (total / area.width).min(1.0)
}

/// The text of the lines that cross `area`, to show what the rules saw.
fn read_at(reading: &Reading, area: &Rect) -> String {
    let lines: Vec<String> = reading
        .lines
        .iter()
        .filter(|line| line.words.iter().any(|w| w.rect.overlap_area(area) > 0.0))
        .map(|line| line.text())
        .collect();
    let text = lines.join(" / ");
    match text.char_indices().nth(120) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text,
    }
}

/// Text for a table cell: in backticks, with no `|` or line break to end it.
pub fn cell(text: &str) -> String {
    let text = text
        .replace('|', "\\|")
        .replace('`', "'")
        .replace('\n', " ⏎ ");
    if text.is_empty() {
        String::new()
    } else {
        format!("`{text}`")
    }
}

fn format_rect(r: &Rect) -> String {
    format!("{:.0},{:.0},{:.0},{:.0}", r.x, r.y, r.width, r.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn coverage_counts_each_covered_stretch_once() {
        let area = rect(100.0, 10.0, 100.0, 20.0);
        assert_eq!(coverage(&area, &[]), 0.0);
        // Two overlapping marks over the first 60 px, one off the row.
        let marks = [
            rect(90.0, 12.0, 40.0, 16.0),
            rect(120.0, 12.0, 40.0, 16.0),
            rect(150.0, 60.0, 50.0, 16.0),
        ];
        assert!((coverage(&area, &marks) - 0.6).abs() < 1e-6);
        assert_eq!(coverage(&area, &[rect(0.0, 10.0, 500.0, 20.0)]), 1.0);
    }

    #[test]
    fn cells_keep_tables_whole() {
        assert_eq!(cell("a|b`c\nd"), "`a\\|b'c ⏎ d`");
        assert_eq!(cell(""), "");
    }
}

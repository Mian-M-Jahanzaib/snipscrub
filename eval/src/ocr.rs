//! `snipscrub-eval ocr`: how much of the labeled sensitive text the read
//! step gets right, after the first pass alone and after both passes.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};
use snipscrub_core::read::Reader;
use snipscrub_core::{Line, Pass, Rect};

use crate::{Record, draw, fuzzy, image_path, load_records, pages};

/// ScreenLeak labels that v0.1 has to catch (see docs/decisions/0004). The
/// generated screenshots use `pages::LABELS`.
const SCREENLEAK_V0_1: &[&str] = &["private_email", "private_phone", "private_url", "secret"];
/// Record fields that v0.1 results are also split by.
const SPLITS: &[&str] = &["app", "theme", "scale", "font"];
/// Similarity at or above this counts as "nearly read": a few wrong characters.
const NEAR: f64 = 0.9;
/// Similarity below this counts as "skipped": the text is mostly missing.
const SKIPPED: f64 = 0.5;
/// A span counts as flagged for review when unreadable areas cover at least
/// this share of its box.
const FLAGGED: f32 = 0.3;

/// Scores for one label, after one set of passes.
#[derive(Default, Clone, Copy)]
struct Tally {
    spans: usize,
    exact: usize,
    /// Near but not exact.
    near: usize,
    skipped: usize,
    similarity_sum: f64,
}

impl Tally {
    fn add(&mut self, found: &fuzzy::Match, pattern_len: usize) {
        let similarity = found.similarity(pattern_len);
        self.spans += 1;
        self.similarity_sum += similarity;
        if found.distance == 0 {
            self.exact += 1;
        } else if similarity >= NEAR {
            self.near += 1;
        }
        if similarity < SKIPPED {
            self.skipped += 1;
        }
    }

    fn merge(&mut self, other: &Tally) {
        self.spans += other.spans;
        self.exact += other.exact;
        self.near += other.near;
        self.skipped += other.skipped;
        self.similarity_sum += other.similarity_sum;
    }

    fn average(&self) -> f64 {
        self.similarity_sum / self.spans.max(1) as f64
    }
}

#[derive(Default)]
struct LabelScore {
    first: Tally,
    both: Tally,
}

/// A span that both passes together didn't read exactly.
struct Miss {
    image: String,
    label: String,
    expected: String,
    got: String,
    first: f64,
    both: f64,
    flagged: bool,
}

/// What the second pass did in one image, for images where it did anything.
struct SecondPass {
    image: String,
    reread: Vec<Rect>,
    /// Each line it read or read again, marked as the CLI marks them.
    found: Vec<String>,
    unreadable: Vec<Rect>,
}

/// How long one image took to read, and what the second pass did in it.
struct Timing {
    image: String,
    first_ms: f64,
    second_ms: f64,
    areas: usize,
    model_lines: usize,
    code_lines: usize,
}

/// How many of the slowest images the report lists.
const SLOWEST: usize = 10;

#[derive(Default)]
struct Run {
    /// Whether the reader had the line model.
    model: bool,
    images: usize,
    scores: BTreeMap<String, LabelScore>,
    misses: Vec<Miss>,
    second_passes: Vec<SecondPass>,
    timings: Vec<Timing>,
    first_ms: Vec<f64>,
    second_ms: Vec<f64>,
    total_ms: Vec<f64>,
    reread: Vec<usize>,
    unreadable: Vec<usize>,
    /// Lines the line model read in re-read areas, per image.
    model_lines: Vec<usize>,
    /// First-pass lines the line model read parts of again, per image.
    code_lines: Vec<usize>,
    /// v0.1 spans not read nearly right after both passes...
    v01_missed: usize,
    /// ...and how many of them lie in an unreadable area.
    v01_flagged: usize,
    /// v0.1 scores after both passes, by (index into `SPLITS`, value).
    splits: BTreeMap<(usize, String), Tally>,
}

fn in_v01(label: &str) -> bool {
    SCREENLEAK_V0_1.contains(&label) || pages::LABELS.contains(&label)
}

/// The record's value for each of `SPLITS`.
fn split_values(record: &Record) -> [String; 4] {
    let known = |value: &Option<String>| value.clone().unwrap_or_else(|| "unknown".to_string());
    [
        known(&record.app),
        known(&record.theme),
        record
            .device_scale_factor
            .map_or_else(|| "unknown".to_string(), |s| format!("{s}x")),
        known(&record.font),
    ]
}

/// The mark the CLI puts before a line from this pass.
fn mark(pass: Pass) -> &'static str {
    match pass {
        Pass::First => "",
        Pass::Second => "+ ",
        Pass::Model => "* ",
        Pass::CodeLine => "~ ",
    }
}

pub fn run(data: &Path, scale: f32, out: &Path, save_drawings: bool, model: bool) -> Result<()> {
    let records = load_records(data)?;
    let reader = if model {
        Reader::new()?
    } else {
        Reader::windows_only()?
    };
    let draw_dir = out.join("draw");
    if save_drawings {
        fs::create_dir_all(&draw_dir)?;
    }

    let mut run = Run {
        model,
        ..Run::default()
    };
    for record in &records {
        let path = image_path(data, record)?;
        let image = image::open(&path)
            .with_context(|| format!("couldn't open {}", path.display()))?
            .to_rgba8();

        let started = Instant::now();
        let first = reader.first_pass(&image, scale)?;
        let first_ms = elapsed_ms(started);
        // The second pass can replace first-pass lines, so keep their text.
        let first_page = page_text(first.iter());
        let started = Instant::now();
        let reading = reader.second_pass(&image, first)?;
        let second_ms = elapsed_ms(started);

        run.images += 1;
        run.first_ms.push(first_ms);
        run.second_ms.push(second_ms);
        run.total_ms.push(first_ms + second_ms);
        run.reread.push(reading.reread.len());
        run.unreadable.push(reading.unreadable.len());
        let count = |pass| reading.lines.iter().filter(|l| l.pass == pass).count();
        run.model_lines.push(count(Pass::Model));
        run.code_lines.push(count(Pass::CodeLine));
        run.timings.push(Timing {
            image: record.id.clone(),
            first_ms,
            second_ms,
            areas: reading.reread.len(),
            model_lines: count(Pass::Model),
            code_lines: count(Pass::CodeLine),
        });
        let found: Vec<String> = reading
            .lines
            .iter()
            .filter(|l| l.pass != Pass::First)
            .map(|l| format!("{}{}", mark(l.pass), l.text()))
            .collect();
        if !reading.reread.is_empty() || !found.is_empty() {
            run.second_passes.push(SecondPass {
                image: record.id.clone(),
                reread: reading.reread.clone(),
                found,
                unreadable: reading.unreadable.clone(),
            });
        }

        let both_page = page_text(reading.lines.iter());
        let splits = split_values(record);
        // Look-alikes matter to the detect step, not to reading.
        for span in record
            .spans
            .iter()
            .filter(|s| !s.label.starts_with(pages::DECOY))
        {
            let expected = fuzzy::normalize(&span.text);
            let first = fuzzy::best_match(&expected, &first_page);
            let both = fuzzy::best_match(&expected, &both_page);
            let flagged = span
                .rect()
                .is_some_and(|r| covered_share(&r, &reading.unreadable) >= FLAGGED);

            let score = run.scores.entry(span.label.clone()).or_default();
            score.first.add(&first, expected.len());
            score.both.add(&both, expected.len());

            let both_similarity = both.similarity(expected.len());
            if in_v01(&span.label) {
                for (i, value) in splits.iter().enumerate() {
                    run.splits
                        .entry((i, value.clone()))
                        .or_default()
                        .add(&both, expected.len());
                }
                if both_similarity < NEAR {
                    run.v01_missed += 1;
                    run.v01_flagged += usize::from(flagged);
                }
            }
            if both.distance > 0 {
                run.misses.push(Miss {
                    image: record.id.clone(),
                    label: span.label.clone(),
                    expected: span.text.clone(),
                    got: both_page[both.start..both.end].iter().collect(),
                    first: first.similarity(expected.len()),
                    both: both_similarity,
                    flagged,
                });
            }
        }

        if save_drawings {
            let labels: Vec<Rect> = record.spans.iter().filter_map(|s| s.rect()).collect();
            draw::draw(&image, &reading, &labels)
                .save(draw_dir.join(format!("{}.png", record.id)))?;
        }
    }

    fs::create_dir_all(out)?;
    let dataset = data
        .file_name()
        .map_or_else(|| "data".into(), |name| name.to_string_lossy());
    let reader_name = if model { "" } else { "-no-model" };
    let report_path = out.join(format!("ocr-{dataset}-scale-{scale}{reader_name}.md"));
    fs::write(&report_path, run.report(scale, save_drawings))?;
    print!("{}", run.summary(scale));
    println!("\nFull report: {}", report_path.display());
    Ok(())
}

fn elapsed_ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}

/// The lines' text as one normalized string.
fn page_text<'a>(lines: impl Iterator<Item = &'a Line>) -> Vec<char> {
    let text: Vec<String> = lines.map(|l| l.text()).collect();
    fuzzy::normalize(&text.join(" "))
}

/// Share of `rect` that the `areas` cover (overlaps between areas counted once
/// per area, which is close enough for small, separate areas).
fn covered_share(rect: &Rect, areas: &[Rect]) -> f32 {
    if rect.area() <= 0.0 {
        return 0.0;
    }
    let covered: f32 = areas.iter().map(|a| rect.overlap_area(a)).sum();
    (covered / rect.area()).min(1.0)
}

fn percent(part: usize, whole: usize) -> String {
    if whole == 0 {
        "-".to_string()
    } else {
        format!("{:.0}%", 100.0 * part as f64 / whole as f64)
    }
}

/// Median and largest value.
fn spread(values: &[f64]) -> (f64, f64) {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
    (median, sorted.last().copied().unwrap_or(0.0))
}

impl Run {
    fn summary(&self, scale: f32) -> String {
        let mut s = String::new();
        let reader = if self.model {
            "Windows OCR and the line model"
        } else {
            "Windows OCR alone (no line model)"
        };
        let _ = writeln!(
            s,
            "Both passes with {reader}, first pass at scale {scale}: share of labeled text \
             read correctly\n"
        );
        let _ = writeln!(
            s,
            "| label | in v0.1 | spans | exact | exact or near | avg similarity | skipped |"
        );
        let _ = writeln!(s, "|---|---|---|---|---|---|---|");
        let mut v01 = LabelScore::default();
        for (label, score) in &self.scores {
            let needed = in_v01(label);
            if needed {
                v01.first.merge(&score.first);
                v01.both.merge(&score.both);
            }
            let t = score.both;
            let _ = writeln!(
                s,
                "| {label} | {} | {} | {} | {} | {:.3} | {} |",
                if needed { "yes" } else { "later" },
                t.spans,
                percent(t.exact, t.spans),
                percent(t.exact + t.near, t.spans),
                t.average(),
                t.skipped,
            );
        }
        let t = v01.both;
        let _ = writeln!(
            s,
            "| **all v0.1 labels** | yes | {} | {} | {} | {:.3} | {} |",
            t.spans,
            percent(t.exact, t.spans),
            percent(t.exact + t.near, t.spans),
            t.average(),
            t.skipped,
        );

        let f = v01.first;
        let _ = writeln!(
            s,
            "\nFirst pass alone, all v0.1 labels: {} exact, {} exact or near, \
             avg similarity {:.3}, {} skipped.",
            percent(f.exact, f.spans),
            percent(f.exact + f.near, f.spans),
            f.average(),
            f.skipped,
        );

        let reread: usize = self.reread.iter().sum();
        let unreadable: usize = self.unreadable.iter().sum();
        let _ = writeln!(
            s,
            "\nSecond pass: re-read {reread} areas in {} images (most in one image: {}); \
             {unreadable} still unreadable (most in one image: {}).",
            self.images,
            self.reread.iter().max().unwrap_or(&0),
            self.unreadable.iter().max().unwrap_or(&0),
        );
        if self.model {
            let model_lines: usize = self.model_lines.iter().sum();
            let code_lines: usize = self.code_lines.iter().sum();
            let _ = writeln!(
                s,
                "Line model: read {model_lines} lines in re-read areas, and replaced parts of \
                 {code_lines} first-pass lines that may hold secrets (most in one image: {}).",
                self.code_lines.iter().max().unwrap_or(&0),
            );
        }
        let _ = writeln!(
            s,
            "v0.1 spans still not read nearly right: {}, of which {} lie in an unreadable \
             area (flagged for review).",
            self.v01_missed, self.v01_flagged,
        );

        let (first_median, first_max) = spread(&self.first_ms);
        let (second_median, second_max) = spread(&self.second_ms);
        let (total_median, total_max) = spread(&self.total_ms);
        let _ = writeln!(
            s,
            "\nTime per image, median / slowest: first pass {first_median:.0} / {first_max:.0} ms, \
             second pass {second_median:.0} / {second_max:.0} ms, \
             both {total_median:.0} / {total_max:.0} ms."
        );
        s
    }

    fn report(&self, scale: f32, drew: bool) -> String {
        let mut s = String::new();
        let _ = writeln!(s, "# OCR eval, scale {scale}\n");
        let _ = writeln!(
            s,
            "{} images. \"Near\" means a similarity of at least {NEAR} (a few wrong \
             characters); \"skipped\" means below {SKIPPED} (the text is mostly missing).\n",
            self.images
        );
        s.push_str(&self.summary(scale));
        if drew {
            let _ = writeln!(s, "\nDrawings in `draw/`. {}.", draw::LEGEND);
        }

        let _ = writeln!(s, "\n## v0.1 labels by kind of screenshot, both passes");
        for (i, split) in SPLITS.iter().enumerate() {
            let rows: Vec<_> = self.splits.iter().filter(|((j, _), _)| *j == i).collect();
            if rows.iter().all(|((_, value), _)| value == "unknown") {
                continue;
            }
            let _ = writeln!(
                s,
                "\n| {split} | spans | exact | exact or near | avg similarity | skipped |"
            );
            let _ = writeln!(s, "|---|---|---|---|---|---|");
            for ((_, value), t) in rows {
                let _ = writeln!(
                    s,
                    "| {value} | {} | {} | {} | {:.3} | {} |",
                    t.spans,
                    percent(t.exact, t.spans),
                    percent(t.exact + t.near, t.spans),
                    t.average(),
                    t.skipped,
                );
            }
        }

        let _ = writeln!(s, "\n## Slowest images\n");
        let _ = writeln!(
            s,
            "| image | first pass ms | second pass ms | areas re-read | lines the model read in them | lines partly read again |"
        );
        let _ = writeln!(s, "|---|---|---|---|---|---|");
        let mut slowest: Vec<&Timing> = self.timings.iter().collect();
        slowest.sort_by(|a, b| (b.first_ms + b.second_ms).total_cmp(&(a.first_ms + a.second_ms)));
        for t in slowest.into_iter().take(SLOWEST) {
            let _ = writeln!(
                s,
                "| {} | {:.0} | {:.0} | {} | {} | {} |",
                t.image, t.first_ms, t.second_ms, t.areas, t.model_lines, t.code_lines
            );
        }

        let _ = writeln!(s, "\n## Not read exactly after both passes\n");
        let _ = writeln!(
            s,
            "| image | label | expected | best match | first pass | both | flagged |"
        );
        let _ = writeln!(s, "|---|---|---|---|---|---|---|");
        for m in &self.misses {
            let _ = writeln!(
                s,
                "| {} | {} | `{}` | `{}` | {:.2} | {:.2} | {} |",
                m.image,
                m.label,
                m.expected.replace('|', "\\|"),
                m.got.replace('|', "\\|"),
                m.first,
                m.both,
                if m.flagged { "yes" } else { "" },
            );
        }

        let _ = writeln!(s, "\n## Second pass, per image\n");
        let _ = writeln!(
            s,
            "Areas as x,y,width,height in pixels. Text read by Windows OCR in a re-read area \
             starts with `+`, by the line model with `*`, and a first-pass line the line model \
             read parts of again with `~`.\n"
        );
        let _ = writeln!(
            s,
            "| image | areas re-read | text found | still unreadable |"
        );
        let _ = writeln!(s, "|---|---|---|---|");
        for p in &self.second_passes {
            let _ = writeln!(
                s,
                "| {} | {} | {} | {} |",
                p.image,
                format_rects(&p.reread),
                p.found
                    .iter()
                    .map(|t| format!("`{}`", t.replace('|', "\\|")))
                    .collect::<Vec<_>>()
                    .join(", "),
                format_rects(&p.unreadable),
            );
        }
        s
    }
}

fn format_rects(rects: &[Rect]) -> String {
    rects
        .iter()
        .map(|r| format!("{:.0},{:.0},{:.0},{:.0}", r.x, r.y, r.width, r.height))
        .collect::<Vec<_>>()
        .join("; ")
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
    fn covered_share_of_half_covered_span() {
        let span = rect(0.0, 0.0, 100.0, 20.0);
        assert_eq!(covered_share(&span, &[rect(50.0, -5.0, 80.0, 40.0)]), 0.5);
        assert_eq!(covered_share(&span, &[]), 0.0);
    }

    #[test]
    fn spread_of_odd_and_empty_lists() {
        assert_eq!(spread(&[3.0, 1.0, 2.0]), (2.0, 3.0));
        assert_eq!(spread(&[]), (0.0, 0.0));
    }
}

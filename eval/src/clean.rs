//! `snipscrub-eval clean`: runs the whole pipeline on every image, as
//! `snipscrub clean` does, and checks in the pixels which labeled values
//! still show in the result.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};
use image::{Rgba, RgbaImage};
use snipscrub_core::Rect;
use snipscrub_core::burn;
use snipscrub_core::clean::clean;
use snipscrub_core::detect::WordList;
use snipscrub_core::read::Reader;

use crate::detect::{RULED, cell, percent};
use crate::{Record, Span, image_path, load_records, pages, saved};

/// A pixel belongs to the text when its brightness differs from the
/// background's by more than this, out of 255.
const INK: i32 = 40;
/// A value is hidden when at most this share of its ink still shows...
const HIDDEN: f32 = 0.05;
/// ...and shows when more than this does. Between the two it's half hidden.
const SHOWS: f32 = 0.5;

#[derive(Default)]
struct LabelScore {
    values: usize,
    hidden: usize,
    partly: usize,
    shows: usize,
}

struct Seen {
    image: String,
    label: String,
    text: String,
    left: f32,
}

impl Seen {
    fn new(record: &Record, span: &Span, left: f32) -> Self {
        Seen {
            image: record.id.clone(),
            label: span.label.clone(),
            text: span.text.clone(),
            left,
        }
    }
}

#[derive(Default)]
struct Score {
    labels: BTreeMap<String, LabelScore>,
    look_alikes: usize,
    /// Those that were hidden for nothing.
    hidden: Vec<Seen>,
    /// Values that show, or partly do, the most visible first.
    seen: Vec<Seen>,
    failed: Vec<String>,
    unreadable: usize,
    ms: Vec<f64>,
}

pub fn run(data: &Path, out: &Path, save: bool, only: Option<&str>) -> Result<()> {
    let mut records = load_records(data)?;
    records.retain(|r| only.is_none_or(|part| r.id.contains(part)));
    let reader = Reader::new()?;
    let pictures = out.join("clean");
    fs::create_dir_all(if save { &pictures } else { out })?;

    let mut score = Score::default();
    for record in &records {
        let path = image_path(data, record)?;
        let original = image::open(&path)
            .with_context(|| format!("couldn't open {}", path.display()))?
            .to_rgba8();
        let started = Instant::now();
        let cleaned = clean(&reader, &original, &WordList::default());
        score.ms.push(started.elapsed().as_secs_f64() * 1000.0);
        let mut cleaned = match cleaned {
            Ok(cleaned) => cleaned,
            Err(error) => {
                score.failed.push(format!("{}: {error}", record.id));
                continue;
            }
        };
        score.unreadable += cleaned.unreadable.len();
        burn::paint(&mut cleaned.image, &cleaned.unreadable);
        if save {
            let png = burn::to_png(&cleaned.image)?;
            fs::write(pictures.join(format!("{}.png", record.id)), png)?;
        }
        score.add(record, &burn::flatten(&original), &cleaned.image);
    }

    let mut name = saved::run_name(data, 1.0, true);
    if let Some(part) = only {
        name = format!("{name}-only-{part}");
    }
    let report_path = out.join(format!("clean-{name}.md"));
    fs::write(&report_path, score.report(&name))?;
    print!("{}", score.summary(&name));
    println!("\nFull report: {}", report_path.display());
    Ok(())
}

impl Score {
    fn add(&mut self, record: &Record, before: &RgbaImage, after: &RgbaImage) {
        for span in record.spans.iter().filter(|s| !s.cut) {
            let Some(left) = span.bbox.and_then(|bbox| {
                let area = saved::from_array(bbox);
                ink_left(before, after, &area)
            }) else {
                continue;
            };
            if span.label.starts_with(pages::DECOY) {
                self.look_alikes += 1;
                if left <= HIDDEN {
                    self.hidden.push(Seen::new(record, span, left));
                }
                continue;
            }
            if !RULED.contains(&span.label.as_str()) {
                continue;
            }
            let score = self.labels.entry(span.label.clone()).or_default();
            score.values += 1;
            if left <= HIDDEN {
                score.hidden += 1;
                continue;
            }
            if left > SHOWS {
                score.shows += 1;
            } else {
                score.partly += 1;
            }
            self.seen.push(Seen::new(record, span, left));
        }
    }

    fn summary(&self, name: &str) -> String {
        let mut s = format!(
            "The whole pipeline on {name}: labeled values in the result\n\n\
             | label | values | hidden | half hidden | still shows |\n|---|---|---|---|---|\n"
        );
        let mut all = LabelScore::default();
        for (label, score) in &self.labels {
            all.values += score.values;
            all.hidden += score.hidden;
            all.partly += score.partly;
            all.shows += score.shows;
            let _ = writeln!(s, "| {label} | {} |", row(score));
        }
        let _ = writeln!(s, "| **all with a rule** | {} |", row(&all));
        let _ = writeln!(
            s,
            "\nHidden: at most {:.0}% of the value's ink still shows; still shows: more than \
             {:.0}% does. Areas that look like text but can't be read are painted over too: {} \
             here.",
            HIDDEN * 100.0,
            SHOWS * 100.0,
            self.unreadable
        );
        if self.look_alikes > 0 {
            let _ = writeln!(
                s,
                "Look-alikes hidden for nothing: {} of {}.",
                self.hidden.len(),
                self.look_alikes
            );
        }
        let mut ms = self.ms.clone();
        ms.sort_by(f64::total_cmp);
        let _ = writeln!(
            s,
            "Time per image, median / slowest: {:.0} / {:.0} ms. Images it gave up on: {}.",
            ms.get(ms.len() / 2).copied().unwrap_or(0.0),
            ms.last().copied().unwrap_or(0.0),
            self.failed.len()
        );
        s
    }

    fn report(&self, name: &str) -> String {
        let mut s = format!("# Cleaning: {name}\n\n{}", self.summary(name));
        for line in &self.failed {
            let _ = writeln!(s, "\nGave up on {line}");
        }
        let _ = writeln!(
            s,
            "\n## Values that show ({})\n\n| image | label | value | ink left |\n|---|---|---|---|",
            self.seen.len()
        );
        let mut seen: Vec<&Seen> = self.seen.iter().collect();
        seen.sort_by(|a, b| b.left.total_cmp(&a.left));
        for v in seen {
            let _ = writeln!(
                s,
                "| {} | {} | {} | {:.0}% |",
                v.image,
                v.label,
                cell(&v.text),
                v.left * 100.0
            );
        }
        let _ = writeln!(
            s,
            "\n## Look-alikes hidden ({})\n\n| image | label | value |\n|---|---|---|",
            self.hidden.len()
        );
        for v in &self.hidden {
            let _ = writeln!(s, "| {} | {} | {} |", v.image, v.label, cell(&v.text));
        }
        s
    }
}

fn row(score: &LabelScore) -> String {
    format!(
        "{} | {} | {} | {}",
        score.values,
        percent(score.hidden, score.values),
        score.partly,
        score.shows
    )
}

/// The share of the text's pixels in `area` that are the same after
/// cleaning. `None` if there's no text to see in it.
fn ink_left(before: &RgbaImage, after: &RgbaImage, area: &Rect) -> Option<f32> {
    let (x0, y0, x1, y1) = area.pixel_bounds(before.width(), before.height());
    let pixels = || (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y)));
    let mut counts = [0u32; 256];
    for (x, y) in pixels() {
        counts[brightness(before.get_pixel(x, y)) as usize] += 1;
    }
    let background = (0..256).max_by_key(|&b| counts[b])? as i32;
    let (mut ink, mut left) = (0u32, 0u32);
    for (x, y) in pixels() {
        let pixel = before.get_pixel(x, y);
        if (brightness(pixel) - background).abs() > INK {
            ink += 1;
            left += u32::from(pixel == after.get_pixel(x, y));
        }
    }
    (ink > 0).then_some(left as f32 / ink as f32)
}

fn brightness(p: &Rgba<u8>) -> i32 {
    (i32::from(p[0]) * 299 + i32::from(p[1]) * 587 + i32::from(p[2]) * 114) / 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ink_that_was_painted_over_doesnt_show() {
        let area = Rect {
            x: 10.0,
            y: 10.0,
            width: 40.0,
            height: 10.0,
        };
        let mut before = RgbaImage::from_pixel(60, 30, Rgba([255, 255, 255, 255]));
        assert_eq!(ink_left(&before, &before, &area), None);
        for x in 10..50 {
            before.put_pixel(x, 15, Rgba([0, 0, 0, 255]));
        }
        assert_eq!(ink_left(&before, &before, &area), Some(1.0));
        let mut after = before.clone();
        for x in 10..40 {
            after.put_pixel(x, 15, burn::COLOR);
        }
        assert_eq!(ink_left(&before, &after, &area), Some(0.25));
    }
}

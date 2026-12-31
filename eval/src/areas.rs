//! `snipscrub-eval areas`: whether the second pass would notice each labeled
//! value if the OCR had skipped it. It looks for text in the plain image, with
//! no words known, so it needs no OCR and takes seconds.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};
use snipscrub_core::ink::InkMap;

use crate::detect::{COVERED, LIST, cell, coverage, percent};
use crate::{Record, image_path, in_v01, load_records, saved};

/// A value is not noticed at all when areas cover less than this share of
/// its width.
const UNNOTICED: f32 = 0.1;

#[derive(Default)]
struct Kind {
    values: usize,
    noticed: usize,
    unnoticed: usize,
}

pub fn run(data: &Path) -> Result<()> {
    let records = load_records(data)?;
    let mut kinds: BTreeMap<String, Kind> = BTreeMap::new();
    let mut misses = Vec::new();
    let mut areas_found = 0;
    let mut ms = Vec::new();
    for record in &records {
        let path = image_path(data, record)?;
        let image = image::open(&path)
            .with_context(|| format!("couldn't open {}", path.display()))?
            .to_rgba8();
        let started = Instant::now();
        let areas = InkMap::new(&image).text_areas();
        ms.push(started.elapsed().as_secs_f64() * 1000.0);
        areas_found += areas.len();

        let app = record.app.clone().unwrap_or_else(|| "all".to_string());
        let kind = kinds.entry(app).or_default();
        for (span, bbox) in values(record) {
            let share = coverage(&saved::from_array(bbox), &areas);
            kind.values += 1;
            kind.noticed += usize::from(share >= COVERED);
            kind.unnoticed += usize::from(share < UNNOTICED);
            if share < COVERED {
                misses.push((share, record.id.as_str(), span));
            }
        }
    }

    print!(
        "{}",
        report(&kinds, misses, areas_found, records.len(), ms)?
    );
    Ok(())
}

/// The labeled v0.1 values that are fully in the image, with their boxes.
fn values(record: &Record) -> impl Iterator<Item = (&str, [f32; 4])> {
    record
        .spans
        .iter()
        .filter(|span| !span.cut && in_v01(&span.label))
        .filter_map(|span| Some((span.text.as_str(), span.bbox?)))
}

fn report(
    kinds: &BTreeMap<String, Kind>,
    mut misses: Vec<(f32, &str, &str)>,
    areas: usize,
    images: usize,
    mut ms: Vec<f64>,
) -> Result<String> {
    let mut s = String::from(
        "If the OCR skipped them: v0.1 values the second pass would still notice\n\n\
         | app | values | noticed | not at all |\n|---|---|---|---|\n",
    );
    let mut all = Kind::default();
    for (app, kind) in kinds {
        all.values += kind.values;
        all.noticed += kind.noticed;
        all.unnoticed += kind.unnoticed;
        writeln!(s, "| {app} | {} |", row(kind))?;
    }
    writeln!(s, "| **all** | {} |", row(&all))?;
    ms.sort_by(f64::total_cmp);
    writeln!(
        s,
        "\nNoticed: areas cover at least {:.0}% of the value's width; not at all: less than \
         {:.0}%. {areas} areas in {images} images; {:.0} / {:.0} ms per image (median / slowest).",
        COVERED * 100.0,
        UNNOTICED * 100.0,
        ms.get(ms.len() / 2).copied().unwrap_or(0.0),
        ms.last().copied().unwrap_or(0.0),
    )?;
    if !misses.is_empty() {
        misses.sort_by(|a, b| a.0.total_cmp(&b.0));
        writeln!(s, "\n| image | value | noticed |\n|---|---|---|")?;
        for (share, image, text) in misses.iter().take(LIST) {
            writeln!(s, "| {image} | {} | {:.0}% |", cell(text), share * 100.0)?;
        }
    }
    Ok(s)
}

fn row(kind: &Kind) -> String {
    format!(
        "{} | {} | {}",
        kind.values,
        percent(kind.noticed, kind.values),
        kind.unnoticed
    )
}

//! Accuracy checks for SnipScrub against labeled screenshots.
//!
//! The data folder uses the ScreenLeak image-bench layout: a `*.jsonl` file
//! with one record per screenshot (its labeled sensitive spans), and the
//! images in an `images/` folder beside it.

mod fuzzy;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use serde::Deserialize;

/// Labels that v0.1 has to catch (see docs/decisions/0004).
const V0_1_LABELS: &[&str] = &["private_email", "private_phone", "private_url", "secret"];

/// Similarity at or above this counts as "nearly read": a few wrong characters.
const NEAR: f64 = 0.9;

#[derive(Parser)]
#[command(name = "snipscrub-eval", about = "Accuracy checks for SnipScrub")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// How much of the labeled sensitive text does OCR read correctly?
    Ocr {
        /// Folder with a *.jsonl label file and an images/ folder
        #[arg(long)]
        data: PathBuf,
        /// Enlarge images this many times before reading
        #[arg(long, default_value_t = 1.0)]
        scale: f32,
        /// Where to write the report
        #[arg(long, default_value = "eval/output")]
        out: PathBuf,
    },
}

#[derive(Deserialize)]
struct Record {
    id: String,
    image_path: String,
    #[serde(default)]
    spans: Vec<Span>,
}

#[derive(Deserialize)]
struct Span {
    label: String,
    text: String,
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Ocr { data, scale, out } => ocr(&data, scale, &out),
    }
}

fn load_records(data: &Path) -> Result<Vec<Record>> {
    let mut label_files = fs::read_dir(data)
        .with_context(|| format!("couldn't open {}", data.display()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|ext| ext == "jsonl"))
        .collect::<Vec<_>>();
    label_files.sort();
    let Some(label_file) = label_files.first() else {
        bail!("no .jsonl label file in {}", data.display());
    };

    let text = fs::read_to_string(label_file)?;
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .enumerate()
        .map(|(i, line)| {
            serde_json::from_str(line)
                .with_context(|| format!("{} line {}", label_file.display(), i + 1))
        })
        .collect()
}

#[derive(Default)]
struct LabelScore {
    spans: usize,
    exact: usize,
    near: usize,
    similarity_sum: f64,
}

struct Miss {
    image: String,
    label: String,
    expected: String,
    got: String,
    similarity: f64,
}

#[cfg(windows)]
fn ocr(data: &Path, scale: f32, out: &Path) -> Result<()> {
    use snipscrub_core::read::Reader;
    use std::time::Instant;

    let records = load_records(data)?;
    let reader = Reader::new()?;
    let mut scores: BTreeMap<String, LabelScore> = BTreeMap::new();
    let mut misses = Vec::new();
    let mut timings_ms = Vec::new();

    for record in &records {
        let file_name = Path::new(&record.image_path)
            .file_name()
            .with_context(|| format!("bad image path in {}", record.id))?;
        let image_path = data.join("images").join(file_name);
        let image = image::open(&image_path)
            .with_context(|| format!("couldn't open {}", image_path.display()))?
            .to_rgba8();

        let started = Instant::now();
        let lines = reader.read(&image, scale)?;
        timings_ms.push(started.elapsed().as_secs_f64() * 1000.0);

        let page_raw: String = lines.iter().map(|l| l.text()).collect::<Vec<_>>().join(" ");
        let page = fuzzy::normalize(&page_raw);

        for span in &record.spans {
            let expected = fuzzy::normalize(&span.text);
            let found = fuzzy::best_match(&expected, &page);
            let similarity = found.similarity(expected.len());

            let score = scores.entry(span.label.clone()).or_default();
            score.spans += 1;
            score.similarity_sum += similarity;
            if found.distance == 0 {
                score.exact += 1;
            } else {
                if similarity >= NEAR {
                    score.near += 1;
                }
                misses.push(Miss {
                    image: record.id.clone(),
                    label: span.label.clone(),
                    expected: span.text.clone(),
                    got: page[found.start..found.end].iter().collect(),
                    similarity,
                });
            }
        }
    }

    let report = render_report(&records, scale, &scores, &misses, &timings_ms);
    fs::create_dir_all(out)?;
    let report_path = out.join(format!("ocr-scale-{scale}.md"));
    fs::write(&report_path, &report)?;

    print!("{}", summary_section(&scores, scale, &timings_ms));
    println!("\nFull report: {}", report_path.display());
    Ok(())
}

#[cfg(not(windows))]
fn ocr(_data: &Path, _scale: f32, _out: &Path) -> Result<()> {
    bail!("the OCR eval needs Windows for now")
}

fn percent(part: usize, whole: usize) -> String {
    if whole == 0 {
        "-".to_string()
    } else {
        format!("{:.0}%", 100.0 * part as f64 / whole as f64)
    }
}

fn summary_section(
    scores: &BTreeMap<String, LabelScore>,
    scale: f32,
    timings_ms: &[f64],
) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "OCR at scale {scale}: share of labeled text read correctly\n"
    );
    let _ = writeln!(
        s,
        "| label | in v0.1 | spans | exact | exact or near | avg similarity |"
    );
    let _ = writeln!(s, "|---|---|---|---|---|---|");
    let mut v01 = LabelScore::default();
    for (label, score) in scores {
        let in_v01 = V0_1_LABELS.contains(&label.as_str());
        if in_v01 {
            v01.spans += score.spans;
            v01.exact += score.exact;
            v01.near += score.near;
            v01.similarity_sum += score.similarity_sum;
        }
        let _ = writeln!(
            s,
            "| {label} | {} | {} | {} | {} | {:.3} |",
            if in_v01 { "yes" } else { "later" },
            score.spans,
            percent(score.exact, score.spans),
            percent(score.exact + score.near, score.spans),
            score.similarity_sum / score.spans.max(1) as f64,
        );
    }
    let _ = writeln!(
        s,
        "| **all v0.1 labels** | yes | {} | {} | {} | {:.3} |",
        v01.spans,
        percent(v01.exact, v01.spans),
        percent(v01.exact + v01.near, v01.spans),
        v01.similarity_sum / v01.spans.max(1) as f64,
    );

    let mut sorted = timings_ms.to_vec();
    sorted.sort_by(f64::total_cmp);
    if let (Some(median), Some(max)) = (sorted.get(sorted.len() / 2), sorted.last()) {
        let _ = writeln!(
            s,
            "\nOCR time per image: median {median:.0} ms, slowest {max:.0} ms ({} images)",
            sorted.len()
        );
    }
    s
}

fn render_report(
    records: &[Record],
    scale: f32,
    scores: &BTreeMap<String, LabelScore>,
    misses: &[Miss],
    timings_ms: &[f64],
) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "# OCR eval, scale {scale}\n");
    let _ = writeln!(
        s,
        "{} images. \"Near\" means similarity of at least {NEAR} (a few wrong characters).\n",
        records.len()
    );
    s.push_str(&summary_section(scores, scale, timings_ms));
    let _ = writeln!(s, "\n## Not read exactly\n");
    let _ = writeln!(
        s,
        "| image | label | expected | best OCR match | similarity |"
    );
    let _ = writeln!(s, "|---|---|---|---|---|");
    for m in misses {
        let _ = writeln!(
            s,
            "| {} | {} | `{}` | `{}` | {:.2} |",
            m.image,
            m.label,
            m.expected.replace('|', "\\|"),
            m.got.replace('|', "\\|"),
            m.similarity
        );
    }
    s
}

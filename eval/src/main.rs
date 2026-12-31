//! Accuracy checks for SnipScrub against labeled screenshots, and a maker
//! of such screenshots.
//!
//! The data folder uses the ScreenLeak image-bench layout: a `*.jsonl` file
//! with one record per screenshot (its labeled sensitive spans), and the
//! images in an `images/` folder beside it.

// The checks run the Windows OCR engine; elsewhere only the stubs build.
#![cfg_attr(not(windows), allow(dead_code))]

mod areas;
#[cfg(windows)]
mod clean;
mod detect;
mod draw;
mod fake;
mod fuzzy;
mod generate;
#[cfg(windows)]
mod ocr;
mod pages;
mod saved;
mod text;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use serde::Deserialize;
use snipscrub_core::Rect;

#[derive(Parser)]
#[command(name = "snipscrub-eval", about = "Accuracy checks for SnipScrub")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// How much of the labeled sensitive text does the read step get right?
    Ocr {
        /// Folder with a *.jsonl label file and an images/ folder
        #[arg(long)]
        data: PathBuf,
        /// Enlarge images this many times before the first pass
        #[arg(long, default_value_t = 1.0)]
        scale: f32,
        /// Where to write the report
        #[arg(long, default_value = "eval/output")]
        out: PathBuf,
        /// Also save every image with what was read drawn on it, in <out>/draw
        #[arg(long)]
        draw: bool,
        /// Read with Windows OCR alone, without the line model, to compare
        #[arg(long)]
        no_model: bool,
    },
    /// Score the rules on the readings an `ocr` run saved: which labeled values they cover,
    /// and what else they mark
    Detect {
        /// Folder with a *.jsonl label file and an images/ folder, as given to `ocr`
        #[arg(long)]
        data: PathBuf,
        /// Where the `ocr` run wrote its report and readings; this report goes there too
        #[arg(long, default_value = "eval/output")]
        out: PathBuf,
        /// The first-pass scale the `ocr` run used
        #[arg(long, default_value_t = 1.0)]
        scale: f32,
        /// Use the readings of an `ocr --no-model` run
        #[arg(long)]
        no_model: bool,
        /// Instead of scoring, print what the rules read and marked in this image, by id
        #[arg(long)]
        show: Option<String>,
    },
    /// Clean every image from start to finish, as `snipscrub clean` does, and check which labeled
    /// values still show in the results
    Clean {
        /// Folder with a *.jsonl label file and an images/ folder
        #[arg(long)]
        data: PathBuf,
        /// Where to write the report
        #[arg(long, default_value = "eval/output")]
        out: PathBuf,
        /// Also save the cleaned images, in <out>/clean
        #[arg(long)]
        save: bool,
        /// Only the images whose id contains this, for a quick look at one kind
        #[arg(long)]
        only: Option<String>,
    },
    /// Check without any OCR, in seconds, whether the second pass would notice each labeled value if
    /// the OCR had skipped it
    Areas {
        /// Folder with a *.jsonl label file and an images/ folder
        #[arg(long)]
        data: PathBuf,
    },
    /// List what the rules mark in text files, to find false alarms in public code and docs
    Text {
        /// Files, or folders to read all the way down
        #[arg(required = true)]
        paths: Vec<PathBuf>,
        /// Where to write the list
        #[arg(long, default_value = "eval/output")]
        out: PathBuf,
        /// Break lines longer than this many characters, as a terminal does
        #[arg(long)]
        wrap: Option<usize>,
    },
    /// Make labeled test screenshots: made-up secrets on pages styled like everyday Windows apps
    Generate {
        /// Folder to write labels.jsonl, images/ and pages/ into. Keep it out of Git.
        #[arg(long, default_value = "eval/output/generated")]
        out: PathBuf,
        /// How many screenshots to make
        #[arg(long, default_value_t = 200)]
        count: usize,
        /// The same seed makes the same pages
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Only the kinds of pages whose name contains this
        #[arg(long)]
        only: Option<String>,
        /// A Chromium-based browser to render with (Microsoft Edge by default)
        #[arg(long)]
        browser: Option<PathBuf>,
    },
}

/// ScreenLeak labels that v0.1 has to catch (see docs/decisions/0004). The
/// generated screenshots use `pages::LABELS`.
const SCREENLEAK_V0_1: &[&str] = &["private_email", "private_phone", "private_url", "secret"];

/// A span counts as flagged for review when unreadable areas cover at least
/// this share of its box.
const FLAGGED: f32 = 0.3;

/// Share of `rect` that the `areas` cover (overlaps between areas counted once
/// per area, which is close enough for small, separate areas).
fn covered_share(rect: &Rect, areas: &[Rect]) -> f32 {
    if rect.area() <= 0.0 {
        return 0.0;
    }
    let covered: f32 = areas.iter().map(|a| rect.overlap_area(a)).sum();
    (covered / rect.area()).min(1.0)
}

/// Whether v0.1 has to catch text with this label.
fn in_v01(label: &str) -> bool {
    SCREENLEAK_V0_1.contains(&label) || pages::LABELS.contains(&label)
}

#[derive(Deserialize)]
struct Record {
    id: String,
    image_path: String,
    // What the screenshot shows, where the label file says; results are
    // also split by these.
    app: Option<String>,
    theme: Option<String>,
    device_scale_factor: Option<f32>,
    font: Option<String>,
    #[serde(default)]
    spans: Vec<Span>,
}

#[derive(Deserialize)]
struct Span {
    label: String,
    text: String,
    /// x, y, width, height in image pixels.
    bbox: Option<[f32; 4]>,
    /// Cut off by an edge of the screenshot or of a pane: `bbox` is the part
    /// shown. Reading can't be scored on it; marking it is still right.
    #[serde(default)]
    cut: bool,
    /// Which row of a value that wraps this is, from 1.
    #[serde(default)]
    row: Option<usize>,
}

impl Span {
    fn rect(&self) -> Option<Rect> {
        self.bbox.map(|[x, y, width, height]| Rect {
            x,
            y,
            width,
            height,
        })
    }
}

fn main() -> Result<()> {
    let command = Cli::parse().command;
    // Otherwise times on battery can't be compared with others.
    #[cfg(windows)]
    let _speed = snipscrub_core::speed::FullSpeed::ask();
    match command {
        Command::Ocr {
            data,
            scale,
            out,
            draw,
            no_model,
        } => run_ocr(&data, scale, &out, draw, !no_model),
        Command::Detect {
            data,
            out,
            scale,
            no_model,
            show,
        } => detect::run(&data, &out, scale, !no_model, show.as_deref()),
        Command::Clean {
            data,
            out,
            save,
            only,
        } => run_clean(&data, &out, save, only.as_deref()),
        Command::Areas { data } => areas::run(&data),
        Command::Text { paths, out, wrap } => text::run(&paths, &out, wrap),
        Command::Generate {
            out,
            count,
            seed,
            only,
            browser,
        } => generate::run(&out, count, seed, only.as_deref(), browser),
    }
}

#[cfg(windows)]
fn run_ocr(data: &Path, scale: f32, out: &Path, draw: bool, model: bool) -> Result<()> {
    ocr::run(data, scale, out, draw, model)
}

#[cfg(not(windows))]
fn run_ocr(_data: &Path, _scale: f32, _out: &Path, _draw: bool, _model: bool) -> Result<()> {
    bail!("the OCR eval needs Windows for now")
}

#[cfg(windows)]
fn run_clean(data: &Path, out: &Path, save: bool, only: Option<&str>) -> Result<()> {
    clean::run(data, out, save, only)
}

#[cfg(not(windows))]
fn run_clean(_data: &Path, _out: &Path, _save: bool, _only: Option<&str>) -> Result<()> {
    bail!("cleaning images needs Windows for now")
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

/// Where a record's image sits: `images/<file name>` inside the data folder.
fn image_path(data: &Path, record: &Record) -> Result<PathBuf> {
    let file_name = Path::new(&record.image_path)
        .file_name()
        .with_context(|| format!("bad image path in {}", record.id))?;
    Ok(data.join("images").join(file_name))
}

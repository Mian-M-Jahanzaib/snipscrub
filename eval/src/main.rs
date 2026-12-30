//! Accuracy checks for SnipScrub against labeled screenshots, and a maker
//! of such screenshots.
//!
//! The data folder uses the ScreenLeak image-bench layout: a `*.jsonl` file
//! with one record per screenshot (its labeled sensitive spans), and the
//! images in an `images/` folder beside it.

// The checks run the Windows OCR engine; elsewhere only the stubs build.
#![cfg_attr(not(windows), allow(dead_code))]

mod draw;
mod fake;
mod fuzzy;
mod generate;
#[cfg(windows)]
mod ocr;
mod pages;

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
        /// A Chromium-based browser to render with (Microsoft Edge by default)
        #[arg(long)]
        browser: Option<PathBuf>,
    },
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
    match Cli::parse().command {
        Command::Ocr {
            data,
            scale,
            out,
            draw,
            no_model,
        } => run_ocr(&data, scale, &out, draw, !no_model),
        Command::Generate {
            out,
            count,
            seed,
            browser,
        } => generate::run(&out, count, seed, browser),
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

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "snipscrub",
    version,
    about = "Hide secrets and personal info in screenshots"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the text SnipScrub reads in an image, one line per row of text
    Ocr {
        /// PNG or JPEG file to read
        image: PathBuf,
        /// Enlarge the image this many times before reading (small text often reads better at 2)
        #[arg(long, default_value_t = 1.0)]
        scale: f32,
        /// Also print every word's box as x,y,width,height in pixels
        #[arg(long)]
        boxes: bool,
        /// Read only this part of the image, given as x,y,width,height in pixels
        #[arg(long, value_parser = parse_crop)]
        crop: Option<Crop>,
    },
}

#[derive(Clone, Copy)]
struct Crop {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

fn parse_crop(s: &str) -> Result<Crop, String> {
    let parts: Vec<u32> = s
        .split(',')
        .map(|p| p.trim().parse::<u32>())
        .collect::<Result<_, _>>()
        .map_err(|_| "expected four whole numbers: x,y,width,height".to_string())?;
    match parts[..] {
        [x, y, width, height] if width > 0 && height > 0 => Ok(Crop {
            x,
            y,
            width,
            height,
        }),
        _ => Err("expected x,y,width,height with a non-zero width and height".to_string()),
    }
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Ocr {
            image,
            scale,
            boxes,
            crop,
        } => ocr(&image, scale, boxes, crop),
    }
}

#[cfg(windows)]
fn ocr(path: &std::path::Path, scale: f32, boxes: bool, crop: Option<Crop>) -> Result<()> {
    use snipscrub_core::read::Reader;

    let mut image = image::open(path)
        .with_context(|| format!("couldn't open {}", path.display()))?
        .to_rgba8();
    if let Some(c) = crop {
        let (w, h) = image.dimensions();
        if c.x >= w || c.y >= h {
            anyhow::bail!("crop starts outside the {w}x{h} image");
        }
        let width = c.width.min(w - c.x);
        let height = c.height.min(h - c.y);
        image = image::imageops::crop_imm(&image, c.x, c.y, width, height).to_image();
    }
    let reader = Reader::new()?;
    let lines = reader.read(&image, scale)?;

    for line in &lines {
        println!("{}", line.text());
        if boxes {
            for word in &line.words {
                let r = word.rect;
                println!(
                    "    {:>5.0},{:>5.0},{:>4.0},{:>3.0}  {}",
                    r.x, r.y, r.width, r.height, word.text
                );
            }
        }
    }
    eprintln!("{} lines, language {}", lines.len(), reader.language()?);
    Ok(())
}

#[cfg(not(windows))]
fn ocr(_path: &std::path::Path, _scale: f32, _boxes: bool, _crop: Option<Crop>) -> Result<()> {
    anyhow::bail!("reading text needs Windows for now")
}

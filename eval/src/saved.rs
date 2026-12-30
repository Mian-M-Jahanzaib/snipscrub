//! Readings saved by `ocr`, one JSON line per image, so `detect` can score
//! the rules without reading every image again.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use snipscrub_core::{Line, Pass, Reading, Rect, Word};

/// Where an `ocr` run with these settings saves its readings.
pub fn path(out: &Path, data: &Path, scale: f32, model: bool) -> PathBuf {
    out.join(format!("readings-{}.jsonl", run_name(data, scale, model)))
}

/// The data folder's name and the reading settings, as report names use them.
pub fn run_name(data: &Path, scale: f32, model: bool) -> String {
    let dataset = data
        .file_name()
        .map_or_else(|| "data".into(), |name| name.to_string_lossy());
    let reader = if model { "" } else { "-no-model" };
    format!("{dataset}-scale-{scale}{reader}")
}

#[derive(Serialize, Deserialize)]
struct SavedReading {
    id: String,
    lines: Vec<SavedLine>,
    reread: Vec<[f32; 4]>,
    unreadable: Vec<[f32; 4]>,
}

#[derive(Serialize, Deserialize)]
struct SavedLine {
    pass: String,
    words: Vec<SavedWord>,
}

#[derive(Serialize, Deserialize)]
struct SavedWord {
    text: String,
    rect: [f32; 4],
}

/// One image's reading as a line of JSON.
pub fn line(id: &str, reading: &Reading) -> Result<String> {
    let saved = SavedReading {
        id: id.to_string(),
        lines: reading
            .lines
            .iter()
            .map(|line| SavedLine {
                pass: pass_name(line.pass).to_string(),
                words: line
                    .words
                    .iter()
                    .map(|w| SavedWord {
                        text: w.text.clone(),
                        rect: to_array(&w.rect),
                    })
                    .collect(),
            })
            .collect(),
        reread: reading.reread.iter().map(to_array).collect(),
        unreadable: reading.unreadable.iter().map(to_array).collect(),
    };
    Ok(serde_json::to_string(&saved)?)
}

/// Every reading in a saved file, by image id.
pub fn load(path: &Path) -> Result<BTreeMap<String, Reading>> {
    let text = fs::read_to_string(path).with_context(|| {
        format!(
            "no saved readings at {}: run `ocr` with the same --data, --out, --scale and \
             --no-model first",
            path.display()
        )
    })?;
    let mut readings = BTreeMap::new();
    for (i, json) in text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        let saved: SavedReading = serde_json::from_str(json)
            .with_context(|| format!("{} line {}", path.display(), i + 1))?;
        let mut lines = Vec::new();
        for line in saved.lines {
            let Some(pass) = pass_from(&line.pass) else {
                bail!(
                    "{} line {}: unknown pass {:?}",
                    path.display(),
                    i + 1,
                    line.pass
                );
            };
            lines.push(Line {
                words: line
                    .words
                    .into_iter()
                    .map(|w| Word {
                        text: w.text,
                        rect: from_array(w.rect),
                    })
                    .collect(),
                pass,
            });
        }
        let reading = Reading {
            lines,
            reread: saved.reread.into_iter().map(from_array).collect(),
            unreadable: saved.unreadable.into_iter().map(from_array).collect(),
        };
        readings.insert(saved.id, reading);
    }
    Ok(readings)
}

const PASSES: [(Pass, &str); 4] = [
    (Pass::First, "first"),
    (Pass::Second, "second"),
    (Pass::Model, "model"),
    (Pass::CodeLine, "code_line"),
];

fn pass_name(pass: Pass) -> &'static str {
    PASSES
        .iter()
        .find(|(p, _)| *p == pass)
        .map_or("first", |(_, name)| name)
}

fn pass_from(name: &str) -> Option<Pass> {
    PASSES.iter().find(|(_, n)| *n == name).map(|(p, _)| *p)
}

fn to_array(r: &Rect) -> [f32; 4] {
    [r.x, r.y, r.width, r.height]
}

pub fn from_array([x, y, width, height]: [f32; 4]) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_comes_back_as_it_was_saved() {
        let rect = Rect {
            x: 1.5,
            y: 2.0,
            width: 30.25,
            height: 10.0,
        };
        let reading = Reading {
            lines: vec![
                Line {
                    words: vec![Word {
                        text: "KEY=\"x\"".into(),
                        rect,
                    }],
                    pass: Pass::CodeLine,
                },
                Line {
                    words: vec![],
                    pass: Pass::Model,
                },
            ],
            reread: vec![rect],
            unreadable: vec![],
        };
        let dir = std::env::temp_dir().join(format!("snipscrub-saved-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("readings.jsonl");
        fs::write(&file, format!("{}\n", line("img_1", &reading).unwrap())).unwrap();
        let loaded = load(&file).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(loaded.get("img_1"), Some(&reading));
    }

    #[test]
    fn names_say_which_data_and_reader() {
        let data = Path::new("D:/sets/screenleak-sample");
        assert_eq!(run_name(data, 1.0, true), "screenleak-sample-scale-1");
        assert_eq!(
            run_name(data, 1.5, false),
            "screenleak-sample-scale-1.5-no-model"
        );
    }
}

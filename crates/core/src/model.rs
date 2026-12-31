//! The line model: reads one line of text from a crop of an image.
//!
//! It's PaddleOCR's PP-OCRv5 English text-line recognizer, exactly as
//! PaddlePaddle publishes it (`models/en_PP-OCRv5_mobile_rec`), run with
//! ONNX Runtime. Windows OCR skips or garbles code fonts such as Cascadia
//! Mono, most of all when text is glued together like `KEY=value`; this model
//! reads them (docs/decisions/0009). It only reads: finding where the lines
//! are is left to Windows OCR and the ink map.
//!
//! ONNX Runtime is loaded from a file we name, never by its bare name:
//! Windows keeps an older `onnxruntime.dll` of its own in System32. Its
//! telemetry is switched off (docs/decisions/0007).

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use image::RgbaImage;
use image::imageops::{self, FilterType};
use ort::environment::Environment;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::Tensor;

use crate::ink::ink_box;
use crate::{Rect, Word};

/// The model, built into the program so it can't go missing or be swapped.
const MODEL: &[u8] = include_bytes!("../models/en_PP-OCRv5_mobile_rec/inference.onnx");
/// The model's settings file, which lists the characters it can output.
const SETTINGS: &str = include_str!("../models/en_PP-OCRv5_mobile_rec/inference.yml");
/// The name of the model's input.
const INPUT: &str = "x";
/// Crops are scaled to this height before reading: the model expects it.
const INPUT_HEIGHT: u32 = 48;
/// Threads for one read, at most: on a four-core laptop a crop the size of a
/// key took 37 ms with one thread, 24 with two, 20 with four and 26 with
/// eight.
const MAX_THREADS: usize = 4;
/// Room left around the text in a crop, as a share of the text's height.
const MARGIN: f32 = 0.25;

/// Names `onnxruntime.dll` for development and tests. The app itself looks
/// next to its own program file.
pub const RUNTIME_VAR: &str = "SNIPSCRUB_ONNXRUNTIME";

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error(
        "ONNX Runtime wasn't found: put onnxruntime.dll next to {program}, or set {RUNTIME_VAR} to its full path"
    )]
    NoRuntime { program: String },
    #[error("couldn't load ONNX Runtime: {0}")]
    Load(#[from] ort::LoadDynamicError),
    #[error("ONNX Runtime failed: {0}")]
    Runtime(#[from] ort::Error),
    #[error("the model's settings file has no usable character list")]
    NoCharacters,
    #[error("the model's output doesn't match its character list")]
    Mismatch,
}

/// One line of text as the model read it, in the image's pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelLine {
    /// The words, split at the spaces the model read.
    pub words: Vec<Word>,
    /// The model's average certainty about the characters it output, 0 to 1.
    pub confidence: f32,
}

impl ModelLine {
    /// The words joined by single spaces.
    pub fn text(&self) -> String {
        let words: Vec<&str> = self.words.iter().map(|w| w.text.as_str()).collect();
        words.join(" ")
    }
}

/// What the model read in the strips of one screenshot, so it never reads
/// the same one twice: when the screenshot is read again with boxes painted
/// over parts of it, most strips are still the same. It holds the text of the
/// screenshot, so keep it only as long as that.
#[derive(Default)]
pub struct Strips {
    /// By a strip's width, height and a hash of its pixels.
    read: HashMap<(u32, u32, u64), Read>,
}

/// Reads single lines of text with the PP-OCRv5 model.
pub struct LineModel {
    session: Mutex<Session>,
    /// Output class `i` is `chars[i - 1]`. Class 0 means "no character here",
    /// and the class after the last character is a space.
    chars: Vec<char>,
}

impl LineModel {
    /// Loads ONNX Runtime (once per process) and the built-in model.
    pub fn load() -> Result<Self, ModelError> {
        let chars = characters(SETTINGS).ok_or(ModelError::NoCharacters)?;
        let environment = environment()?;
        let threads =
            std::thread::available_parallelism().map_or(MAX_THREADS, |n| n.get().min(MAX_THREADS));
        let mut builder = Session::builder(environment)?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(ort::Error::from)?
            .with_intra_threads(threads)
            .map_err(ort::Error::from)?
            // Every crop has a width of its own, and planning memory for each
            // new shape made a read three times slower (73 ms instead of 23).
            .with_memory_pattern(false)
            .map_err(ort::Error::from)?;
        let session = builder.commit_from_memory(MODEL)?;
        Ok(Self {
            session: Mutex::new(session),
            chars,
        })
    }

    /// Reads the text inside `area`, which may be loose: the crop is first
    /// fitted to the ink in it. `None` if the area holds no ink.
    pub fn read_area(
        &self,
        image: &RgbaImage,
        area: &Rect,
        strips: &mut Strips,
    ) -> Result<Option<ModelLine>, ModelError> {
        match ink_box(image, area) {
            Some(text) => self.read_box(image, &text, 0.0, image.width() as f32, strips),
            None => Ok(None),
        }
    }

    /// Reads one line whose box is already tight around its text, such as the
    /// words Windows OCR found on it. The crop leaves a margin around `text`
    /// but stays between `left` and `right`, so it can be kept from taking in
    /// parts of the words beside it.
    pub fn read_box(
        &self,
        image: &RgbaImage,
        text: &Rect,
        left: f32,
        right: f32,
        strips: &mut Strips,
    ) -> Result<Option<ModelLine>, ModelError> {
        let (width, height) = image.dimensions();
        let margin = (text.height * MARGIN).max(2.0);
        let room = text.expand(margin);
        let x = room.x.max(left);
        let room = Rect {
            x,
            width: room.right().min(right) - x,
            ..room
        };
        let (x0, y0, x1, y1) = room.pixel_bounds(width, height);
        if x1 <= x0 || y1 <= y0 {
            return Ok(None);
        }
        let strip = imageops::crop_imm(image, x0, y0, x1 - x0, y1 - y0).to_image();
        let mut pixels = DefaultHasher::new();
        strip.as_raw().hash(&mut pixels);
        let key = (strip.width(), strip.height(), pixels.finish());
        let read = match strips.read.get(&key) {
            Some(read) => read.clone(),
            None => {
                let read = self.read_strip(&strip)?;
                strips.read.insert(key, read.clone());
                read
            }
        };

        let line = Rect {
            x: x0 as f32,
            y: text.y,
            width: (x1 - x0) as f32,
            height: text.height,
        };
        // One output step covers this many pixels of the strip.
        let step = line.width / read.steps as f32;
        Ok(Some(ModelLine {
            words: place_words(image, split_words(&read), line, step),
            confidence: read.confidence,
        }))
    }

    /// Runs the model on one strip.
    fn read_strip(&self, strip: &RgbaImage) -> Result<Read, ModelError> {
        let (input, input_width) = prepare(strip);
        let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let tensor = Tensor::from_array((
            [1usize, 3, INPUT_HEIGHT as usize, input_width as usize],
            input,
        ))?;
        let outputs = session.run(ort::inputs![INPUT => tensor])?;
        let output = outputs.values().next().ok_or(ModelError::Mismatch)?;
        let (shape, probs) = output.try_extract_tensor::<f32>()?;
        let (steps, classes) = match shape[..] {
            [1, steps, classes] => (steps as usize, classes as usize),
            _ => return Err(ModelError::Mismatch),
        };
        if classes != self.chars.len() + 2 || steps == 0 {
            return Err(ModelError::Mismatch);
        }

        Ok(decode(probs, steps, classes, &self.chars))
    }
}

/// The process's one ONNX Runtime environment, created on first use.
fn environment() -> Result<&'static Environment, ModelError> {
    static ENVIRONMENT: OnceLock<Environment> = OnceLock::new();
    static CREATING: Mutex<()> = Mutex::new(());
    let _one_at_a_time = CREATING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(environment) = ENVIRONMENT.get() {
        return Ok(environment);
    }
    let created = ort::init_from(runtime_path()?)?
        .with_name("snipscrub")
        .with_telemetry(false)
        .build()?;
    Ok(ENVIRONMENT.get_or_init(|| created))
}

/// Where `onnxruntime.dll` is: the file `RUNTIME_VAR` names, or the one next
/// to this program. Always a full path, so Windows can't substitute its own.
fn runtime_path() -> Result<PathBuf, ModelError> {
    let program = std::env::current_exe().ok();
    let named = std::env::var_os(RUNTIME_VAR)
        .map(PathBuf::from)
        .and_then(|p| std::path::absolute(p).ok());
    let beside = program
        .as_deref()
        .and_then(|p| p.parent())
        .map(|dir| dir.join("onnxruntime.dll"));
    named
        .into_iter()
        .chain(beside)
        .find(|p| p.is_file())
        .ok_or_else(|| ModelError::NoRuntime {
            program: program
                .map_or_else(|| "this program".to_string(), |p| p.display().to_string()),
        })
}

/// The characters the model can output, from the `character_dict` list in its
/// settings file. Entries are YAML scalars: plain, or in single quotes with
/// `''` standing for one quote.
fn characters(settings: &str) -> Option<Vec<char>> {
    let mut lines = settings.lines().map(|l| l.trim_end_matches('\r'));
    lines.find(|l| l.trim() == "character_dict:")?;
    let mut chars = Vec::new();
    for line in lines {
        let Some(entry) = line.strip_prefix("  - ") else {
            break;
        };
        let value = match entry.strip_prefix('\'').and_then(|e| e.strip_suffix('\'')) {
            Some(quoted) => quoted.replace("''", "'"),
            None if entry.starts_with('"') => return None,
            None => entry.to_string(),
        };
        let mut one = value.chars();
        match (one.next(), one.next()) {
            (Some(c), None) => chars.push(c),
            _ => return None,
        }
    }
    (!chars.is_empty()).then_some(chars)
}

/// The model's input for a crop: scaled to 48 pixels high, keeping its
/// shape, as blue, green and red planes scaled to -1..1, the way PaddleOCR
/// trained it. Returns the values and the scaled width.
fn prepare(crop: &RgbaImage) -> (Vec<f32>, u32) {
    let (w, h) = crop.dimensions();
    let width = ((w as f32) * INPUT_HEIGHT as f32 / h.max(1) as f32)
        .round()
        .max(8.0) as u32;
    let resized = imageops::resize(crop, width, INPUT_HEIGHT, FilterType::Triangle);
    let plane = (width * INPUT_HEIGHT) as usize;
    let mut input = vec![0.0f32; 3 * plane];
    for (i, p) in resized.pixels().enumerate() {
        input[i] = p[2] as f32 / 127.5 - 1.0;
        input[plane + i] = p[1] as f32 / 127.5 - 1.0;
        input[2 * plane + i] = p[0] as f32 / 127.5 - 1.0;
    }
    (input, width)
}

/// What the model output, before it's placed in the image.
#[derive(Debug, Clone, PartialEq)]
struct Read {
    /// Each character with the first and last output step it was read at.
    chars: Vec<(char, usize, usize)>,
    /// How many steps there were.
    steps: usize,
    confidence: f32,
}

/// Turns the model's per-step class scores into text: the best class at each
/// step, with repeats merged and the "no character" class dropped.
fn decode(probs: &[f32], steps: usize, classes: usize, chars: &[char]) -> Read {
    let mut read: Vec<(char, usize, usize)> = Vec::new();
    let mut sum = 0.0;
    let mut previous = 0;
    for (t, scores) in probs.chunks_exact(classes).take(steps).enumerate() {
        let (best, p) =
            scores.iter().enumerate().fold(
                (0, f32::MIN),
                |acc, (i, &p)| if p > acc.1 { (i, p) } else { acc },
            );
        if best != 0 {
            if best == previous {
                if let Some(last) = read.last_mut() {
                    last.2 = t;
                }
            } else {
                let c = chars.get(best - 1).copied().unwrap_or(' ');
                read.push((c, t, t));
                sum += p;
            }
        }
        previous = best;
    }
    let confidence = if read.is_empty() {
        0.0
    } else {
        sum / read.len() as f32
    };
    Read {
        chars: read,
        steps,
        confidence,
    }
}

/// What was read, split into words at its spaces: each word's text and the
/// first and last output step its characters were read at.
fn split_words(read: &Read) -> Vec<(String, usize, usize)> {
    let mut words: Vec<(String, usize, usize)> = Vec::new();
    let mut in_word = false;
    for &(c, first, last) in &read.chars {
        if c.is_whitespace() {
            in_word = false;
        } else if let Some(word) = words.last_mut().filter(|_| in_word) {
            word.0.push(c);
            word.2 = last;
        } else {
            words.push((c.to_string(), first, last));
            in_word = true;
        }
    }
    words
}

/// Gives each word of `line` a box. The model only says roughly where each
/// character is, so a word gets the stretch of the line from halfway to the
/// word before it to halfway to the word after it, narrowed to the ink in
/// that stretch, and the line's full height. Steps count from `line.x`,
/// `step` pixels each.
fn place_words(
    image: &RgbaImage,
    words: Vec<(String, usize, usize)>,
    line: Rect,
    step: f32,
) -> Vec<Word> {
    let starts: Vec<f32> = words.iter().map(|w| line.x + w.1 as f32 * step).collect();
    let ends: Vec<f32> = words
        .iter()
        .map(|w| line.x + (w.2 + 1) as f32 * step)
        .collect();
    let last = words.len().saturating_sub(1);
    words
        .into_iter()
        .enumerate()
        .map(|(i, (text, _, _))| {
            let left = if i == 0 {
                line.x
            } else {
                (ends[i - 1] + starts[i]) / 2.0
            };
            let right = if i == last {
                line.right()
            } else {
                (ends[i] + starts[i + 1]) / 2.0
            };
            let stretch = Rect {
                x: left,
                width: right - left,
                ..line
            };
            let rect = match ink_box(image, &stretch) {
                Some(ink) => Rect {
                    x: ink.x,
                    width: ink.width,
                    ..stretch
                },
                None => Rect {
                    x: starts[i],
                    width: ends[i] - starts[i],
                    ..stretch
                },
            };
            Word { text, rect }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn reads_the_character_list_from_the_settings_file() {
        let chars = characters(SETTINGS).expect("character list");
        assert_eq!(chars.len(), 436);
        let start: String = chars[..12].iter().collect();
        assert_eq!(start, "0123456789AB");
        for c in ['_', '=', '\'', '"', '\\', '$', '@', '~', '`', '|'] {
            assert!(chars.contains(&c), "{c} is missing");
        }
    }

    #[test]
    fn character_list_unquotes_like_yaml() {
        let settings =
            "PostProcess:\n  character_dict:\n  - a\n  - ''''\n  - '#'\n  - \\\nnext: 1\n";
        assert_eq!(characters(settings), Some(vec!['a', '\'', '#', '\\']));
        assert_eq!(characters("character_dict:\n  - ab\n"), None);
        assert_eq!(characters("nothing here"), None);
    }

    /// Scores for `steps` steps where step `t` picks class `picks[t]`.
    fn scores(picks: &[usize], classes: usize) -> Vec<f32> {
        let mut probs = vec![0.0; picks.len() * classes];
        for (t, &c) in picks.iter().enumerate() {
            probs[t * classes + c] = 0.9;
        }
        probs
    }

    #[test]
    fn decoding_merges_repeats_and_drops_blanks() {
        let chars = ['a', 'b'];
        // a a _ a b b _ space b  (class 3 is the space)
        let picks = [1, 1, 0, 1, 2, 2, 0, 3, 2];
        let read = decode(&scores(&picks, 4), picks.len(), 4, &chars);
        let text: String = read.chars.iter().map(|c| c.0).collect();
        assert_eq!(text, "aab b");
        assert_eq!(read.chars[0], ('a', 0, 1));
        assert_eq!(read.chars[2], ('b', 4, 5));
        assert_eq!(read.chars[3], (' ', 7, 7));
        assert!((read.confidence - 0.9).abs() < 1e-6);
    }

    #[test]
    fn decoding_nothing_has_no_confidence() {
        let read = decode(&scores(&[0, 0, 0], 4), 3, 4, &['a', 'b']);
        assert!(read.chars.is_empty());
        assert_eq!(read.confidence, 0.0);
    }

    #[test]
    fn words_split_at_spaces() {
        let read = Read {
            chars: vec![
                (' ', 0, 0),
                ('K', 1, 2),
                ('=', 3, 3),
                (' ', 4, 5),
                ('v', 6, 7),
                (' ', 8, 8),
            ],
            steps: 9,
            confidence: 1.0,
        };
        assert_eq!(
            split_words(&read),
            vec![("K=".to_string(), 1, 3), ("v".to_string(), 6, 7)]
        );
    }

    #[test]
    fn word_boxes_fit_the_ink_between_their_neighbors() {
        // Two blobs of ink on one line: x 12..30 and x 50..58.
        let mut image = RgbaImage::from_pixel(80, 30, Rgba([255, 255, 255, 255]));
        for (from, to) in [(12, 30), (50, 58)] {
            for x in from..to {
                for y in 10..20 {
                    image.put_pixel(x, y, Rgba([0, 0, 0, 255]));
                }
            }
        }
        let line = Rect {
            x: 4.0,
            y: 8.0,
            width: 72.0,
            height: 14.0,
        };
        // Steps of 4 pixels from x 4: the model put the words a little off.
        let words = vec![("first".to_string(), 3, 5), ("second".to_string(), 12, 13)];
        let placed = place_words(&image, words, line, 4.0);
        let spans: Vec<(f32, f32)> = placed.iter().map(|w| (w.rect.x, w.rect.right())).collect();
        assert_eq!(spans, vec![(12.0, 30.0), (50.0, 58.0)]);
        assert!(
            placed
                .iter()
                .all(|w| w.rect.y == 8.0 && w.rect.height == 14.0)
        );
    }

    #[test]
    fn a_word_without_ink_keeps_the_models_estimate() {
        let image = RgbaImage::from_pixel(80, 30, Rgba([255, 255, 255, 255]));
        let line = Rect {
            x: 4.0,
            y: 8.0,
            width: 72.0,
            height: 14.0,
        };
        let placed = place_words(&image, vec![("x".to_string(), 2, 3)], line, 4.0);
        assert_eq!((placed[0].rect.x, placed[0].rect.width), (12.0, 8.0));
    }

    #[test]
    fn input_is_48_high_and_scaled_to_minus_one_one() {
        let crop = RgbaImage::from_pixel(40, 12, Rgba([255, 0, 0, 255]));
        let (input, width) = prepare(&crop);
        assert_eq!(width, 160);
        assert_eq!(input.len(), 3 * 160 * 48);
        let plane = 160 * 48;
        // Planes are blue, green, red.
        assert_eq!(input[0], -1.0);
        assert_eq!(input[plane], -1.0);
        assert_eq!(input[2 * plane], 1.0);
    }

    /// Needs ONNX Runtime: run with `cargo test -p snipscrub-core -- --ignored`
    /// and `SNIPSCRUB_ONNXRUNTIME` set to onnxruntime.dll.
    #[test]
    #[ignore = "needs onnxruntime.dll"]
    fn model_loads_and_is_unsure_of_a_blank_line() {
        let model = LineModel::load().expect("model");
        let image = RgbaImage::from_pixel(200, 30, Rgba([255, 255, 255, 255]));
        let area = Rect {
            x: 10.0,
            y: 5.0,
            width: 180.0,
            height: 16.0,
        };
        let mut strips = Strips::default();
        let nothing = model.read_area(&image, &area, &mut strips);
        assert_eq!(nothing.expect("read"), None);
        // Made to read a blank box, the model still outputs something, but
        // it isn't sure enough for the read step to use it.
        let read = model
            .read_box(&image, &area, 0.0, 200.0, &mut strips)
            .expect("read")
            .expect("line");
        assert!(read.confidence < crate::read::AREA_CONFIDENCE, "{read:?}");
    }
}

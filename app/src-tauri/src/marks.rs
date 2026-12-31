//! What's marked in a picture: what was found in it, and what the user wants
//! hidden.

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use snipscrub_core::{Rect, burn};

/// A part of a picture, in whole pixels.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[cfg(test)]
impl Area {
    pub fn holds(&self, x: u32, y: u32) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

/// Something private in a picture.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    /// What it is, for the user.
    pub name: String,
    /// What's painted over to hide it.
    pub boxes: Vec<Area>,
}

/// What the user wants hidden in a picture.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Choice {
    /// Which of the things that were found, by their place in the list.
    pub found: Vec<usize>,
    /// Boxes the user drew.
    pub own: Vec<Area>,
}

impl Choice {
    /// Everything that was found, and nothing else.
    pub fn all(found: &[Found]) -> Self {
        Self {
            found: (0..found.len()).collect(),
            own: Vec::new(),
        }
    }

    /// How many things it hides.
    pub fn hides(&self) -> usize {
        self.found.len() + self.own.len()
    }

    /// Everything that's painted over in a picture with `found` in it.
    pub fn boxes<'a>(&'a self, found: &'a [Found]) -> impl Iterator<Item = &'a Area> {
        let hidden = self.found.iter().filter_map(|place| found.get(*place));
        hidden.flat_map(|found| &found.boxes).chain(&self.own)
    }

    /// Paints over all of that in such a picture.
    pub fn paint(&self, image: &mut RgbaImage, found: &[Found]) {
        for area in self.boxes(found) {
            burn::fill(image, &Rect::from(*area));
        }
    }
}

impl From<Rect> for Area {
    /// For one that's in whole pixels already.
    fn from(rect: Rect) -> Self {
        Self {
            x: rect.x as u32,
            y: rect.y as u32,
            width: rect.width as u32,
            height: rect.height as u32,
        }
    }
}

impl From<Area> for Rect {
    fn from(area: Area) -> Self {
        Self {
            x: area.x as f32,
            y: area.y as f32,
            width: area.width as f32,
            height: area.height as f32,
        }
    }
}

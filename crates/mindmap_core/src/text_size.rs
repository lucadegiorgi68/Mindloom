//! The size of the text of the whole map.
use crate::model::MindMap;
use crate::rich::{MAX_SIZE, MIN_SIZE};

/// Size of plain text in a new map, and in files that do not say.
pub const DEFAULT_TEXT_SIZE: f32 = 20.0;
/// How much larger than plain text a new central idea is.
pub(crate) const CENTRAL_SCALE: f32 = 1.5;

/// Sizes this close to a hundredth are that hundredth, so that going to another
/// size of the map and back gives the same numbers.
const ROUNDING: f32 = 0.0005;

pub(crate) fn default_text_size() -> f32 {
    DEFAULT_TEXT_SIZE
}

fn scaled(size: f32, by: f32) -> f32 {
    let exact = size * by;
    let tidy = (exact * 100.0).round() / 100.0;
    if (exact - tidy).abs() < ROUNDING {
        tidy
    } else {
        exact
    }
}

impl MindMap {
    /// Least and most the size of the map can be: past them some text, or a new
    /// central idea, would leave the sizes a text can have.
    pub fn text_size_range(&self) -> (f32, f32) {
        let now = self.text_size;
        let (mut least, mut most) = (MIN_SIZE, MAX_SIZE / CENTRAL_SCALE);
        let sizes = self.nodes.values().flat_map(|n| {
            let words = n.spans.iter().filter_map(|s| s.style.size);
            std::iter::once(n.font_size).chain(words)
        });
        for s in sizes.filter(|s| s.is_finite() && *s > 0.0) {
            least = least.max(now * MIN_SIZE / s);
            most = most.min(now * MAX_SIZE / s);
        }
        // Whole numbers inside the limits. The size it has is always allowed.
        let least = (least - ROUNDING).ceil().min(now);
        let most = (most + ROUNDING).floor().max(now);
        (least, most)
    }

    /// Resizes every text of the map in proportion, so that plain text gets this
    /// size, or the nearest one allowed. False if nothing changes.
    pub fn set_text_size(&mut self, size: f32) -> bool {
        if !size.is_finite() {
            return false;
        }
        let (least, most) = self.text_size_range();
        let size = size.round().clamp(least, most);
        if size == self.text_size {
            return false;
        }
        let by = size / self.text_size;
        for n in self.nodes.values_mut() {
            n.font_size = scaled(n.font_size, by);
            for s in &mut n.spans {
                s.style.size = s.style.size.map(|s| scaled(s, by));
            }
        }
        self.text_size = size;
        true
    }

    /// Replaces a size that makes no sense, from a damaged file.
    pub fn check_text_size(&mut self) {
        if !(MIN_SIZE..=MAX_SIZE).contains(&self.text_size) {
            self.text_size = DEFAULT_TEXT_SIZE;
        }
    }
}

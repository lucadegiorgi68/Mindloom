//! The size of the text of the whole map.
use crate::model::MindMap;
use crate::rich::{MAX_SIZE, MIN_SIZE};

/// Size of plain text in a new map, and in files that do not say.
pub const DEFAULT_TEXT_SIZE: f32 = 20.0;
/// How much larger than plain text the central idea of a new map is.
pub(crate) const CENTRAL_SCALE: f32 = 1.5;

pub(crate) fn default_text_size() -> f32 {
    DEFAULT_TEXT_SIZE
}

impl MindMap {
    /// Gives every text of the map this size, or the nearest one allowed:
    /// central ideas and words with a size of their own too. False if nothing
    /// changes.
    pub fn set_text_size(&mut self, size: f32) -> bool {
        if !size.is_finite() {
            return false;
        }
        let size = size.round().clamp(MIN_SIZE, MAX_SIZE);
        let mut changed = size != self.text_size;
        self.text_size = size;
        for n in self.nodes.values_mut() {
            changed |= n.font_size != size || n.spans.iter().any(|s| s.style.size.is_some());
            n.font_size = size;
            for s in &mut n.spans {
                s.style.size = None;
            }
            n.spans.retain(|s| s.style.any());
        }
        changed
    }

    /// Replaces a size that makes no sense, from a damaged file.
    pub fn check_text_size(&mut self) {
        if !(MIN_SIZE..=MAX_SIZE).contains(&self.text_size) {
            self.text_size = DEFAULT_TEXT_SIZE;
        }
    }
}

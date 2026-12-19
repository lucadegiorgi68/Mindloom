//! The shadows of the whole map: which they are, and how they are drawn.
use crate::geom::Rect;
use crate::model::MindMap;
use crate::scene::mix;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shadows {
    #[default]
    None,
    Soft,
    Strong,
}

/// Room around what casts a shadow for its line, half of the thickest one, and
/// for a hand drawn frame that does not fill its rectangle.
const MARGIN: f32 = 12.0;

/// The filters that draw the shadows of a scene, one for each thing that casts
/// one, as its size decides how far the filter has to reach.
pub(crate) struct Shades {
    kind: Shadows,
    color: String,
    opacity: f32,
    pub filters: String,
}

impl MindMap {
    /// False if nothing changes.
    pub fn set_shadows(&mut self, shadows: Shadows) -> bool {
        let changed = shadows != self.shadows;
        self.shadows = shadows;
        changed
    }

    pub(crate) fn shades(&self) -> Shades {
        // On a dark ground a light shadow would not be seen.
        let opacity = match (self.shadows, self.on_dark()) {
            (Shadows::Strong, false) => 0.5,
            (Shadows::Strong, true) => 0.9,
            (_, false) => 0.32,
            (_, true) => 0.65,
        };
        Shades {
            kind: self.shadows,
            color: mix(self.ground(), "#000000", 0.8),
            opacity,
            filters: String::new(),
        }
    }
}

impl Shades {
    /// The shadow of a frame, to be given to a filled copy of it drawn first.
    /// Only what falls outside is drawn, so an empty frame stays clean.
    /// Returns the name of the filter, None without shadows.
    pub fn frame(&mut self, name: String, r: &Rect) -> Option<String> {
        self.add(name, r, "<feComposite in2=\"SourceAlpha\" operator=\"out\"/>")
    }

    /// The shadow of something solid, drawn together with it.
    pub fn solid(&mut self, name: String, r: &Rect) -> Option<String> {
        let both = "<feMerge><feMergeNode/><feMergeNode in=\"SourceGraphic\"/></feMerge>";
        self.add(name, r, both)
    }

    fn add(&mut self, name: String, r: &Rect, last: &str) -> Option<String> {
        let (blur, drop) = match self.kind {
            Shadows::None => return None,
            Shadows::Soft => (4.0, 3.0),
            Shadows::Strong => (7.0, 6.0),
        };
        // In parts of the size, so it follows a picture while it is resized.
        let reach = blur * 3.0 + drop + MARGIN;
        let (x, y) = (reach / r.w.max(1.0), reach / r.h.max(1.0));
        let _ = write!(
            self.filters,
            "<filter id=\"{name}\" x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" color-interpolation-filters=\"sRGB\"><feGaussianBlur in=\"SourceAlpha\" stdDeviation=\"{blur}\"/><feOffset dy=\"{drop}\" result=\"fallen\"/><feFlood flood-color=\"{}\" flood-opacity=\"{}\"/><feComposite in2=\"fallen\" operator=\"in\"/>{last}</filter>",
            -x, -y, 1.0 + x * 2.0, 1.0 + y * 2.0, self.color, self.opacity
        );
        Some(name)
    }
}

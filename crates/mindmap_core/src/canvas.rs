//! The ground the map is drawn on: its colour and its pattern.
use crate::model::MindMap;
use crate::scene::{ink_on, mix, INK_LIGHT};
use serde::{Deserialize, Serialize};

/// Grounds of a map without a colour of its own.
const CANVAS_LIGHT: &str = "#ffffff";
const CANVAS_DARK: &str = "#1c1f26";
/// Side of the square the pattern repeats, in units of the canvas.
const TILE: f32 = 24.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pattern {
    #[default]
    None,
    Dots,
    Lines,
    Grid,
}

/// The ground, ready to draw.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneCanvas {
    pub color: String,
    /// True if the colour was chosen, false if it is the one of the mode.
    pub chosen: bool,
    /// Colour of a text with nothing behind it.
    pub text_color: String,
    pub pattern: Pattern,
    /// The square that repeats from the origin, as SVG shapes. Empty without a
    /// pattern.
    pub tile: String,
    pub tile_size: f32,
}

/// True for `#rrggbb`.
pub fn is_hex(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit())
}

impl MindMap {
    /// The colour of the canvas, chosen or of the mode.
    pub fn ground(&self) -> &str {
        match &self.canvas {
            Some(c) => c,
            None if self.dark_mode => CANVAS_DARK,
            None => CANVAS_LIGHT,
        }
    }

    /// True if what is drawn on the canvas has to be light.
    pub(crate) fn on_dark(&self) -> bool {
        ink_on(self.ground()) == INK_LIGHT
    }

    /// None gives back the colour of the mode. False if nothing changes, or if
    /// it is not a colour.
    pub fn set_canvas(&mut self, color: Option<String>, pattern: Pattern) -> bool {
        if color.as_deref().is_some_and(|c| !is_hex(c)) {
            return false;
        }
        let changed = color != self.canvas || pattern != self.pattern;
        self.canvas = color;
        self.pattern = pattern;
        changed
    }

    /// Drops what is not a colour, from a damaged file: it goes in the page and
    /// in the exports.
    pub fn check_canvas(&mut self) {
        self.canvas = self.canvas.take().filter(|c| is_hex(c));
    }

    pub(crate) fn scene_canvas(&self) -> SceneCanvas {
        let ground = self.ground();
        let ink = ink_on(ground);
        let half = TILE / 2.0;
        let line = mix(ground, ink, 0.13);
        let tile = match self.pattern {
            Pattern::None => String::new(),
            Pattern::Dots => format!(
                "<circle cx=\"{half}\" cy=\"{half}\" r=\"1.3\" fill=\"{}\"/>",
                mix(ground, ink, 0.28)
            ),
            Pattern::Lines => {
                format!("<path d=\"M0 {half}H{TILE}\" fill=\"none\" stroke=\"{line}\"/>")
            }
            Pattern::Grid => format!(
                "<path d=\"M0 {half}H{TILE}M{half} 0V{TILE}\" fill=\"none\" stroke=\"{line}\"/>"
            ),
        };
        SceneCanvas {
            color: ground.to_string(),
            chosen: self.canvas.is_some(),
            text_color: ink.to_string(),
            pattern: self.pattern,
            tile,
            tile_size: TILE,
        }
    }
}

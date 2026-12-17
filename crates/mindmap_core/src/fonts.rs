//! The font catalogue. The UI and the SVG exporter both read from here, so
//! a font is defined in exactly one place. Font files live in `ui/fonts`.

pub struct FontInfo {
    /// Name stored in map files and shown in the picker.
    pub name: &'static str,
    /// CSS `font-family` value with generic fallbacks.
    pub stack: &'static str,
    /// Average glyph width as a fraction of the font size. Only used for
    /// characters the font lacks: the others have their real width in
    /// `font_metrics`.
    pub width: f32,
    /// (weight, file name) pairs available in `ui/fonts`.
    pub files: &'static [(u16, &'static str)],
}

pub const DEFAULT_FONT: &str = "Open Sans";

pub const FONTS: &[FontInfo] = &[
    FontInfo {
        name: "Open Sans",
        stack: "'Open Sans', 'Segoe UI', sans-serif",
        width: 0.53,
        files: &[
            (400, "open-sans-latin-400-normal.woff2"),
            (700, "open-sans-latin-700-normal.woff2"),
        ],
    },
    FontInfo {
        name: "Montserrat",
        stack: "'Montserrat', 'Segoe UI', sans-serif",
        width: 0.57,
        files: &[
            (400, "montserrat-latin-400-normal.woff2"),
            (700, "montserrat-latin-700-normal.woff2"),
        ],
    },
    FontInfo {
        name: "Lora",
        stack: "'Lora', Georgia, serif",
        width: 0.53,
        files: &[
            (400, "lora-latin-400-normal.woff2"),
            (700, "lora-latin-700-normal.woff2"),
        ],
    },
    FontInfo {
        name: "Caveat",
        stack: "'Caveat', 'Segoe Print', cursive",
        width: 0.39,
        files: &[
            (400, "caveat-latin-400-normal.woff2"),
            (700, "caveat-latin-700-normal.woff2"),
        ],
    },
    FontInfo {
        name: "Patrick Hand",
        stack: "'Patrick Hand', 'Segoe Print', cursive",
        width: 0.41,
        files: &[(400, "patrick-hand-latin-400-normal.woff2")],
    },
    FontInfo {
        name: "Pacifico",
        stack: "'Pacifico', 'Brush Script MT', cursive",
        width: 0.49,
        files: &[(400, "pacifico-latin-400-normal.woff2")],
    },
    FontInfo {
        name: "Source Code Pro",
        stack: "'Source Code Pro', Consolas, monospace",
        width: 0.61,
        files: &[
            (400, "source-code-pro-latin-400-normal.woff2"),
            (700, "source-code-pro-latin-700-normal.woff2"),
        ],
    },
];

pub fn find(name: &str) -> Option<&'static FontInfo> {
    FONTS.iter().find(|f| f.name == name)
}

/// Unknown names fall back to the default font instead of failing, so a map
/// edited by hand or saved by a newer version still opens.
pub fn resolve(name: &str) -> &'static FontInfo {
    find(name).unwrap_or_else(|| find(DEFAULT_FONT).expect("default font exists"))
}

/// Width of one line of text, from the real advance widths of the font. The
/// nearest shipped weight is used, like the browser does. Kerning is ignored.
pub fn text_width(text: &str, font: &str, bold: bool, font_size: f32) -> f32 {
    let info = resolve(font);
    let want = if bold { 700 } else { 400 };
    let table = info
        .files
        .iter()
        .min_by_key(|(w, _)| (*w as i32 - want).abs())
        .and_then(|(_, file)| crate::font_metrics::advances(file))
        .unwrap_or(&[]);
    let ems: f32 = text
        .chars()
        .map(|c| advance(table, c).unwrap_or_else(|| fallback_advance(info, c)))
        .sum();
    ems * font_size
}

fn advance(table: crate::font_metrics::Advances, c: char) -> Option<f32> {
    let c = c as u32;
    table.iter().find_map(|(first, widths)| {
        let i = c.checked_sub(*first)? as usize;
        widths.get(i).map(|w| *w as f32 / 1000.0)
    })
}

/// The system draws characters the font lacks: ideographs are about one em
/// wide, emoji a little more.
fn fallback_advance(info: &FontInfo, c: char) -> f32 {
    match c as u32 {
        0x1f000.. => 1.4,
        0x1100.. if !(0x1e00..0x2e80).contains(&(c as u32)) => 1.0,
        _ => info.width,
    }
}

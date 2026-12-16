//! The content of a label: plain text with formulas between `\(` and `\)`.
//! The text of the node, LaTeX included, is the only source of truth.
use crate::fonts::text_width;
use crate::model::{MindMap, Node};
use serde::{Deserialize, Serialize};

/// Formulas are set slightly larger than the text, whose letters are taller
/// than those of the formula font at the same size.
const FORMULA_SCALE: f32 = 1.1;
/// Height of a line of text, split around its baseline (fractions of the size).
const TEXT_ASCENT: f32 = 0.95;
const TEXT_DESCENT: f32 = 0.35;
/// Air above and below a formula, as a fraction of the font size.
const FORMULA_AIR: f32 = 0.12;

/// A formula as written in a label.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Formula {
    /// LaTeX source, without the delimiters.
    pub tex: String,
    /// True when it stands alone on its line, and so is set in the large style.
    pub display: bool,
}

impl Formula {
    /// Name of its rendering in the map. The style is part of it, because the
    /// same source looks different in the two styles.
    pub fn key(&self) -> String {
        format!("{}:{}", if self.display { "d" } else { "i" }, self.tex)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Segment {
    Text(String),
    Formula(Formula),
}

/// Byte offset of the next `\(` or `\)` (per `bracket`), skipping any other
/// escaped character, so the `\\(` of a LaTeX line break is not a delimiter.
fn find_delimiter(s: &str, bracket: char) -> Option<usize> {
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some((_, n)) if n == bracket => return Some(i),
                Some(_) => {}
                None => return None,
            }
        }
    }
    None
}

fn parse_line(line: &str) -> Vec<Segment> {
    let mut out = vec![];
    let mut text = String::new();
    let mut rest = line;
    while let Some(open) = find_delimiter(rest, '(') {
        let body = &rest[open + 2..];
        let Some(close) = find_delimiter(body, ')') else {
            break; // never closed: ordinary text
        };
        let tex = body[..close].trim();
        let after = &body[close + 2..];
        if tex.is_empty() {
            text.push_str(&rest[..rest.len() - after.len()]);
        } else {
            text.push_str(&rest[..open]);
            if !text.is_empty() {
                out.push(Segment::Text(std::mem::take(&mut text)));
            }
            out.push(Segment::Formula(Formula {
                tex: tex.to_string(),
                display: false,
            }));
        }
        rest = after;
    }
    text.push_str(rest);
    if !text.is_empty() {
        out.push(Segment::Text(text));
    }
    // A formula with nothing but blanks around it has the line for itself.
    let blank = |s: &Segment| matches!(s, Segment::Text(t) if t.trim().is_empty());
    if out.iter().filter(|s| !blank(s)).count() == 1 {
        if let Some(Segment::Formula(f)) = out.iter().find(|s| !blank(s)) {
            return vec![Segment::Formula(Formula {
                tex: f.tex.clone(),
                display: true,
            })];
        }
    }
    out
}

/// Splits a label in lines, and each line in text and formulas.
pub fn parse(text: &str) -> Vec<Vec<Segment>> {
    text.lines().map(parse_line).collect()
}

/// Every formula of a label, in reading order.
pub fn formulas(text: &str) -> Vec<Formula> {
    // Most labels have none: skip the work.
    if !text.contains("\\(") {
        return vec![];
    }
    parse(text)
        .into_iter()
        .flatten()
        .filter_map(|s| match s {
            Segment::Formula(f) => Some(f),
            Segment::Text(_) => None,
        })
        .collect()
}

/// One piece of a label that holds formulas, placed on the canvas.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Run {
    /// Text starting at x, with its baseline at y.
    Text { x: f32, y: f32, text: String },
    /// A formula, by the key of its rendering, to draw scaled by `scale` with
    /// its origin (left end of the baseline) at (x, y).
    Formula {
        x: f32,
        y: f32,
        scale: f32,
        key: String,
    },
}

struct Line {
    /// Runs with x from the start of the line and y from its baseline.
    runs: Vec<Run>,
    width: f32,
    ascent: f32,
    descent: f32,
}

/// A label with formulas, measured and ready to be placed.
pub struct Block {
    lines: Vec<Line>,
    pub width: f32,
    pub height: f32,
}

/// Measures the label of a node, or returns None if it has no formula and is
/// plain text. A formula not rendered yet counts, and shows, as its source.
pub fn block(map: &MindMap, n: &Node) -> Option<Block> {
    if formulas(&n.text).is_empty() {
        return None;
    }
    let size = n.font_size;
    let lines: Vec<Line> = parse(&n.text)
        .iter()
        .map(|segments| {
            let mut line = Line {
                runs: vec![],
                width: 0.0,
                ascent: size * TEXT_ASCENT,
                descent: size * TEXT_DESCENT,
            };
            for s in segments {
                let source;
                let text = match s {
                    Segment::Text(t) => t,
                    Segment::Formula(f) => {
                        let key = f.key();
                        if let Some(r) = map.formulas.get(&key) {
                            let scale = size * FORMULA_SCALE / 1000.0;
                            line.runs.push(Run::Formula {
                                x: line.width,
                                y: 0.0,
                                scale,
                                key,
                            });
                            line.width += r.width * scale;
                            let air = size * FORMULA_AIR;
                            line.ascent = line.ascent.max(r.ascent * scale + air);
                            line.descent = line.descent.max(r.depth * scale + air);
                            continue;
                        }
                        source = format!("\\({}\\)", f.tex);
                        &source
                    }
                };
                // SVG drops leading blanks, so they become distance instead.
                let shown = text.trim_start();
                let blank = &text[..text.len() - shown.len()];
                let start = line.width + text_width(blank, &n.font, n.bold, size);
                line.width = start + text_width(shown, &n.font, n.bold, size);
                if !shown.is_empty() {
                    line.runs.push(Run::Text {
                        x: start,
                        y: 0.0,
                        text: shown.to_string(),
                    });
                }
            }
            line
        })
        .collect();
    Some(Block {
        width: lines.iter().map(|l| l.width).fold(size, f32::max),
        height: lines.iter().map(|l| l.ascent + l.descent).sum(),
        lines,
    })
}

impl Block {
    /// Places the runs, each line centred on `cx`, from `top` down.
    pub fn place(self, cx: f32, top: f32) -> Vec<Run> {
        let mut out = vec![];
        let mut y0 = top;
        for line in self.lines {
            let (x0, base) = (cx - line.width / 2.0, y0 + line.ascent);
            for mut run in line.runs {
                match &mut run {
                    Run::Text { x, y, .. } | Run::Formula { x, y, .. } => {
                        *x += x0;
                        *y += base;
                    }
                }
                out.push(run);
            }
            y0 += line.ascent + line.descent;
        }
        out
    }
}

//! The content of a label: plain text with formulas between `\(` and `\)`.
//! The text of the node, LaTeX included, is the only source of truth.
use crate::fonts::text_width;
use crate::model::{MindMap, Node};
use crate::rich::{self, ListKind, Marks};
use serde::{Deserialize, Serialize};
use std::ops::Range;

/// Formulas are set slightly larger than the text, whose letters are taller
/// than those of the formula font at the same size.
const FORMULA_SCALE: f32 = 1.1;
/// Height of a line of text, split around its baseline (fractions of the size).
const TEXT_ASCENT: f32 = 0.95;
const TEXT_DESCENT: f32 = 0.35;
/// Air above and below a formula, as a fraction of the font size.
const FORMULA_AIR: f32 = 0.12;
/// Space between the sign of a list item and its text, same unit.
const LIST_GAP: f32 = 0.4;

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

/// Splits a line in text and formulas, each with the bytes it covers.
fn parse_line(line: &str) -> Vec<(Segment, Range<usize>)> {
    let mut out = vec![];
    // Where the text not yet handed out starts, and where to look next.
    let (mut start, mut at) = (0, 0);
    while let Some(open) = find_delimiter(&line[at..], '(').map(|i| at + i) {
        let body = open + 2;
        let Some(close) = find_delimiter(&line[body..], ')').map(|i| body + i) else {
            break; // never closed: ordinary text
        };
        at = close + 2;
        let tex = line[body..close].trim();
        if tex.is_empty() {
            continue; // stays part of the text
        }
        if start < open {
            out.push((Segment::Text(line[start..open].to_string()), start..open));
        }
        let formula = Formula {
            tex: tex.to_string(),
            display: false,
        };
        out.push((Segment::Formula(formula), open..at));
        start = at;
    }
    if start < line.len() {
        out.push((Segment::Text(line[start..].to_string()), start..line.len()));
    }
    // A formula with nothing but blanks around it has the line for itself.
    let blank = |s: &Segment| matches!(s, Segment::Text(t) if t.trim().is_empty());
    if out.iter().filter(|(s, _)| !blank(s)).count() == 1 {
        if let Some((Segment::Formula(f), r)) = out.iter().find(|(s, _)| !blank(s)) {
            let alone = Formula {
                tex: f.tex.clone(),
                display: true,
            };
            return vec![(Segment::Formula(alone), r.clone())];
        }
    }
    out
}

/// Splits a label in lines, and each line in text and formulas.
pub fn parse(text: &str) -> Vec<Vec<Segment>> {
    text.lines()
        .map(|l| parse_line(l).into_iter().map(|(s, _)| s).collect())
        .collect()
}

/// A piece of a line: text in one style, or a formula with the style of the
/// text it was written in (only its source can show it).
pub struct Piece {
    pub segment: Segment,
    pub marks: Marks,
}

/// The lines of a node with their formatting, in text and formulas.
pub fn pieces(n: &Node) -> Vec<(ListKind, Vec<Piece>)> {
    rich::styled_lines(n)
        .iter()
        .map(|l| {
            let mut out = vec![];
            for (segment, r) in parse_line(l.text) {
                let first = l.text[..r.start].chars().count();
                match segment {
                    Segment::Text(t) => {
                        let marks = &l.marks[first..];
                        out.extend(rich::parts(&t, marks).into_iter().map(|p| Piece {
                            segment: Segment::Text(p.text),
                            marks: p.marks,
                        }));
                    }
                    formula => out.push(Piece {
                        segment: formula,
                        marks: l.marks[first],
                    }),
                }
            }
            (l.list, out)
        })
        .collect()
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

/// One piece of a label with formulas, mixed styles or lists, placed on the
/// canvas.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Run {
    /// Text starting at x, with its baseline at y.
    Text {
        x: f32,
        y: f32,
        text: String,
        marks: Marks,
    },
    /// A formula, by the key of its rendering, to draw scaled by `scale` with
    /// its origin (left end of the baseline) at (x, y).
    Formula {
        x: f32,
        y: f32,
        scale: f32,
        key: String,
    },
}

impl Run {
    fn shift(&mut self, dx: f32, dy: f32) {
        match self {
            Run::Text { x, y, .. } | Run::Formula { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
        }
    }
}

struct Line {
    /// Runs with x from the start of the line and y from its baseline.
    runs: Vec<Run>,
    width: f32,
    ascent: f32,
    descent: f32,
    /// True for an item of a list.
    item: bool,
}

/// A label measured piece by piece and ready to be placed.
pub struct Block {
    lines: Vec<Line>,
    pub width: f32,
    pub height: f32,
}

/// Measures the label of a node, or returns None if it is plain text in one
/// style. A formula not rendered yet counts, and shows, as its source.
pub fn block(map: &MindMap, n: &Node) -> Option<Block> {
    if !rich::is_mixed(n) && formulas(&n.text).is_empty() {
        return None;
    }
    let size = n.font_size;
    let content = pieces(n);
    let signs = rich::list_signs(content.iter().map(|(kind, _)| *kind));
    let mut lines: Vec<Line> = content
        .iter()
        .map(|(kind, pieces)| {
            let mut line = Line {
                runs: vec![],
                width: 0.0,
                ascent: size * TEXT_ASCENT,
                descent: size * TEXT_DESCENT,
                item: *kind != ListKind::None,
            };
            for p in pieces {
                let marks = p.marks;
                let source;
                let text: &str = match &p.segment {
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
                // Leading blanks become distance, unless a stroke runs along
                // them and they have to be drawn.
                let shown = if marks.underline || marks.strike {
                    text
                } else {
                    text.trim_start()
                };
                let blank = &text[..text.len() - shown.len()];
                let start = line.width + text_width(blank, &n.font, marks.bold, size);
                line.width = start + text_width(shown, &n.font, marks.bold, size);
                if !shown.is_empty() {
                    line.runs.push(Run::Text {
                        x: start,
                        y: 0.0,
                        text: shown.to_string(),
                        marks,
                    });
                }
            }
            line
        })
        .collect();
    // Items make room for the widest sign of the label, and the signs end
    // where the text is about to start.
    let sign_width = |s: &str| text_width(s, &n.font, n.bold, size);
    let widest = signs
        .iter()
        .flatten()
        .map(|s| sign_width(s))
        .fold(0.0, f32::max);
    let gap = size * LIST_GAP;
    for (line, sign) in lines.iter_mut().zip(signs) {
        let Some(sign) = sign else { continue };
        for run in &mut line.runs {
            run.shift(widest + gap, 0.0);
        }
        line.width += widest + gap;
        line.runs.insert(
            0,
            Run::Text {
                x: widest - sign_width(&sign),
                y: 0.0,
                text: sign,
                marks: Marks {
                    bold: n.bold,
                    italic: n.italic,
                    ..Marks::default()
                },
            },
        );
    }
    Some(Block {
        width: lines.iter().map(|l| l.width).fold(size, f32::max),
        height: lines.iter().map(|l| l.ascent + l.descent).sum(),
        lines,
    })
}

impl Block {
    /// Places the runs from `top` down, each line centred on `cx`. Items that
    /// follow each other share their left edge and are centred together.
    pub fn place(self, cx: f32, top: f32) -> Vec<Run> {
        let mut out = vec![];
        let mut y0 = top;
        for group in self.lines.chunk_by(|a, b| a.item && b.item) {
            let width = group.iter().map(|l| l.width).fold(0.0, f32::max);
            for line in group {
                for run in &line.runs {
                    let mut run = run.clone();
                    run.shift(cx - width / 2.0, y0 + line.ascent);
                    out.push(run);
                }
                y0 += line.ascent + line.descent;
            }
        }
        out
    }
}

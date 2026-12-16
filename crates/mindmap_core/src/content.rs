//! The content of a label: plain text with formulas between `\(` and `\)`.
//! The text of the node, LaTeX included, is the only source of truth.
use crate::fonts::text_width;
use crate::model::{MindMap, Node};
use crate::rich::{self, Align, ListKind, Marks, Style};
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
    pub style: Style,
}

/// A line of a label with its formatting, in text and formulas.
pub struct PieceLine {
    pub list: ListKind,
    pub align: Align,
    pub pieces: Vec<Piece>,
}

/// The lines of a node with their formatting, in text and formulas.
pub fn pieces(n: &Node) -> Vec<PieceLine> {
    rich::styled_lines(n)
        .iter()
        .map(|l| {
            let mut out = vec![];
            for (segment, r) in parse_line(l.text) {
                let first = l.text[..r.start].chars().count();
                match segment {
                    Segment::Text(t) => {
                        let styles = &l.styles[first..];
                        out.extend(rich::parts(&t, styles).into_iter().map(|p| Piece {
                            segment: Segment::Text(p.text),
                            style: p.style,
                        }));
                    }
                    formula => out.push(Piece {
                        segment: formula,
                        style: l.styles[first].clone(),
                    }),
                }
            }
            PieceLine {
                list: l.list,
                align: l.align,
                pieces: out,
            }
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

/// One piece of a label with formulas, mixed styles, lists or aligned lines,
/// placed on the canvas.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Run {
    /// Text starting at x, with its baseline at y.
    Text {
        x: f32,
        y: f32,
        text: String,
        marks: Marks,
        /// Font name from the catalogue.
        font: String,
        size: f32,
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
    align: Align,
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
    let content = pieces(n);
    let signs = rich::list_signs(content.iter().map(|l| l.list));
    let mut lines: Vec<Line> = content
        .iter()
        .map(|l| {
            // As tall as its tallest piece; an empty one as the node's text.
            let tallest = l.pieces.iter().map(|p| p.style.size_in(n));
            let tallest = tallest.reduce(f32::max).unwrap_or(n.font_size);
            let mut line = Line {
                runs: vec![],
                width: 0.0,
                ascent: tallest * TEXT_ASCENT,
                descent: tallest * TEXT_DESCENT,
                item: l.list != ListKind::None,
                align: l.align,
            };
            for p in &l.pieces {
                let marks = p.style.marks;
                let (font, size) = (p.style.font_in(n), p.style.size_in(n));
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
                let start = line.width + text_width(blank, font, marks.bold, size);
                line.width = start + text_width(shown, font, marks.bold, size);
                if !shown.is_empty() {
                    line.runs.push(Run::Text {
                        x: start,
                        y: 0.0,
                        text: shown.to_string(),
                        marks,
                        font: font.to_string(),
                        size,
                    });
                }
            }
            line
        })
        .collect();
    // Items make room for the widest sign of the label, and the signs end
    // where the text is about to start. A sign looks like the text after it.
    let signs: Vec<_> = content
        .iter()
        .zip(signs)
        .map(|(l, sign)| {
            let sign = sign?;
            let style = l.pieces.first().map(|p| p.style.clone());
            let style = style.unwrap_or_default();
            let (font, size) = (style.font_in(n), style.size_in(n));
            let width = text_width(&sign, font, n.bold, size);
            Some((sign, font, size, width))
        })
        .collect();
    let widest = signs.iter().flatten().map(|s| s.3).fold(0.0, f32::max);
    let gap = n.font_size * LIST_GAP;
    for (line, sign) in lines.iter_mut().zip(signs) {
        let Some((sign, font, size, width)) = sign else {
            continue;
        };
        for run in &mut line.runs {
            run.shift(widest + gap, 0.0);
        }
        line.width += widest + gap;
        line.runs.insert(
            0,
            Run::Text {
                x: widest - width,
                y: 0.0,
                text: sign,
                marks: Marks {
                    bold: n.bold,
                    italic: n.italic,
                    ..Marks::default()
                },
                font: font.to_string(),
                size,
            },
        );
    }
    Some(Block {
        width: lines.iter().map(|l| l.width).fold(n.font_size, f32::max),
        height: lines.iter().map(|l| l.ascent + l.descent).sum(),
        lines,
    })
}

impl Block {
    /// Places the runs from `top` down, each line aligned in a space of the
    /// given width centred on `cx`. Items that follow each other, aligned the
    /// same way, share their left edge and move together.
    pub fn place(self, cx: f32, top: f32, space: f32) -> Vec<Run> {
        let mut out = vec![];
        let mut y0 = top;
        for group in self
            .lines
            .chunk_by(|a, b| a.item && b.item && a.align == b.align)
        {
            let width = group.iter().map(|l| l.width).fold(0.0, f32::max);
            let left = match group[0].align {
                Align::Left => cx - space / 2.0,
                Align::Center => cx - width / 2.0,
                Align::Right => cx + space / 2.0 - width,
            };
            for line in group {
                for run in &line.runs {
                    let mut run = run.clone();
                    run.shift(left, y0 + line.ascent);
                    out.push(run);
                }
                y0 += line.ascent + line.descent;
            }
        }
        out
    }
}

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

/// The largest width of the text of a node, if it has one that applies: a
/// caption follows its picture instead.
pub fn wrap_limit(map: &MindMap, n: &Node) -> Option<f32> {
    let wrap = n.wrap?;
    if map.node_image_size(n.id).is_some() {
        return None;
    }
    Some(wrap * n.font_size)
}

/// Measures the label of a node, or returns None if it is plain text in one
/// style that fits its width. A formula not rendered yet counts, and shows, as
/// its source.
pub fn block(map: &MindMap, n: &Node) -> Option<Block> {
    let limit = wrap_limit(map, n);
    let breaks = limit.is_some_and(|l| {
        n.text
            .lines()
            .any(|line| text_width(line, &n.font, n.bold, n.font_size) > l)
    });
    if !breaks && !rich::is_mixed(n) && formulas(&n.text).is_empty() {
        return None;
    }
    Some(measure(map, n, limit).0)
}

/// How narrow the text of a node can be made, and how wide it is when its
/// lines never break. At the least width every line holds one character, or
/// the widest formula.
pub fn text_widths(map: &MindMap, n: &Node) -> (f32, f32) {
    let (block, indent) = measure(map, n, None);
    let mut narrowest = f32::MAX;
    let mut widest_whole = 0.0_f32;
    let mut breaks = false;
    for l in pieces(n) {
        let shift = if l.list == ListKind::None { 0.0 } else { indent };
        let parts: Vec<Atom> = atoms(map, n, &l)
            .into_iter()
            .filter(|a| !a.blank)
            .flat_map(Atom::characters)
            .collect();
        breaks |= parts.len() > 1;
        for a in &parts {
            if a.whole {
                widest_whole = widest_whole.max(a.width + shift);
            } else {
                narrowest = narrowest.min(a.width + shift);
            }
        }
    }
    let least = if !breaks {
        block.width // nothing to break
    } else if widest_whole > 0.0 {
        widest_whole
    } else {
        narrowest
    };
    (least.min(block.width), block.width)
}

/// A word, a formula or blanks, measured but not yet placed.
struct Atom {
    /// What draws it, with x from its own start. Blanks have one too, so a
    /// stroke can run along them.
    run: Run,
    width: f32,
    ascent: f32,
    descent: f32,
    blank: bool,
    /// True for what is never broken: a formula, also when its source shows.
    whole: bool,
    /// Which piece of the line it comes from.
    piece: usize,
}

/// The pieces of a line, cut into words and blanks.
fn atoms(map: &MindMap, n: &Node, l: &PieceLine) -> Vec<Atom> {
    let mut out = vec![];
    for (piece, p) in l.pieces.iter().enumerate() {
        let marks = p.style.marks;
        let (font, size) = (p.style.font_in(n), p.style.size_in(n));
        let (ascent, descent) = (size * TEXT_ASCENT, size * TEXT_DESCENT);
        let text_atom = |text: &str, blank: bool| Atom {
            run: Run::Text {
                x: 0.0,
                y: 0.0,
                text: text.to_string(),
                marks,
                font: font.to_string(),
                size,
            },
            width: text_width(text, font, marks.bold, size),
            ascent,
            descent,
            blank,
            whole: false,
            piece,
        };
        let text = match &p.segment {
            Segment::Text(t) => t,
            Segment::Formula(f) => {
                let key = f.key();
                match map.formulas.get(&key) {
                    Some(r) => {
                        let scale = size * FORMULA_SCALE / 1000.0;
                        let air = size * FORMULA_AIR;
                        out.push(Atom {
                            width: r.width * scale,
                            ascent: ascent.max(r.ascent * scale + air),
                            descent: descent.max(r.depth * scale + air),
                            run: Run::Formula {
                                x: 0.0,
                                y: 0.0,
                                scale,
                                key,
                            },
                            blank: false,
                            whole: true,
                            piece,
                        });
                    }
                    // Its source is one word, whatever it holds.
                    None => out.push(Atom {
                        whole: true,
                        ..text_atom(&format!("\\({}\\)", f.tex), false)
                    }),
                }
                continue;
            }
        };
        let mut rest = text.as_str();
        while let Some(c) = rest.chars().next() {
            let blank = c.is_whitespace();
            let end = rest
                .find(|c: char| c.is_whitespace() != blank)
                .unwrap_or(rest.len());
            out.push(text_atom(&rest[..end], blank));
            rest = &rest[end..];
        }
    }
    out
}

/// The lines of a label while they are being filled.
struct Filling {
    lines: Vec<Vec<Atom>>,
    /// Width of the last line.
    width: f32,
}

impl Filling {
    fn push(&mut self, a: Atom) {
        self.width += a.width;
        self.lines.last_mut().expect("there is always a line").push(a);
    }

    fn next_line(&mut self) {
        self.lines.push(vec![]);
        self.width = 0.0;
    }

    /// Adds a word wider than a line, broken wherever a line is full. Each
    /// line takes one character at least; a formula stays whole.
    fn push_broken(&mut self, word: Vec<Atom>, room: f32) {
        // Blanks alone do not fill a line: the word can start after them.
        let mut started = false;
        for a in word {
            for part in a.characters() {
                if started && self.width + part.width > room {
                    self.next_line();
                }
                self.push(part);
                started = true;
            }
        }
    }
}

/// True for a character drawn together with the one before it.
fn joins_previous(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{200d}' | '\u{20d0}'..='\u{20ff}'
        | '\u{fe00}'..='\u{fe0f}' | '\u{1f3fb}'..='\u{1f3ff}')
}

impl Atom {
    /// A word cut in characters; anything else as it is.
    fn characters(self) -> Vec<Atom> {
        let Run::Text {
            text,
            marks,
            font,
            size,
            ..
        } = &self.run
        else {
            return vec![self];
        };
        if self.whole {
            return vec![self];
        }
        let mut parts: Vec<String> = vec![];
        for c in text.chars() {
            match parts.last_mut() {
                Some(p) if joins_previous(c) || p.ends_with('\u{200d}') => p.push(c),
                _ => parts.push(c.to_string()),
            }
        }
        parts
            .into_iter()
            .map(|text| Atom {
                width: text_width(&text, font, marks.bold, *size),
                run: Run::Text {
                    x: 0.0,
                    y: 0.0,
                    text,
                    marks: *marks,
                    font: font.clone(),
                    size: *size,
                },
                ..self
            })
            .collect()
    }
}

/// Splits atoms in lines no wider than `room`, between words where it can:
/// blanks where a line breaks are dropped. Only a word wider than a line is
/// broken inside.
fn break_lines(atoms: Vec<Atom>, room: Option<f32>) -> Vec<Vec<Atom>> {
    let mut out = Filling {
        lines: vec![vec![]],
        width: 0.0,
    };
    let mut has_word = false;
    let mut atoms = atoms.into_iter().peekable();
    while atoms.peek().is_some() {
        let mut blanks = vec![];
        while let Some(a) = atoms.next_if(|a| a.blank) {
            blanks.push(a);
        }
        let mut word = vec![];
        while let Some(a) = atoms.next_if(|a| !a.blank) {
            word.push(a);
        }
        let blanks_width: f32 = blanks.iter().map(|a| a.width).sum();
        let word_width: f32 = word.iter().map(|a| a.width).sum();
        let full = room.is_some_and(|r| out.width + blanks_width + word_width > r);
        if has_word && !word.is_empty() && full {
            out.next_line();
        } else {
            blanks.into_iter().for_each(|a| out.push(a));
        }
        has_word |= !word.is_empty();
        match room {
            Some(r) if word_width > r => out.push_broken(word, r),
            _ => word.into_iter().for_each(|a| out.push(a)),
        }
    }
    out.lines
}

/// Joins the text runs that follow each other in the same piece, and turns
/// the blanks they start with into distance, unless a stroke runs along them.
fn join_runs(runs: Vec<(Run, usize)>) -> Vec<Run> {
    let mut out: Vec<(Run, usize)> = vec![];
    for (run, piece) in runs {
        if let (Some((Run::Text { text, .. }, last)), Run::Text { text: more, .. }) =
            (out.last_mut(), &run)
        {
            if *last == piece {
                text.push_str(more);
                continue;
            }
        }
        out.push((run, piece));
    }
    out.into_iter()
        .map(|(run, _)| run)
        .filter_map(|run| match run {
            Run::Text {
                x,
                y,
                text,
                marks,
                font,
                size,
            } if !(marks.underline || marks.strike) => {
                let shown = text.trim_start();
                if shown.is_empty() {
                    return None;
                }
                let blank = &text[..text.len() - shown.len()];
                Some(Run::Text {
                    x: x + text_width(blank, &font, marks.bold, size),
                    y,
                    text: shown.to_string(),
                    marks,
                    font,
                    size,
                })
            }
            other => Some(other),
        })
        .collect()
}

/// Measures a label, breaking its lines past `limit`; also gives the width of
/// the room the list signs take.
fn measure(map: &MindMap, n: &Node, limit: Option<f32>) -> (Block, f32) {
    let content = pieces(n);
    // Items make room for the widest sign of the label, and the signs end
    // where the text is about to start. A sign looks like the text after it.
    let signs: Vec<_> = content
        .iter()
        .zip(rich::list_signs(content.iter().map(|l| l.list)))
        .map(|(l, sign)| {
            let sign = sign?;
            let style = l.pieces.first().map(|p| p.style.clone());
            let style = style.unwrap_or_default();
            let (font, size) = (style.font_in(n), style.size_in(n));
            let width = text_width(&sign, font, n.bold, size);
            Some((sign, font.to_string(), size, width))
        })
        .collect();
    let widest_sign = signs.iter().flatten().map(|s| s.3).fold(0.0, f32::max);
    let indent = widest_sign + n.font_size * LIST_GAP;
    let mut lines: Vec<Line> = vec![];
    for (l, sign) in content.iter().zip(signs) {
        let item = l.list != ListKind::None;
        let shift = if item { indent } else { 0.0 };
        let parts = break_lines(atoms(map, n, l), limit.map(|w| w - shift));
        // A line that stays whole is as tall as its tallest piece, an empty
        // one as the text of the node.
        let whole = parts.len() == 1;
        let tallest = l.pieces.iter().map(|p| p.style.size_in(n));
        let tallest = tallest.reduce(f32::max).unwrap_or(n.font_size);
        for (i, part) in parts.into_iter().enumerate() {
            let (mut ascent, mut descent) = if whole {
                (tallest * TEXT_ASCENT, tallest * TEXT_DESCENT)
            } else {
                (0.0, 0.0)
            };
            let mut runs = vec![];
            let mut width = 0.0;
            for mut a in part {
                ascent = ascent.max(a.ascent);
                descent = descent.max(a.descent);
                a.run.shift(width, 0.0);
                width += a.width;
                runs.push((a.run, a.piece));
            }
            let mut runs = join_runs(runs);
            if item {
                for run in &mut runs {
                    run.shift(shift, 0.0);
                }
                width += shift;
            }
            if let Some((text, font, size, w)) = sign.as_ref().filter(|_| i == 0) {
                runs.insert(
                    0,
                    Run::Text {
                        x: widest_sign - w,
                        y: 0.0,
                        text: text.clone(),
                        marks: Marks {
                            bold: n.bold,
                            italic: n.italic,
                            ..Marks::default()
                        },
                        font: font.clone(),
                        size: *size,
                    },
                );
            }
            lines.push(Line {
                runs,
                width,
                ascent,
                descent,
                item,
                align: l.align,
            });
        }
    }
    let block = Block {
        width: lines.iter().map(|l| l.width).fold(n.font_size, f32::max),
        height: lines.iter().map(|l| l.ascent + l.descent).sum(),
        lines,
    };
    (block, indent)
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

//! Formatting of the text of a node: marks, font and size on stretches of it,
//! lists and the alignment of each line.
//! The text itself stays plain; the formatting sits next to it, so everything
//! that only needs the words can ignore it.
use crate::fonts;
use crate::model::Node;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}

impl Marks {
    pub fn any(self) -> bool {
        self != Marks::default()
    }

    /// What either of the two has.
    pub fn or(self, o: Marks) -> Marks {
        Marks {
            bold: self.bold || o.bold,
            italic: self.italic || o.italic,
            underline: self.underline || o.underline,
            strike: self.strike || o.strike,
        }
    }

    /// What both have.
    pub fn and(self, o: Marks) -> Marks {
        Marks {
            bold: self.bold && o.bold,
            italic: self.italic && o.italic,
            underline: self.underline && o.underline,
            strike: self.strike && o.strike,
        }
    }

    /// What this has and the other lacks.
    pub fn without(self, o: Marks) -> Marks {
        Marks {
            bold: self.bold && !o.bold,
            italic: self.italic && !o.italic,
            underline: self.underline && !o.underline,
            strike: self.strike && !o.strike,
        }
    }
}

/// Smallest and largest size of a text.
pub const MIN_SIZE: f32 = 8.0;
pub const MAX_SIZE: f32 = 80.0;

/// The look of a stretch of text. Without a font or a size of its own, it has
/// those of the node.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    #[serde(flatten)]
    pub marks: Marks,
    /// Font name from the catalogue in `fonts`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
}

impl Style {
    pub fn any(&self) -> bool {
        *self != Style::default()
    }

    /// Without a font that is not in the catalogue, and with a sane size:
    /// files and commands can hold anything.
    fn checked(&self) -> Style {
        Style {
            marks: self.marks,
            font: self.font.clone().filter(|f| fonts::find(f).is_some()),
            size: self.size.map(|s| s.clamp(MIN_SIZE, MAX_SIZE)),
        }
    }

    /// Name of the font the text is drawn with, in a given node.
    pub fn font_in(&self, n: &Node) -> &'static str {
        fonts::resolve(self.font.as_deref().unwrap_or(&n.font)).name
    }

    /// Size the text is drawn at, in a given node.
    pub fn size_in(&self, n: &Node) -> f32 {
        self.size.unwrap_or(n.font_size)
    }
}

impl From<Marks> for Style {
    fn from(marks: Marks) -> Self {
        Style {
            marks,
            ..Style::default()
        }
    }
}

/// A style on part of a text. Positions count characters, not bytes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    #[serde(flatten)]
    pub style: Style,
}

/// How a line of text starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListKind {
    #[default]
    None,
    Bullet,
    Number,
}

/// Where a line of text sits in the width of its label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
}

/// A stretch of text in one style.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub text: String,
    #[serde(flatten)]
    pub style: Style,
}

/// A line as the editor reads and writes it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Line {
    #[serde(default)]
    pub list: ListKind,
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub parts: Vec<Part>,
}

/// A line with the style of each of its characters.
pub struct StyledLine<'a> {
    pub list: ListKind,
    pub align: Align,
    pub text: &'a str,
    pub styles: Vec<Style>,
}

/// Marks that hold for the whole text of a node.
pub fn node_marks(n: &Node) -> Marks {
    Marks {
        bold: n.bold,
        italic: n.italic,
        underline: n.underline,
        strike: n.strike,
    }
}

/// True if the text needs more than one style, has a list or an aligned line.
pub fn is_mixed(n: &Node) -> bool {
    !n.spans.is_empty() || n.lists.iter().any(|l| *l != ListKind::None) || is_aligned(n)
}

/// True if some line is not simply centred.
pub fn is_aligned(n: &Node) -> bool {
    n.aligns.iter().any(|a| *a != Align::Center)
}

/// The lines of a node, split like `str::lines`. Spans are read leniently,
/// since a file can hold any numbers: what falls outside the text is ignored.
pub fn styled_lines(n: &Node) -> Vec<StyledLine<'_>> {
    let mut styles = vec![Style::from(node_marks(n)); n.text.chars().count()];
    for s in &n.spans {
        let end = s.end.min(styles.len());
        let own = s.style.checked();
        for c in styles.get_mut(s.start..end).unwrap_or_default() {
            c.marks = c.marks.or(own.marks);
            c.font = own.font.clone().or(c.font.take());
            c.size = own.size.or(c.size);
        }
    }
    let mut at = 0;
    n.text
        .split_inclusive('\n')
        .enumerate()
        .map(|(i, raw)| {
            let text = raw.strip_suffix('\n').unwrap_or(raw);
            let text = text.strip_suffix('\r').unwrap_or(text);
            let line = StyledLine {
                list: n.lists.get(i).copied().unwrap_or_default(),
                align: n.aligns.get(i).copied().unwrap_or_default(),
                text,
                styles: styles[at..at + text.chars().count()].to_vec(),
            };
            at += raw.chars().count();
            line
        })
        .collect()
}

/// Splits a text where its style changes. `styles` has one entry per character.
pub fn parts(text: &str, styles: &[Style]) -> Vec<Part> {
    let mut out: Vec<Part> = vec![];
    for (c, s) in text.chars().zip(styles) {
        match out.last_mut() {
            Some(p) if p.style == *s => p.text.push(c),
            _ => out.push(Part {
                text: c.to_string(),
                style: s.clone(),
            }),
        }
    }
    out
}

/// The formatted text of a node, for the editor.
pub fn lines(n: &Node) -> Vec<Line> {
    styled_lines(n)
        .iter()
        .map(|l| Line {
            list: l.list,
            align: l.align,
            parts: parts(l.text, &l.styles),
        })
        .collect()
}

/// The sign in front of each line: a dot, a number, or nothing. Numbers start
/// again after a line that is not numbered.
pub fn list_signs(kinds: impl IntoIterator<Item = ListKind>) -> Vec<Option<String>> {
    let mut count = 0;
    kinds
        .into_iter()
        .map(|k| {
            count = if k == ListKind::Number { count + 1 } else { 0 };
            match k {
                ListKind::None => None,
                ListKind::Bullet => Some("\u{2022}".to_string()),
                ListKind::Number => Some(format!("{count}.")),
            }
        })
        .collect()
}

/// The value all the items have, if they do.
fn common<T: PartialEq>(mut items: impl Iterator<Item = T>) -> Option<T> {
    let first = items.next()?;
    items.all(|i| i == first).then_some(first)
}

/// Gives a node a formatted text. A mark, font or size on every visible
/// character becomes a property of the node, so the format bar and the spans
/// always agree.
pub fn set_lines(n: &mut Node, lines: &[Line]) {
    let blank = |l: &Line| l.parts.iter().all(|p| p.text.is_empty());
    let used = lines.iter().rposition(|l| !blank(l)).map_or(0, |i| i + 1);
    let lines = &lines[..used];

    let mut text = String::new();
    // None for line breaks, which have no look.
    let mut styles: Vec<Option<Style>> = vec![];
    for (i, l) in lines.iter().enumerate() {
        if i > 0 {
            text.push('\n');
            styles.push(None);
        }
        for p in &l.parts {
            // Font and size are written out, since those of the node can change.
            let checked = p.style.checked();
            let style = Style {
                font: Some(checked.font.unwrap_or_else(|| n.font.clone())),
                size: Some(checked.size.unwrap_or(n.font_size)),
                ..checked
            };
            // A line is a line: breaks inside a part would shift the lists.
            for c in p.text.chars().filter(|c| *c != '\r') {
                text.push(if c == '\n' { ' ' } else { c });
                styles.push(Some(style.clone()));
            }
        }
    }
    // What is shared by everything one can see, if there is anything to see.
    let seen: Vec<&Style> = text
        .chars()
        .zip(&styles)
        .filter(|(c, _)| !c.is_whitespace())
        .filter_map(|(_, s)| s.as_ref())
        .collect();
    if let Some(m) = seen.iter().map(|s| s.marks).reduce(Marks::and) {
        n.bold = m.bold;
        n.italic = m.italic;
        n.underline = m.underline;
        n.strike = m.strike;
    }
    if let Some(Some(f)) = common(seen.iter().map(|s| s.font.as_ref())) {
        n.font = f.clone();
    }
    if let Some(Some(s)) = common(seen.iter().map(|s| s.size)) {
        n.font_size = s;
    }
    let base = node_marks(n);
    n.spans.clear();
    for (i, s) in styles.into_iter().enumerate() {
        let Some(s) = s else { continue };
        let own = Style {
            marks: s.marks.without(base),
            font: s.font.filter(|f| *f != n.font),
            size: s.size.filter(|s| *s != n.font_size),
        };
        if !own.any() {
            continue;
        }
        match n.spans.last_mut() {
            Some(s) if s.end == i && s.style == own => s.end = i + 1,
            _ => n.spans.push(Span {
                start: i,
                end: i + 1,
                style: own,
            }),
        }
    }
    n.text = text;
    n.lists = lines.iter().map(|l| l.list).collect();
    n.aligns = lines.iter().map(|l| l.align).collect();
    trim(&mut n.lists);
    trim(&mut n.aligns);
}

/// Sets or clears marks on the whole text. None leaves a mark as it is.
pub fn set_marks(
    n: &mut Node,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    strike: Option<bool>,
) {
    // What is decided for the whole text no longer depends on single words.
    let decided = Marks {
        bold: bold.is_some(),
        italic: italic.is_some(),
        underline: underline.is_some(),
        strike: strike.is_some(),
    };
    for s in &mut n.spans {
        s.style.marks = s.style.marks.without(decided);
    }
    n.spans.retain(|s| s.style.any());
    n.bold = bold.unwrap_or(n.bold);
    n.italic = italic.unwrap_or(n.italic);
    n.underline = underline.unwrap_or(n.underline);
    n.strike = strike.unwrap_or(n.strike);
}

/// Gives the whole text one font.
pub fn set_font(n: &mut Node, font: &str) {
    n.font = font.to_string();
    for s in &mut n.spans {
        s.style.font = None;
    }
    n.spans.retain(|s| s.style.any());
}

/// Changes the size of the text. Words with a size of their own grow or shrink
/// by as much, so a larger word stays larger.
pub fn set_size(n: &mut Node, size: f32) {
    let size = size.clamp(MIN_SIZE, MAX_SIZE);
    let change = size - n.font_size;
    n.font_size = size;
    for s in &mut n.spans {
        s.style.size = s
            .style
            .size
            .map(|s| (s + change).clamp(MIN_SIZE, MAX_SIZE))
            .filter(|s| *s != size);
    }
    n.spans.retain(|s| s.style.any());
}

/// Aligns every line.
pub fn set_align(n: &mut Node, align: Align) {
    n.aligns = vec![align; n.text.lines().count()];
    trim(&mut n.aligns);
}

/// Turns every line that is not blank into an item, or back into plain text.
pub fn set_list(n: &mut Node, kind: ListKind) {
    n.lists = n
        .text
        .lines()
        .map(|l| {
            if l.trim().is_empty() {
                ListKind::None
            } else {
                kind
            }
        })
        .collect();
    trim(&mut n.lists);
}

/// Drops the defaults at the end: they go without saying.
fn trim<T: Default + PartialEq>(per_line: &mut Vec<T>) {
    while per_line.last() == Some(&T::default()) {
        per_line.pop();
    }
}

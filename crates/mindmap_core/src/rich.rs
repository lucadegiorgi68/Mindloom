//! Formatting of the text of a node: marks on stretches of it, and lists.
//! The text itself stays plain; the formatting sits next to it, so everything
//! that only needs the words can ignore it.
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

/// Marks on part of a text. Positions count characters, not bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    #[serde(flatten)]
    pub marks: Marks,
}

/// How a line of text starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListKind {
    #[default]
    None,
    Bullet,
    Number,
}

/// A stretch of text with the same marks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub text: String,
    #[serde(flatten)]
    pub marks: Marks,
}

/// A line as the editor reads and writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    #[serde(default)]
    pub list: ListKind,
    #[serde(default)]
    pub parts: Vec<Part>,
}

/// A line with the marks of each of its characters.
pub struct StyledLine<'a> {
    pub list: ListKind,
    pub text: &'a str,
    pub marks: Vec<Marks>,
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

/// True if the text needs more than one style, or has a list.
pub fn is_mixed(n: &Node) -> bool {
    !n.spans.is_empty() || n.lists.iter().any(|l| *l != ListKind::None)
}

/// The lines of a node, split like `str::lines`. Spans are read leniently,
/// since a file can hold any numbers: what falls outside the text is ignored.
pub fn styled_lines(n: &Node) -> Vec<StyledLine<'_>> {
    let base = node_marks(n);
    let mut marks = vec![base; n.text.chars().count()];
    for s in &n.spans {
        let end = s.end.min(marks.len());
        for m in marks.get_mut(s.start..end).unwrap_or_default() {
            *m = m.or(s.marks);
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
                text,
                marks: marks[at..at + text.chars().count()].to_vec(),
            };
            at += raw.chars().count();
            line
        })
        .collect()
}

/// Splits a text where its marks change. `marks` has one entry per character.
pub fn parts(text: &str, marks: &[Marks]) -> Vec<Part> {
    let mut out: Vec<Part> = vec![];
    for (c, m) in text.chars().zip(marks) {
        match out.last_mut() {
            Some(p) if p.marks == *m => p.text.push(c),
            _ => out.push(Part {
                text: c.to_string(),
                marks: *m,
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
            parts: parts(l.text, &l.marks),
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

/// Gives a node a formatted text. A mark on every visible character becomes a
/// property of the node, so the format bar and the spans always agree.
pub fn set_lines(n: &mut Node, lines: &[Line]) {
    let blank = |l: &Line| l.parts.iter().all(|p| p.text.is_empty());
    let used = lines.iter().rposition(|l| !blank(l)).map_or(0, |i| i + 1);
    let lines = &lines[..used];

    let mut text = String::new();
    let mut marks: Vec<Marks> = vec![];
    for (i, l) in lines.iter().enumerate() {
        if i > 0 {
            text.push('\n');
            marks.push(Marks::default());
        }
        for p in &l.parts {
            // A line is a line: breaks inside a part would shift the lists.
            for c in p.text.chars().filter(|c| *c != '\r') {
                text.push(if c == '\n' { ' ' } else { c });
                marks.push(p.marks);
            }
        }
    }
    // Marks shared by everything one can see. None if there is nothing to see.
    let shared = text
        .chars()
        .zip(&marks)
        .filter(|(c, _)| !c.is_whitespace())
        .map(|(_, m)| *m)
        .reduce(Marks::and);
    if let Some(m) = shared {
        n.bold = m.bold;
        n.italic = m.italic;
        n.underline = m.underline;
        n.strike = m.strike;
    }
    let base = node_marks(n);
    n.spans.clear();
    for (i, m) in marks.iter().enumerate() {
        let m = m.without(base);
        if !m.any() {
            continue;
        }
        match n.spans.last_mut() {
            Some(s) if s.end == i && s.marks == m => s.end = i + 1,
            _ => n.spans.push(Span {
                start: i,
                end: i + 1,
                marks: m,
            }),
        }
    }
    n.text = text;
    n.lists = lines.iter().map(|l| l.list).collect();
    trim_lists(n);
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
        s.marks = s.marks.without(decided);
    }
    n.spans.retain(|s| s.marks.any());
    n.bold = bold.unwrap_or(n.bold);
    n.italic = italic.unwrap_or(n.italic);
    n.underline = underline.unwrap_or(n.underline);
    n.strike = strike.unwrap_or(n.strike);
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
    trim_lists(n);
}

fn trim_lists(n: &mut Node) {
    while n.lists.last() == Some(&ListKind::None) {
        n.lists.pop();
    }
}

//! Renderings of formulas. The frontend produces them as SVG; here they are
//! checked and measured before they enter a map.
//!
//! Maps travel between people, and a rendering ends up inside the page and
//! inside exported files, so nothing is trusted: the markup is read piece by
//! piece and rebuilt from a short list of drawing elements and attributes.
//! Scripts, styles, links and event handlers have no way through.
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Longest markup accepted for one formula.
const MAX_LEN: usize = 400_000;
/// Deepest nesting accepted.
const MAX_DEPTH: usize = 200;
/// Largest size accepted, in thousandths of an em.
const MAX_UNITS: f32 = 1_000_000.0;

const ELEMENTS: [&str; 6] = ["svg", "g", "path", "rect", "line", "text"];
const ATTRIBUTES: [&str; 19] = [
    "d",
    "transform",
    "x",
    "y",
    "width",
    "height",
    "viewBox",
    "x1",
    "y1",
    "x2",
    "y2",
    "fill",
    "stroke",
    "stroke-width",
    "stroke-dasharray",
    "stroke-linecap",
    "font-size",
    "font-family",
    "font-style",
];

/// A rendered formula. Lengths are in thousandths of an em.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FormulaRender {
    /// SVG elements, drawn around an origin at the left end of the baseline.
    /// Behind an `Arc` so undo snapshots stay cheap.
    pub body: Arc<str>,
    pub width: f32,
    /// Extent above and below the baseline.
    pub ascent: f32,
    pub depth: f32,
}

impl FormulaRender {
    /// Reads a complete `<svg viewBox="...">` document. None if it is not a
    /// plain drawing.
    pub fn from_svg(svg: &str) -> Option<Self> {
        let (tag, rest) = svg.trim().strip_prefix('<')?.split_once('>')?;
        let (name, attrs, closed) = parse_tag(tag)?;
        if name != "svg" || closed {
            return None;
        }
        let (_, view) = attrs.iter().find(|(n, _)| *n == "viewBox")?;
        let v: Vec<f32> = view
            .split_whitespace()
            .map(|t| t.parse().ok())
            .collect::<Option<_>>()?;
        let [x, y, w, h] = v[..] else {
            return None;
        };
        let inner = rest.strip_suffix("</svg>")?;
        let body = if x == 0.0 {
            inner.to_string()
        } else {
            format!("<g transform=\"translate({} 0)\">{inner}</g>", -x)
        };
        Self {
            body: body.into(),
            width: w,
            ascent: -y,
            depth: h + y,
        }
        .checked()
    }

    /// The same rendering with its markup rebuilt, or None if it holds
    /// anything that is not a plain drawing. Also for what comes from a file.
    pub fn checked(self) -> Option<Self> {
        let ok = |v: f32| v.is_finite() && v.abs() <= MAX_UNITS;
        if !ok(self.width) || !ok(self.ascent) || !ok(self.depth) || self.width <= 0.0 {
            return None;
        }
        Some(Self {
            body: clean(&self.body)?.into(),
            ..self
        })
    }
}

type Attrs<'a> = Vec<(&'a str, &'a str)>;

/// Splits the inside of a start tag: name, attributes, self closing or not.
fn parse_tag(tag: &str) -> Option<(&str, Attrs<'_>, bool)> {
    let (tag, closed) = match tag.strip_suffix('/') {
        Some(t) => (t, true),
        None => (tag, false),
    };
    let end = tag.find(char::is_whitespace).unwrap_or(tag.len());
    let (name, mut rest) = (&tag[..end], tag[end..].trim_start());
    let mut attrs = vec![];
    while !rest.is_empty() {
        let (key, after) = rest.split_once("=\"")?;
        let (value, after) = after.split_once('"')?;
        if key.is_empty() || key.contains(|c: char| c.is_whitespace() || c == '"' || c == '\'') {
            return None;
        }
        attrs.push((key, value));
        rest = after.trim_start();
    }
    Some((name, attrs, closed))
}

/// Numbers, colours, path data and transforms need nothing else. In
/// particular no `:` , `/`, `&` or quotes, so no addresses; `url(#...)` is
/// turned away by name.
fn plain_value(v: &str) -> bool {
    v.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b" .,+-()#%\n".contains(&b))
        && !v.to_ascii_lowercase().contains("url")
}

/// Text between tags: every `&` must start a harmless character reference.
fn plain_text(t: &str) -> bool {
    !t.contains('>')
        && t.split('&').skip(1).all(|part| {
            part.split_once(';').is_some_and(|(name, _)| {
                matches!(name, "amp" | "lt" | "gt" | "quot" | "apos")
            })
        })
}

fn clean(markup: &str) -> Option<String> {
    if markup.len() > MAX_LEN {
        return None;
    }
    let mut out = String::with_capacity(markup.len());
    let mut open: Vec<&str> = vec![];
    let mut rest = markup;
    loop {
        let (text, tail) = match rest.find('<') {
            Some(i) => (&rest[..i], &rest[i + 1..]),
            None => (rest, ""),
        };
        if open.last() == Some(&"text") {
            if !plain_text(text) {
                return None;
            }
            out.push_str(text);
        } else if !text.trim().is_empty() {
            return None;
        }
        if text.len() == rest.len() {
            break; // no more tags
        }
        let end = tail.find('>')?;
        let tag = &tail[..end];
        rest = &tail[end + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            if open.pop() != Some(name) {
                return None;
            }
            out.push_str(&format!("</{name}>"));
            continue;
        }
        let (name, attrs, closed) = parse_tag(tag)?;
        if !ELEMENTS.contains(&name) {
            return None;
        }
        out.push('<');
        out.push_str(name);
        // Attributes that only carry notes are left out, not refused.
        for (key, value) in attrs.iter().filter(|(k, _)| ATTRIBUTES.contains(k)) {
            if !plain_value(value) {
                return None;
            }
            out.push_str(&format!(" {key}=\"{value}\""));
        }
        out.push_str(if closed { "/>" } else { ">" });
        if !closed {
            open.push(name);
            if open.len() > MAX_DEPTH {
                return None;
            }
        }
    }
    open.is_empty().then_some(out)
}

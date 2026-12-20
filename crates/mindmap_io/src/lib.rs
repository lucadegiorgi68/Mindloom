//! Import and export for Mindloom maps.
pub mod files;
mod fontdata;
use mindmap_core::content::{self, Piece, Run, Segment};
use mindmap_core::rich::{self, ListKind, Marks};
use mindmap_core::{
    branch_label, build_scene, icons, notes,
    scene::{Scene, SceneIcon, SceneNode, SceneSign, SignKind},
    BranchStyle, FormulaRender, ImageAsset, LinkStyle, MindMap, Node,
    Shape,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write;

pub const FILE_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct FileEnvelope {
    format: String,
    version: u32,
    map: MindMap,
}

pub fn to_json(map: &MindMap) -> String {
    // Pictures nothing shows any more are left out of the file. Cloning is
    // cheap: the picture bytes are shared, not copied.
    let mut map = map.clone();
    map.prune_assets();
    map.prune_formulas();
    serde_json::to_string_pretty(&FileEnvelope {
        format: "mindloom".into(),
        version: FILE_VERSION,
        map,
    })
    .expect("map serialises")
}

pub fn from_json(s: &str) -> Result<MindMap, String> {
    let env: FileEnvelope = serde_json::from_str(s).map_err(|e| e.to_string())?;
    if env.format != "mindloom" {
        return Err("not a Mindloom file".into());
    }
    if env.version > FILE_VERSION {
        return Err(format!(
            "file version {} is newer than this app",
            env.version
        ));
    }
    let mut map = env.map;
    map.ensure_asset_keys();
    map.check_formulas();
    map.check_text_size();
    map.check_thickness();
    map.check_canvas();
    map.check_labels();
    Ok(map)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn path_d(pts: &[mindmap_core::Pt], ox: f32, oy: f32, close: bool) -> String {
    let mut d = String::new();
    for (i, p) in pts.iter().enumerate() {
        let _ = write!(
            d,
            "{}{:.1} {:.1} ",
            if i == 0 { "M" } else { "L" },
            p.x + ox,
            p.y + oy
        );
    }
    if close {
        d.push('Z');
    }
    d
}

/// Self contained SVG of the whole map.
pub fn to_svg(map: &MindMap) -> String {
    scene_to_svg_with(&build_scene(map), &map.assets, &map.formulas)
}

/// Like `scene_to_svg_with`, for a scene whose pictures and formulas are not at
/// hand: they are left out.
pub fn scene_to_svg(scene: &Scene) -> String {
    scene_to_svg_with(scene, &BTreeMap::new(), &BTreeMap::new())
}

/// The attribute that gives an element its shadow, if it has one.
fn filter_of(shadow: &Option<String>) -> String {
    let name = shadow.as_ref();
    name.map_or(String::new(), |s| format!(" filter=\"url(#{s})\""))
}

/// The frame of a node, as an SVG element without the end of its tag. Empty
/// without a frame.
fn frame_tag(n: &SceneNode) -> String {
    let r = n.rect;
    let path = |d: &str, more: &str| {
        format!(
            "<path transform=\"translate({:.1} {:.1})\" d=\"{d}\"{more}",
            r.cx, r.cy
        )
    };
    match n.shape {
        Shape::Marker => path(
            &n.frame,
            " stroke-linecap=\"round\" stroke-linejoin=\"round\"",
        ),
        Shape::RoundedBox => format!(
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"14\"",
            r.left(),
            r.top(),
            r.w,
            r.h
        ),
        Shape::Cloud | Shape::Bubble => n.shape_path.as_ref().map_or(String::new(), |d| path(d, "")),
        Shape::None => String::new(),
    }
}

/// One embedded picture, as an SVG element. Empty if the asset is unknown.
fn image_tag(assets: &BTreeMap<u64, ImageAsset>, asset: u64, r: &mindmap_core::Rect, shadow: &Option<String>) -> String {
    match assets.get(&asset) {
        Some(a) => format!(
            "<image href=\"data:{};base64,{}\" x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" preserveAspectRatio=\"none\"{}/>",
            a.mime, a.data, r.left(), r.top(), r.w, r.h, filter_of(shadow)
        ),
        None => String::new(),
    }
}

/// One icon, as SVG elements. An unknown one is an empty dashed square.
fn icon_tag(icon: &SceneIcon) -> String {
    drawing_tag(&icon.name, &icon.rect, &icon.color, "")
}

/// The sign of a note shows it when the pointer rests there, and that of an
/// address is a link, if it can be opened.
fn sign_tag(sign: &SceneSign) -> String {
    // The square takes the pointer between the lines of the drawing too.
    let more = format!(
        "<title>{}</title><rect width=\"24\" height=\"24\" stroke=\"none\" pointer-events=\"all\"/>",
        esc(&sign.text)
    );
    let drawing = drawing_tag(&sign.icon, &sign.rect, &sign.color, &more);
    if sign.kind == SignKind::Web && notes::can_open(&sign.text) {
        format!(
            "<a href=\"{}\" target=\"_blank\" rel=\"noopener\">{drawing}</a>",
            esc(&sign.text)
        )
    } else {
        drawing
    }
}

fn drawing_tag(name: &str, r: &mindmap_core::Rect, color: &str, more: &str) -> String {
    let body = match icons::find(name) {
        Some(i) => i.body(),
        None => {
            "<rect x=\"2\" y=\"2\" width=\"20\" height=\"20\" rx=\"3\" stroke-dasharray=\"3 4\"/>".into()
        }
    };
    format!(
        "<g transform=\"translate({:.1} {:.1}) scale({:.4})\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{more}{body}</g>",
        r.left(), r.top(), r.w / icons::ICON_GRID, esc(color)
    )
}

pub fn scene_to_svg_with(
    scene: &Scene,
    assets: &BTreeMap<u64, ImageAsset>,
    formulas: &BTreeMap<String, FormulaRender>,
) -> String {
    let pad = 60.0;
    let b = scene.bounds;
    let canvas = &scene.canvas;
    let (bg, fg) = (esc(&canvas.color), canvas.text_color.as_str());
    let mut s = String::new();
    let _ = write!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{:.0} {:.0} {:.0} {:.0}\" width=\"{:.0}\" height=\"{:.0}\" font-family=\"Open Sans, Segoe UI, sans-serif\">",
        b.left() - pad, b.top() - pad, b.w + pad * 2.0, b.h + pad * 2.0, b.w + pad * 2.0, b.h + pad * 2.0
    );
    s.push_str(&font_faces(scene));
    let _ = write!(
        s,
        "<rect x=\"{:.0}\" y=\"{:.0}\" width=\"100%\" height=\"100%\" fill=\"{}\"/>",
        b.left() - pad,
        b.top() - pad,
        bg
    );
    if !canvas.tile.is_empty() {
        let _ = write!(
            s,
            "<pattern id=\"canvas\" patternUnits=\"userSpaceOnUse\" width=\"{0}\" height=\"{0}\">{1}</pattern><rect x=\"{2:.0}\" y=\"{3:.0}\" width=\"100%\" height=\"100%\" fill=\"url(#canvas)\"/>",
            canvas.tile_size, canvas.tile, b.left() - pad, b.top() - pad
        );
    }
    if !scene.shadows.filters.is_empty() {
        let _ = write!(s, "<defs>{}</defs>", scene.shadows.filters);
    }
    for br in &scene.branches {
        match br.style {
            BranchStyle::Dotted => {
                let _ = write!(
                    s,
                    "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.1}\" stroke-dasharray=\"1 {:.1}\" stroke-linecap=\"round\"/>",
                    path_d(&br.centerline, 0.0, 0.0, false), br.color, br.width * 0.5, br.width * 1.2
                );
            }
            _ => {
                let _ = write!(
                    s,
                    "<path d=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.6\" stroke-linejoin=\"round\"/>",
                    path_d(&br.outline, 0.0, 0.0, true), br.color, br.color
                );
            }
        }
    }
    for br in &scene.branches {
        let Some(l) = &br.label else {
            continue;
        };
        let _ = write!(
            s,
            "<path id=\"label-{0}\" d=\"{1}\" fill=\"none\"/><text text-anchor=\"middle\" font-family=\"{2}\" font-size=\"{3:.1}\" fill=\"{fg}\"><textPath href=\"#label-{0}\" startOffset=\"50%\">{4}</textPath></text>",
            br.to, l.path, esc(&l.font_stack), l.size, esc(&l.text)
        );
    }
    for f in &scene.images {
        s.push_str(&image_tag(assets, f.asset, &f.rect, &f.shadow));
    }
    for l in &scene.links {
        let dash = if l.style == LinkStyle::Dashed {
            format!(
                " stroke-dasharray=\"{:.1} {:.1}\"",
                l.width * 3.0,
                l.width * 2.4
            )
        } else {
            String::new()
        };
        let _ = write!(
            s,
            "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.1}\" stroke-linecap=\"round\"{}/>",
            l.path, l.color, l.width, dash
        );
        for head in [&l.arrow_end, &l.arrow_start] {
            if !head.is_empty() {
                let pts: Vec<String> = head
                    .iter()
                    .map(|p| format!("{:.1},{:.1}", p.x, p.y))
                    .collect();
                let _ = write!(
                    s,
                    "<polygon points=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-linejoin=\"round\"/>",
                    pts.join(" "), l.color, l.color
                );
            }
        }
    }
    for n in &scene.nodes {
        let frame = frame_tag(n);
        if !frame.is_empty() {
            let width = if n.shape == Shape::Marker { 8 } else { 3 };
            // The copy is a little smaller, so no gap shows around the frame.
            if n.shadow.is_some() {
                let _ = write!(
                    s,
                    "{frame} fill=\"#000000\" stroke=\"#000000\" stroke-width=\"{}\"{}/>",
                    width - 2,
                    filter_of(&n.shadow)
                );
            }
            let fill = n.fill.as_ref().map_or("none".to_string(), |f| esc(&f.color));
            let _ = write!(
                s,
                "{frame} fill=\"{fill}\" stroke=\"{}\" stroke-width=\"{width}\"/>",
                n.color
            );
        }
        if let Some(img) = &n.image {
            s.push_str(&image_tag(assets, img.asset, &img.rect, &img.shadow));
        }
        if let Some(icon) = &n.icon {
            s.push_str(&icon_tag(icon));
        }
        for sign in &n.signs {
            s.push_str(&sign_tag(sign));
        }
        let mut fg = n.fill.as_ref().map_or(fg, |f| f.text_color.as_str());
        if let Some(b) = &n.background {
            fg = &b.text_color;
            let _ = write!(
                s,
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"6\" fill=\"{}\"{}/>",
                b.rect.left(), b.rect.top(), b.rect.w, b.rect.h, esc(&b.color), filter_of(&b.shadow)
            );
        }
        let mut label = |x: f32,
                         y: f32,
                         anchor: &str,
                         line: &str,
                         m: Marks,
                         font: &str,
                         size: f32| {
            let strokes = match (m.underline, m.strike) {
                (false, false) => "",
                // Blanks at the ends are drawn too, so the stroke has no gaps.
                (true, false) => " text-decoration=\"underline\" xml:space=\"preserve\"",
                (false, true) => " text-decoration=\"line-through\" xml:space=\"preserve\"",
                (true, true) => {
                    " text-decoration=\"underline line-through\" xml:space=\"preserve\""
                }
            };
            let _ = write!(
                s,
                "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"{}\" font-family=\"{}\" font-size=\"{}\" fill=\"{}\" font-weight=\"{}\" font-style=\"{}\"{}>{}</text>",
                x, y, anchor, esc(mindmap_core::fonts::resolve(font).stack), size, fg,
                if m.bold { "700" } else { "400" },
                if m.italic { "italic" } else { "normal" },
                strokes,
                esc(line)
            );
        };
        if n.runs.is_empty() {
            let lines: Vec<&str> = n.text.lines().collect();
            let marks = Marks {
                bold: n.bold,
                italic: n.italic,
                underline: n.underline,
                strike: n.strike,
            };
            for (i, line) in lines.iter().enumerate() {
                let y = n.text_baseline - (lines.len() - 1 - i) as f32 * n.font_size * 1.25;
                label(n.text_x, y, "middle", line, marks, &n.font, n.font_size);
            }
            continue;
        }
        for run in &n.runs {
            if let Run::Text {
                x,
                y,
                text,
                marks,
                font,
                size,
            } = run
            {
                label(*x, *y, "start", text, *marks, font, *size);
            }
        }
        for run in &n.runs {
            let Run::Formula { x, y, scale, key } = run else {
                continue;
            };
            if let Some(f) = formulas.get(key) {
                // The colour is written out: not every viewer follows
                // `currentColor`.
                let _ = write!(
                    s,
                    "<g transform=\"translate({x:.2} {y:.2}) scale({scale:.5})\">{}</g>",
                    f.body.replace("currentColor", fg)
                );
            }
        }
    }
    s.push_str("</svg>");
    s
}

/// `@font-face` rules for exactly the fonts and weights the map uses, with the
/// files embedded as data URIs, so the SVG renders identically anywhere.
fn font_faces(scene: &Scene) -> String {
    let mut used: Vec<(String, u16)> = vec![];
    for l in scene.branches.iter().filter_map(|b| b.label.as_ref()) {
        let key = (l.font.clone(), 400);
        if !used.contains(&key) {
            used.push(key);
        }
    }
    for n in &scene.nodes {
        let mut add = |font: &str, bold: bool| {
            let key = (font.to_string(), if bold { 700 } else { 400 });
            if !used.contains(&key) {
                used.push(key);
            }
        };
        if n.runs.is_empty() {
            add(&n.font, n.bold);
        }
        for run in &n.runs {
            if let Run::Text { marks, font, .. } = run {
                add(font, marks.bold);
            }
        }
    }
    let mut css = String::new();
    for (name, weight) in used {
        let Some(info) = mindmap_core::fonts::find(&name) else {
            continue;
        };
        // Use the exact weight if shipped, otherwise the closest available.
        let Some((w, file)) = info
            .files
            .iter()
            .min_by_key(|(w, _)| (*w as i32 - weight as i32).abs())
        else {
            continue;
        };
        if let Some(bytes) = fontdata::bytes(file) {
            let _ = write!(
                css,
                "@font-face{{font-family:'{name}';font-weight:{w};src:url(data:font/woff2;base64,{}) format('woff2');}}",
                fontdata::base64(bytes)
            );
        }
    }
    if css.is_empty() {
        css
    } else {
        format!("<style>{css}</style>")
    }
}

/// Opens and closes Markdown marks so that they nest, whatever the order in
/// which the styles of a line start and end.
#[derive(Default)]
struct MarkStack {
    out: String,
    open: Vec<usize>,
}

/// Opening and closing signs, in the order of `flags`.
const SIGNS: [(&str, &str); 4] = [("<u>", "</u>"), ("~~", "~~"), ("**", "**"), ("*", "*")];

fn flags(m: Marks) -> [bool; 4] {
    [m.underline, m.strike, m.bold, m.italic]
}

impl MarkStack {
    /// Leaves open exactly the marks of `m`.
    fn switch(&mut self, m: Marks) {
        let want = flags(m);
        while self.open.iter().any(|i| !want[*i]) {
            let i = self.open.pop().expect("a mark to close");
            self.out.push_str(SIGNS[i].1);
        }
        for (i, sign) in SIGNS.iter().enumerate() {
            if want[i] && !self.open.contains(&i) {
                self.out.push_str(sign.0);
                self.open.push(i);
            }
        }
    }
}

/// One line of a label in Markdown. Formulas become `$...$`, the form most
/// Markdown readers typeset, and then a dollar of the text is escaped.
fn markdown_line(pieces: &[Piece], dollars: bool) -> String {
    // Signs only count next to a word, so blanks are kept apart, and carry the
    // marks that both their neighbours have.
    let mut bits: Vec<(String, Marks, bool)> = vec![];
    for p in pieces {
        match &p.segment {
            Segment::Formula(f) => bits.push((format!("${}$", f.tex), p.style.marks, false)),
            Segment::Text(t) => {
                let t = if dollars {
                    t.replace('$', "\\$")
                } else {
                    t.clone()
                };
                let core = t.trim();
                let lead = t.len() - t.trim_start().len();
                let tail = lead + core.len();
                for (bit, blank) in [(&t[..lead], true), (core, false), (&t[tail..], true)] {
                    if !bit.is_empty() {
                        bits.push((bit.to_string(), p.style.marks, blank));
                    }
                }
            }
        }
    }
    let word = |b: &&(String, Marks, bool)| !b.2;
    let mut stack = MarkStack::default();
    for (i, (text, marks, blank)) in bits.iter().enumerate() {
        let marks = if *blank {
            let before = bits[..i].iter().rev().find(word).map(|b| b.1);
            let after = bits[i..].iter().find(word).map(|b| b.1);
            before.unwrap_or_default().and(after.unwrap_or_default())
        } else {
            *marks
        };
        stack.switch(marks);
        stack.out.push_str(text);
    }
    stack.switch(Marks::default());
    stack.out
}

/// A label in Markdown: its plain lines up to the first list joined in one, and
/// the rest, if any, as lines to nest under it.
fn markdown_label(n: &Node) -> (String, Vec<String>) {
    let dollars = !content::formulas(&n.text).is_empty();
    let lines = content::pieces(n);
    let signs = rich::list_signs(lines.iter().map(|l| l.list));
    let mut head: Vec<String> = vec![];
    let mut rest: Vec<String> = vec![];
    let mut before = ListKind::None;
    for (l, sign) in lines.iter().zip(signs) {
        let line = markdown_line(&l.pieces, dollars);
        match l.list {
            ListKind::Bullet => rest.push(format!("* {line}")),
            ListKind::Number => rest.push(format!("{} {line}", sign.unwrap_or_default())),
            ListKind::None if rest.is_empty() => head.push(line),
            ListKind::None => {
                // A blank line keeps it out of the item above.
                if before != ListKind::None {
                    rest.push(String::new());
                }
                rest.push(line);
            }
        }
        before = l.list;
    }
    (head.join(" "), rest)
}

/// What stands, in a text, for a node that is just an icon: its name.
fn only_icon(map: &MindMap, n: &Node) -> Option<String> {
    let icon = map.shown_icon(n.id).filter(|_| n.text.trim().is_empty())?;
    let name: Vec<&str> = icon.name.split_whitespace().collect();
    Some(format!("({})", name.join(" ")))
}

/// A text that leads to an address, or the address alone without a text.
fn markdown_link(text: &str, web: &str) -> String {
    let text = if text.is_empty() { web } else { text };
    let text = if text.matches('[').count() == text.matches(']').count() {
        text.to_string()
    } else {
        text.replace('[', "\\[").replace(']', "\\]")
    };
    // Between angle brackets an address can have round ones.
    if web.contains(['(', ')']) {
        format!("[{text}](<{web}>)")
    } else {
        format!("[{text}]({web})")
    }
}

/// Markdown outline: the root becomes a heading, descendants nested bullets.
/// A list inside a label nests one level deeper.
pub fn to_markdown(map: &MindMap) -> String {
    let mut out = String::new();
    map.visit_depth_first(|n, d| {
        let (mut head, mut rest) = markdown_label(n);
        if n.text.is_empty() && n.image.is_some() {
            head = "(image)".to_string();
        } else if let Some(name) = only_icon(map, n) {
            head = name;
        } else if head.is_empty() && !rest.is_empty() {
            // The outline needs something to hang the rest on.
            let first = rest.remove(0);
            head = match first.split_once(' ') {
                Some((_, item)) => item.to_string(),
                None => first,
            };
        }
        if let Some(web) = n.web.as_deref().filter(|w| notes::can_open(w)) {
            head = markdown_link(&head, web);
        }
        // The label of its branch comes first.
        if let Some(label) = n.label.as_ref().filter(|_| d > 0) {
            head = format!("*({label})* {head}").trim_end().to_string();
        }
        let indent = if d == 0 {
            let _ = writeln!(out, "# {head}\n");
            String::new()
        } else {
            let _ = writeln!(out, "{}* {head}", "  ".repeat(d - 1));
            "  ".repeat(d)
        };
        for line in &rest {
            if line.is_empty() {
                out.push('\n');
            } else {
                let _ = writeln!(out, "{indent}{line}");
            }
        }
        if d == 0 && !rest.is_empty() {
            out.push('\n');
        }
        // The note is a quotation that belongs to the node.
        for line in n.note.iter().flat_map(|t| t.trim_end().lines()) {
            let _ = writeln!(out, "{}", format!("{indent}> {line}").trim_end());
        }
        if d == 0 && n.note.is_some() {
            out.push('\n');
        }
    });
    out
}

/// Plain text, one node per line, indented with tabs by level. This is what a
/// copied branch is for other programs.
pub fn to_outline(map: &MindMap) -> String {
    let mut out = String::new();
    map.visit_depth_first(|n, d| {
        let mut line = n.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() && n.image.is_some() {
            line = "(image)".into();
        } else if let Some(name) = only_icon(map, n) {
            line = name;
        }
        let _ = writeln!(out, "{}{line}", "\t".repeat(d));
    });
    out
}

/// OPML 2.0, readable by most outliners and by FreeMind importers.
pub fn to_opml(map: &MindMap) -> String {
    fn go(map: &MindMap, id: u64, out: &mut String) {
        let n = &map.nodes[&id];
        // Later central ideas carry a marker so import can tell them from
        // plain top level outlines (OPML allows custom attributes).
        let mark = if map.extra_roots.contains(&id) {
            " _mindloom=\"central\""
        } else {
            ""
        };
        let mut mark = mark.to_string();
        // Names other outliners know.
        for (name, value) in [("_note", &n.note), ("url", &n.web)] {
            if let Some(v) = value {
                let v = esc(v).replace('\n', "&#10;").replace('\t', "&#9;");
                let _ = write!(mark, " {name}=\"{v}\"");
            }
        }
        if let Some(l) = n.label.as_ref().filter(|_| n.parent.is_some()) {
            let _ = write!(mark, " _label=\"{}\"", esc(l));
        }
        if n.children.is_empty() {
            let _ = write!(out, "<outline text=\"{}\"{mark}/>", esc(&n.text));
        } else {
            let _ = write!(out, "<outline text=\"{}\"{mark}>", esc(&n.text));
            for c in &n.children {
                go(map, *c, out);
            }
            out.push_str("</outline>");
        }
    }
    let mut body = String::new();
    // Every central idea becomes a top level outline.
    for r in map.roots() {
        go(map, r, &mut body);
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><opml version=\"2.0\"><head><title>{}</title></head><body>{}</body></opml>",
        esc(&map.nodes[&map.root].text),
        body
    )
}

/// Minimal OPML reader: enough for outlines exported by common tools.
pub fn from_opml(xml: &str) -> Result<MindMap, String> {
    fn unesc(s: &str) -> String {
        s.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&#10;", "\n")
            .replace("&#xA;", "\n")
            .replace("&#xa;", "\n")
            .replace("&#13;", "\r")
            .replace("&#xD;", "\r")
            .replace("&#xd;", "\r")
            .replace("&#9;", "\t")
            .replace("&#x9;", "\t")
            .replace("&amp;", "&")
    }
    /// The value of an attribute of a tag.
    fn attribute(tag: &str, name: &str) -> Option<String> {
        let start = format!("{name}=\"");
        let (at, _) = tag
            .match_indices(start.as_str())
            .find(|(at, _)| tag[..*at].ends_with(|c: char| c.is_whitespace()))?;
        tag[at + start.len()..].split('"').next().map(unesc)
    }
    /// Where a tag ends: an outline can have a `>` in its attributes.
    fn tag_end(bytes: &[u8]) -> Option<usize> {
        let quotes = bytes.starts_with(b"<outline");
        let mut inside = None;
        bytes.iter().position(|b| {
            match inside {
                Some(q) if q == *b => inside = None,
                None if quotes && matches!(*b, b'"' | b'\'') => inside = Some(*b),
                None => return *b == b'>',
                _ => {}
            }
            false
        })
    }
    let body_start = xml.find("<body>").ok_or("no <body> in OPML")? + 6;
    let body = &xml[body_start..];
    let mut map: Option<MindMap> = None;
    let mut stack: Vec<u64> = vec![];
    let mut i = 0;
    let bytes = body.as_bytes();
    while let Some(off) = body[i..].find('<') {
        i += off;
        let end = i + tag_end(&bytes[i..]).ok_or("unterminated tag")?;
        let tag = &body[i + 1..end];
        i = end + 1;
        if tag.starts_with("/outline") {
            stack.pop();
        } else if tag.starts_with("outline") {
            let self_close = tag.ends_with('/');
            let text = tag
                .split("text=\"")
                .nth(1)
                .and_then(|r| r.split('"').next())
                .map(unesc)
                .unwrap_or_default();
            let id = match (&mut map, stack.last()) {
                (None, _) => {
                    let m = MindMap::new(&text);
                    let root = m.root;
                    map = Some(m);
                    root
                }
                (Some(m), Some(p)) => m.add_child(*p, &text).ok_or("bad parent")?,
                // A marked top level outline is another central idea; any other
                // one (typical outliner files) becomes a branch of the first.
                (Some(m), None) if tag.contains(" _mindloom=\"central\"") => {
                    m.add_central_idea(&text)
                }
                (Some(m), None) => m.add_child(m.root, &text).ok_or("bad parent")?,
            };
            if let Some(n) = map.as_mut().and_then(|m| m.nodes.get_mut(&id)) {
                n.note = attribute(tag, "_note").and_then(|t| notes::note(&t));
                n.web = attribute(tag, "url").filter(|u| !u.trim().is_empty());
                n.label = attribute(tag, "_label")
                    .filter(|_| n.parent.is_some())
                    .and_then(|l| branch_label::from_file(&l));
            }
            if !self_close {
                stack.push(id);
            }
        }
    }
    map.ok_or_else(|| "no outlines found".to_string())
}

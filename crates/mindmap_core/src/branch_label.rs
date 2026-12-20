//! The label of a branch: a few words that follow its curve.
//!
//! The layout and the drawing use the same measures here, so a branch is made
//! longer exactly when its label needs it.
use crate::curve::{automatic_curve, branch_curve, BranchCurve};
use crate::fonts;
use crate::geom::{Pt, Rect};
use crate::layout::{visible_siblings, Places, TEXT_SLACK};
use crate::model::{BranchStyle, MapLayout, MindMap, Node, NodeId, Shape};
use crate::organic;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// Longest label, in characters.
pub const MAX_LABEL: usize = 60;

/// Size of a label, as a part of that of the text of the node, and the least
/// it can be.
const SCALE: f32 = 0.7;
const LEAST: f32 = 8.0;
/// Parts of a letter below and above the line it is written on, in sizes.
const BELOW: f32 = 0.28;
const ABOVE: f32 = 0.85;
/// Space after a label, before the text of the node, in sizes.
const END_GAP: f32 = 0.8;
/// Space it keeps from the nodes and from the branch above.
const CLEAR: f32 = 4.0;
/// Distance between the points a branch is followed by.
const STEP: f32 = 3.0;
/// How much the letters can crowd at their top, or spread, on a bend.
const CROWD: f32 = 0.35;
const SPREAD: f32 = 0.6;
/// Further length the layout gives, so that rounding never takes it away.
const SPARE: f32 = STEP * 2.0;

/// The label a typed text makes, on one line. None if there is nothing but
/// blanks.
pub fn clean(typed: &str) -> Option<String> {
    let words: Vec<&str> = typed
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// The label of a branch as it is read from a file: one that is too long, which
/// cannot be typed, is cut.
pub fn from_file(text: &str) -> Option<String> {
    clean(text).and_then(|t| clean(&t.chars().take(MAX_LABEL).collect::<String>()))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneLabel {
    /// What is drawn: all of it, or as much as there is room for.
    pub text: String,
    pub font: String,
    /// CSS font-family stack.
    pub font_stack: String,
    pub size: f32,
    /// The line it is written on, as SVG path data, always from left to right.
    /// The text goes in the middle of it.
    pub path: String,
    /// The area of its letters.
    pub area: Vec<Pt>,
}

fn size_of(n: &Node) -> f32 {
    (n.font_size * SCALE).max(LEAST)
}

fn width_of(n: &Node, text: &str) -> f32 {
    fonts::text_width(text, &n.font, false, size_of(n)) * TEXT_SLACK
}

/// Half the thickness of the line of a branch, at a part `t` of its length.
fn half_width(style: BranchStyle, (w0, w1): (f32, f32), t: f32) -> f32 {
    match style {
        BranchStyle::Dotted => w0 * 0.25,
        _ => organic::taper(w0, w1, t) * 0.55,
    }
}

/// Height a node needs in the layout, so that the label of its branch stays in
/// the space of the node. `h` is its own height.
pub(crate) fn band(map: &MindMap, n: &Node, h: f32) -> f32 {
    if n.label.is_none() || n.parent.is_none() {
        return h;
    }
    let reach = half_width(n.branch_style, map.branch_widths(n.id), 0.0)
        + size_of(n) * (BELOW + ABOVE)
        + CLEAR;
    let framed = n.shape != Shape::None || map.node_image_size(n.id).is_some();
    // The branch arrives at the middle of a frame, or under the text.
    h.max(if framed { reach * 2.0 } else { reach * 2.0 - h })
}

/// A branch up to its node, as points at equal distances.
struct Line {
    points: Vec<Pt>,
    /// Half the thickness at each point.
    half: Vec<f32>,
    step: f32,
    /// +1 if it runs from left to right, -1 if it runs the other way.
    reading: f32,
}

fn far(a: Pt, b: Pt) -> f32 {
    (b.x - a.x).hypot(b.y - a.y)
}

impl Line {
    fn new(map: &MindMap, id: NodeId, curve: &BranchCurve) -> Self {
        let fine = curve.trace(96);
        let length: f32 = fine.windows(2).map(|w| far(w[0], w[1])).sum();
        let pieces = (length / STEP).ceil().max(2.0);
        let step = length / pieces;
        let mut points = vec![fine[0]];
        let mut passed = 0.0;
        for w in fine.windows(2) {
            let d = far(w[0], w[1]);
            while points.len() < pieces as usize && step * points.len() as f32 <= passed + d {
                let t = (step * points.len() as f32 - passed) / d.max(1e-6);
                points.push(w[0].lerp(w[1], t));
            }
            passed += d;
        }
        points.push(curve.end());
        let widths = map.branch_widths(id);
        let whole = (length + curve.tail).max(1.0);
        let half = (0..points.len())
            .map(|i| half_width(curve.style, widths, i as f32 * step / whole))
            .collect();
        let reading = if curve.end().x < fine[0].x { -1.0 } else { 1.0 };
        Self {
            points,
            half,
            step,
            reading,
        }
    }

    fn length(&self) -> f32 {
        self.step * (self.points.len() - 1) as f32
    }

    /// The direction at a point, seen over `reach` points on each side.
    fn direction(&self, i: usize, reach: usize) -> Pt {
        let last = self.points.len() - 1;
        direction(self.points[i.saturating_sub(reach)], self.points[(i + reach).min(last)])
    }

    /// Where the letters on a point go: from their foot to their top.
    fn letters(&self, i: usize, size: f32) -> [Pt; 2] {
        let reach = evened(size, self.step);
        let (p, up) = (self.points[i], above(self.direction(i, reach), self.reading));
        [self.half[i], self.half[i] + size * (BELOW + ABOVE)]
            .map(|d| Pt::new(p.x + up.x * d, p.y + up.y * d))
    }

    /// Whether the line bends too much for letters there.
    fn tight(&self, i: usize, size: f32) -> bool {
        let last = self.points.len() - 1;
        let (a, b) = (i.saturating_sub(2), (i + 2).min(last));
        if b - a < 2 {
            return false;
        }
        let middle = (a + b) / 2;
        let before = direction(self.points[a], self.points[middle]);
        let after = direction(self.points[middle], self.points[b]);
        let turn = (before.x * after.y - before.y * after.x)
            .atan2(before.x * after.x + before.y * after.y);
        let per_unit = turn / ((b - a) as f32 / 2.0 * self.step).max(1e-3);
        crowded(-per_unit * self.reading, self.half[i], size)
    }
}

/// Whether letters crowd or spread too much on a bend: `towards` is the angle
/// it turns towards their top, for each unit of length.
fn crowded(towards: f32, half: f32, size: f32) -> bool {
    towards * (half + size * (BELOW + ABOVE)) > CROWD || -towards * size > SPREAD
}

fn direction(a: Pt, b: Pt) -> Pt {
    let d = far(a, b).max(1e-6);
    Pt::new((b.x - a.x) / d, (b.y - a.y) / d)
}

/// The side of a line where its letters stand.
fn above(direction: Pt, reading: f32) -> Pt {
    Pt::new(direction.y * reading, -direction.x * reading)
}

/// What a label must keep away from, besides the two nodes of its branch: the
/// branches next to it, and the middle line of a map that goes all around.
struct Wall {
    points: Vec<Pt>,
    /// How close a label can come to the points.
    least: f32,
}

fn walls(
    map: &MindMap,
    places: &Places,
    id: NodeId,
    curve: impl Fn(NodeId) -> Option<BranchCurve>,
) -> Vec<Wall> {
    let n = &map.nodes[&id];
    let siblings = visible_siblings(map, id);
    let (Some(parent), Some(at)) = (n.parent, siblings.iter().position(|s| *s == id)) else {
        return vec![];
    };
    // The letters stand towards the branch above. The one below only counts
    // where the two are still together.
    let above = at.checked_sub(1).map(|i| (siblings[i], CLEAR));
    let below = siblings.get(at + 1).map(|s| (*s, 0.5));
    let mut out = vec![];
    for (other, clear) in above.into_iter().chain(below) {
        let Some(c) = curve(other) else {
            continue;
        };
        let mut points = c.trace(32);
        let end = c.end();
        points.push(Pt::new(end.x + c.dir * c.tail, end.y));
        let least = half_width(c.style, map.branch_widths(other), 0.0) + clear;
        out.push(Wall { points, least });
    }
    if at == 0 && map.is_central(parent) && map.layout == MapLayout::Radial {
        let r = &places.rects[&parent];
        let points = vec![Pt::new(r.cx, r.cy), Pt::new(r.cx, r.cy - 1e5)];
        out.push(Wall { points, least: CLEAR });
    }
    out
}

impl Wall {
    fn touches(&self, p: Pt) -> bool {
        self.points
            .windows(2)
            // Most are far away, which takes less to tell.
            .filter(|w| {
                let (a, b, d) = (w[0], w[1], self.least);
                p.x > a.x.min(b.x) - d
                    && p.x < a.x.max(b.x) + d
                    && p.y > a.y.min(b.y) - d
                    && p.y < a.y.max(b.y) + d
            })
            .any(|w| from_segment(p, w[0], w[1]) < self.least)
    }
}

fn from_segment(p: Pt, a: Pt, b: Pt) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = ((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy).max(1e-6);
    far(p, a.lerp(b, t.clamp(0.0, 1.0)))
}

/// The part of a line, in lengths along it, where a label can be, up to its
/// end: away from the two nodes and, with `walls`, also from sharp bends and
/// from what is around.
fn room(line: &Line, size: f32, nodes: [&Rect; 2], walls: Option<&[Wall]>) -> (f32, f32) {
    let inside = |p: Pt, r: &Rect| {
        (p.x - r.cx).abs() < r.w / 2.0 + CLEAR && (p.y - r.cy).abs() < r.h / 2.0 + CLEAR
    };
    let free = |i: usize| {
        let [foot, top] = line.letters(i, size);
        let spots = [0.0, 0.25, 0.5, 0.75, 1.0].map(|t| foot.lerp(top, t));
        let near = |w: &Wall| spots.iter().any(|p| w.touches(*p));
        !spots.iter().any(|p| nodes.iter().any(|r| inside(*p, r)))
            && walls.is_none_or(|w| !line.tight(i, size) && !w.iter().any(near))
    };
    let last = line.points.len() - 1;
    let gap = (size * END_GAP / line.step).ceil() as usize;
    let Some(end) = (0..=last.saturating_sub(gap)).rev().find(|i| free(*i)) else {
        return (0.0, 0.0);
    };
    let start = (0..end).rev().find(|i| !free(*i)).map_or(0, |i| i + 1);
    (start as f32 * line.step, end as f32 * line.step)
}

/// How much longer than usual a branch must be for its label. It is asked while
/// the node is in its usual place and the siblings above it in their own.
pub(crate) fn longer_by(map: &MindMap, places: &Places, id: NodeId) -> f32 {
    let n = &map.nodes[&id];
    let (Some(label), Some(parent)) = (&n.label, n.parent) else {
        return 0.0;
    };
    let (size, need) = (size_of(n), width_of(n, label) + SPARE);
    let curve = |i| automatic_curve(map, places, i);
    let walls = walls(map, places, id, curve);
    let dir = if n.side == crate::model::Side::Right { 1.0 } else { -1.0 };
    let mut trial = Places {
        rects: [parent, id].map(|i| (i, places.rects[&i])).into(),
        runs: Default::default(),
    };
    let usual = places.rects[&id];
    let mut run = 0.0;
    // What is added is level and free, so this ends soon. The limit is only for
    // what cannot be foreseen: the label would then be cut.
    for _ in 0..12 {
        trial.rects.insert(id, Rect { cx: usual.cx + dir * run, ..usual });
        trial.runs.insert(id, run);
        let Some(curve) = automatic_curve(map, &trial, id) else {
            return 0.0;
        };
        let nodes = [&trial.rects[&parent], &trial.rects[&id]];
        let (from, to) = room(&Line::new(map, id, &curve), size, nodes, Some(&walls));
        if to - from >= need {
            break;
        }
        run += (need - (to - from)).max(1.0);
    }
    run
}

/// The label of a branch, placed. None without one, or if the branch is not
/// visible.
pub(crate) fn place(map: &MindMap, places: &Places, id: NodeId) -> Option<SceneLabel> {
    let n = map.nodes.get(&id)?;
    let label = n.label.as_ref()?;
    let curve = branch_curve(map, places, id)?;
    let line = Line::new(map, id, &curve);
    let size = size_of(n);
    let nodes = [&places.rects[&n.parent?], &places.rects[&id]];
    let walls = walls(map, places, id, |i| branch_curve(map, places, i));
    let (mut text, mut width) = (label.clone(), width_of(n, label));
    let (mut from, mut to) = room(&line, size, nodes, Some(&walls));
    if to - from < width {
        // Only after moves by hand: anywhere between the two nodes, then.
        (from, to) = room(&line, size, nodes, None);
    }
    let mut centre = (from + to) / 2.0;
    if to - from < width {
        text = shortened(n, label, to - from);
        width = width_of(n, &text);
        if to <= from {
            centre = line.length() / 2.0;
        }
    } else {
        centre = (line.length() / 2.0).clamp(from + width / 2.0, to - width / 2.0);
    }
    let (path, area) = write_on(&line, centre, width, size);
    let font = fonts::resolve(&n.font);
    Some(SceneLabel {
        text,
        font: font.name.to_string(),
        font_stack: font.stack.to_string(),
        size,
        path,
        area,
    })
}

/// As much of a label as fits, with dots at the end.
fn shortened(n: &Node, label: &str, room: f32) -> String {
    // A mark stays with the letter it is on.
    let joins = |c: char| matches!(c as u32, 0x300..=0x36f | 0x200d | 0xfe00..=0xfe0f);
    let chars: Vec<char> = label.chars().collect();
    for end in (1..chars.len()).rev() {
        if joins(chars[end]) || chars[end - 1] == '\u{200d}' {
            continue;
        }
        let kept: String = chars[..end].iter().collect();
        let text = format!("{}\u{2026}", kept.trim_end());
        if width_of(n, &text) <= room {
            return text;
        }
    }
    "\u{2026}".into()
}

/// The line the letters stand on, beside the branch, as a path longer than the
/// label by one size at each end, and the area of the letters.
fn write_on(line: &Line, centre: f32, width: f32, size: f32) -> (String, Vec<Pt>) {
    let beyond = (size / STEP).ceil() as usize;
    let inner = (width / STEP).ceil().max(2.0) as usize;
    let count = inner + beyond * 2;
    let step = width / inner as f32;
    let last = line.points.len() - 1;
    let place = |k: usize| {
        let s = (centre - width / 2.0 + (k as f32 - beyond as f32) * step) / line.step;
        let i = (s.max(0.0) as usize).min(last - 1);
        // Past the ends it goes straight on.
        let p = line.points[i].lerp(line.points[i + 1], s - i as f32);
        (p, line.half[(s.round().max(0.0) as usize).min(last)])
    };
    let mut spots: Vec<(Pt, f32)> = (0..=count).map(place).collect();
    if spots[beyond + inner].0.x < spots[beyond].0.x {
        spots.reverse();
    }
    let raw: Vec<Pt> = spots.iter().map(|s| s.0).collect();
    let even = smooth(&raw, evened(size, step));
    // A bend too sharp for letters is flattened, towards the straight line.
    let (a, b) = (raw[beyond], raw[beyond + inner]);
    let chord = |k: usize| a.lerp(b, (k as f32 - beyond as f32) / inner as f32);
    let forward = direction(a, b);
    let mut base = even.clone();
    for flat in 0..=10 {
        base = (0..=count)
            .map(|k| even[k].lerp(chord(k), flat as f32 / 10.0))
            .collect();
        let ways: Vec<Pt> = (0..=count).map(|k| way(&base, k)).collect();
        let good = (beyond..beyond + inner).all(|k| {
            let (v, w) = (ways[k], ways[k + 1]);
            let turn = (v.x * w.y - v.y * w.x).atan2(v.x * w.x + v.y * w.y);
            let length = far(base[k], base[k + 1]).max(step * 0.3);
            v.x * forward.x + v.y * forward.y > 0.2 && !crowded(-turn / length, spots[k].1, size)
        });
        if good {
            break;
        }
    }
    let ups: Vec<Pt> = (0..=count).map(|k| above(way(&base, k), 1.0)).collect();
    // Where it leaves the branch, it stays above all of it.
    let lift = (beyond..=beyond + inner)
        .map(|k| (raw[k].x - base[k].x) * ups[k].x + (raw[k].y - base[k].y) * ups[k].y)
        .fold(0.0, f32::max);
    let at = |k: usize, more: f32| {
        let d = spots[k].1 + size * BELOW + lift + more;
        Pt::new(base[k].x + ups[k].x * d, base[k].y + ups[k].y * d)
    };
    let mut path = String::new();
    for k in 0..=count {
        let p = at(k, 0.0);
        let _ = write!(path, "{}{:.2} {:.2}", if k == 0 { "M" } else { " L" }, p.x, p.y);
    }
    let around = beyond..=beyond + inner;
    let mut area: Vec<Pt> = around.clone().map(|k| at(k, -size * BELOW)).collect();
    area.extend(around.rev().map(|k| at(k, size * ABOVE)));
    (path, area)
}

fn way(points: &[Pt], k: usize) -> Pt {
    direction(points[k.saturating_sub(1)], points[(k + 1).min(points.len() - 1)])
}

/// Over how many points on each side a line is made even for its letters.
fn evened(size: f32, step: f32) -> usize {
    ((size * 0.5 / step).round() as usize).max(1)
}

/// Each point in the middle of those around it. The ends stay.
fn smooth(points: &[Pt], reach: usize) -> Vec<Pt> {
    (0..points.len())
        .map(|k| {
            let r = reach.min(k).min(points.len() - 1 - k);
            let around = &points[k - r..=k + r];
            let sum = around
                .iter()
                .fold(Pt::default(), |s, p| Pt::new(s.x + p.x, s.y + p.y));
            let n = around.len() as f32;
            Pt::new(sum.x / n, sum.y / n)
        })
        .collect()
}

impl MindMap {
    /// Gives the branch that reaches a node a label, or takes it away. False if
    /// nothing changes, or if no branch reaches it.
    pub fn set_label(&mut self, id: NodeId, label: Option<String>) -> bool {
        match self.nodes.get_mut(&id) {
            Some(n) if n.parent.is_some() && n.label != label => {
                n.label = label;
                true
            }
            _ => false,
        }
    }

    /// Puts right the labels of a file made elsewhere.
    pub fn check_labels(&mut self) {
        for n in self.nodes.values_mut() {
            n.label = n.label.take().and_then(|l| from_file(&l));
        }
    }
}

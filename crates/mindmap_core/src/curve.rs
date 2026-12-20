//! The curve a branch follows from its parent to its label: where it starts
//! and ends, its automatic shape, and the bend given by hand.
use crate::geom::{Pt, Rect};
use crate::layout::Places;
use crate::model::{BranchStyle, MapLayout, MindMap, NodeId, Shape, Side};
use crate::organic;
use serde::{Deserialize, Serialize};

/// Furthest a dot can go from the branch, in lengths of the branch.
const MAX_BEND: f32 = 1.5;
/// How far inside the edge of a frame a branch starts, so they join.
const OVERLAP: f32 = 4.0;

/// The two points a bent branch passes through, one and two thirds along it.
/// They are relative to its ends: `x` runs from the start (0) to the end (1),
/// `y` is the distance to the side, in lengths of the branch.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bend {
    pub first: Pt,
    pub second: Pt,
}

impl Bend {
    pub fn from_dots(a: Pt, b: Pt, dots: [Pt; 2]) -> Self {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let square = (dx * dx + dy * dy).max(1.0);
        let relative = |p: Pt| {
            let (x, y) = (p.x - a.x, p.y - a.y);
            Pt::new((x * dx + y * dy) / square, (y * dx - x * dy) / square)
        };
        Self {
            first: relative(dots[0]),
            second: relative(dots[1]),
        }
        .limited()
    }

    pub fn dots(self, a: Pt, b: Pt) -> [Pt; 2] {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let bend = self.limited();
        [bend.first, bend.second]
            .map(|p| Pt::new(a.x + dx * p.x - dy * p.y, a.y + dy * p.x + dx * p.y))
    }

    /// The same bend seen in a vertical mirror.
    pub fn mirrored(self) -> Self {
        Self {
            first: Pt::new(self.first.x, -self.first.y),
            second: Pt::new(self.second.x, -self.second.y),
        }
    }

    fn limited(self) -> Self {
        let limit = |p: Pt| {
            Pt::new(
                p.x.clamp(-MAX_BEND, 1.0 + MAX_BEND),
                p.y.clamp(-MAX_BEND, MAX_BEND),
            )
        };
        Self {
            first: limit(self.first),
            second: limit(self.second),
        }
    }
}

pub struct BranchCurve {
    /// Control points of the curve. The first and the last are its ends.
    pub points: [Pt; 4],
    /// Length of the level stretch after the curve, up to the node, that makes
    /// room for the label of the branch.
    pub run: f32,
    pub style: BranchStyle,
    pub seed: u64,
    pub wobble: f32,
    /// Length of the underline after that, and where it goes.
    pub tail: f32,
    pub dir: f32,
    pub steps: usize,
}

impl BranchCurve {
    /// Where the dots to bend the branch sit, on the curve.
    pub fn dots(&self) -> [Pt; 2] {
        let [a, p1, p2, b] = self.points;
        if self.run == 0.0 {
            return [1.0, 2.0].map(|i| organic::cubic(a, p1, p2, b, i / 3.0));
        }
        [1.0, 2.0].map(|i| self.along(i / 3.0))
    }

    /// The point in the middle of its length.
    pub fn middle(&self) -> Pt {
        self.along(0.5)
    }

    /// The point at a part, from 0 to 1, of its length.
    fn along(&self, part: f32) -> Pt {
        let line = self.trace(48);
        let whole: f32 = line.windows(2).map(|w| distance(w[0], w[1])).sum();
        let mut left = whole * part;
        for w in line.windows(2) {
            let d = distance(w[0], w[1]);
            if left <= d {
                return w[0].lerp(w[1], left / d.max(1e-6));
            }
            left -= d;
        }
        self.end()
    }

    /// Where it reaches its node.
    pub fn end(&self) -> Pt {
        let b = self.points[3];
        Pt::new(b.x + self.dir * self.run, b.y)
    }

    /// Points along it, up to the node.
    pub(crate) fn trace(&self, pieces: usize) -> Vec<Pt> {
        let [a, p1, p2, b] = self.points;
        let mut line: Vec<Pt> = (0..=pieces)
            .map(|i| organic::cubic(a, p1, p2, b, i as f32 / pieces as f32))
            .collect();
        if self.run > 0.0 {
            line.push(self.end());
        }
        line
    }
}

/// The curve of the branch that reaches a node. None for a central idea, or
/// if the node is not visible.
pub fn branch_curve(map: &MindMap, places: &Places, id: NodeId) -> Option<BranchCurve> {
    let node = map.nodes.get(&id)?;
    // A node drawn closer by hand shortens the level stretch first. A branch
    // bent by hand is one curve.
    let dir = if node.side == Side::Right { 1.0 } else { -1.0 };
    let bent = node.bend.is_some() && node.branch_style != BranchStyle::Straight;
    let run = places.runs.get(&id).copied().unwrap_or(0.0);
    let run = if bent { 0.0 } else { (run + (node.dx * dir).min(0.0)).max(0.0) };
    curve_with(map, places, id, run, node.bend)
}

/// The same without anything done by hand, while the nodes are being placed.
pub(crate) fn automatic_curve(map: &MindMap, places: &Places, id: NodeId) -> Option<BranchCurve> {
    let run = places.runs.get(&id).copied().unwrap_or(0.0);
    curve_with(map, places, id, run, None)
}

fn curve_with(
    map: &MindMap,
    places: &Places,
    id: NodeId,
    run: f32,
    bend: Option<Bend>,
) -> Option<BranchCurve> {
    let rects = &places.rects;
    let node = map.nodes.get(&id)?;
    let parent_id = node.parent?;
    let parent = map.nodes.get(&parent_id)?;
    let (r, cr) = (rects.get(&parent_id)?, rects.get(&id)?);
    let dir = if node.side == Side::Right { 1.0 } else { -1.0 };

    // Unframed labels sit on an underline that continues the branch; framed
    // ones and pictures are joined at the side.
    let framed = node.shape != Shape::None || map.node_image_size(id).is_some();
    let near_x = if dir > 0.0 { cr.left() } else { cr.right() };
    let (end, tail) = if framed {
        (Pt::new(near_x + dir * 2.0, cr.cy), 0.0)
    } else {
        (Pt::new(near_x, cr.bottom() - 2.0), cr.w)
    };
    let b = Pt::new(end.x - dir * run, end.y);

    let style = node.branch_style;
    let wobble = if style == BranchStyle::Straight {
        0.0
    } else {
        0.7
    };
    let seed = id.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA5A5;
    let edge = if dir > 0.0 { r.right() } else { r.left() };
    let parent_framed = parent.shape != Shape::None || map.node_image_size(parent_id).is_some();
    let all_around = parent.parent.is_none() && map.layout == MapLayout::Radial;
    let mut points = if all_around {
        let centre = Pt::new(r.cx, r.cy);
        let (dx, dy) = (b.x - centre.x, b.y - centre.y);
        let far = (dx * dx + dy * dy).sqrt().max(1.0);
        let out = Pt::new(dx / far, dy / far);
        // A label dragged on the frame still gets a short branch.
        let start = (frame_exit(parent.shape, r, out) - OVERLAP).min(far * 0.85);
        let a = Pt::new(centre.x + out.x * start, centre.y + out.y * start);
        organic::curve_outward(a, b, out, seed, wobble, dir)
    } else {
        // The branch leaves the parent's tip.
        let a = if parent.parent.is_none() || parent_framed {
            Pt::new(edge - dir * OVERLAP, r.cy)
        } else {
            Pt::new(edge, r.bottom() - 2.0)
        };
        organic::curve(a, b, seed, wobble)
    };

    let [a, .., b] = points;
    let mut length = distance(a, b);
    if style == BranchStyle::Straight {
        points = [a, a.lerp(b, 1.0 / 3.0), a.lerp(b, 2.0 / 3.0), b];
    } else if let Some(bend) = bend {
        points = through(a, b, bend.dots(a, b));
    }
    if all_around || bend.is_some() {
        length = points.windows(2).map(|w| distance(w[0], w[1])).sum();
    }
    Some(BranchCurve {
        points,
        run,
        style,
        seed,
        wobble,
        tail,
        dir,
        steps: organic::steps_for(length),
    })
}

fn distance(a: Pt, b: Pt) -> f32 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt()
}

/// Control points of the curve from `a` to `b` that passes through the dots,
/// one and two thirds along it.
fn through(a: Pt, b: Pt, [q1, q2]: [Pt; 2]) -> [Pt; 4] {
    let solve = |a: f32, b: f32, q1: f32, q2: f32| {
        let r1 = 27.0 * q1 - 8.0 * a - b;
        let r2 = 27.0 * q2 - a - 8.0 * b;
        ((2.0 * r1 - r2) / 18.0, (2.0 * r2 - r1) / 18.0)
    };
    let (x1, x2) = solve(a.x, b.x, q1.x, q2.x);
    let (y1, y2) = solve(a.y, b.y, q1.y, q2.y);
    [a, Pt::new(x1, y1), Pt::new(x2, y2), b]
}

/// How far from its centre a frame ends in the direction `d`, a unit vector.
fn frame_exit(shape: Shape, r: &Rect, d: Pt) -> f32 {
    let (hw, hh) = ((r.w / 2.0).max(1.0), (r.h / 2.0).max(1.0));
    let (dx, dy) = (d.x.abs().max(1e-4), d.y.abs().max(1e-4));
    if shape == Shape::Cloud {
        return 1.0 / ((dx / hw).powi(2) + (dy / hh).powi(2)).sqrt();
    }
    let radius = match shape {
        Shape::Marker | Shape::Bubble => (hw.min(hh) * 0.42).clamp(8.0, 30.0),
        Shape::RoundedBox => 14.0,
        _ => 0.0,
    }
    .min(hw)
    .min(hh);
    let straight = (hw / dx).min(hh / dy);
    let (cx, cy) = (hw - radius, hh - radius);
    if dx * straight <= cx || dy * straight <= cy {
        return straight;
    }
    // In a rounded corner: where the direction meets its circle.
    let along = dx * cx + dy * cy;
    along + (along * along - (cx * cx + cy * cy - radius * radius))
        .max(0.0)
        .sqrt()
}

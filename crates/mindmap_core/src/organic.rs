//! The organic look: tapered, gently wobbling branches and hand drawn frames.
//! Everything is deterministic from a seed so maps look the same every time.
use crate::geom::{Pt, Rng};

pub struct BranchGeom {
    /// Closed polygon outline of the tapered stroke.
    pub outline: Vec<Pt>,
    pub centerline: Vec<Pt>,
}

pub(crate) fn cubic(p0: Pt, p1: Pt, p2: Pt, p3: Pt, t: f32) -> Pt {
    let u = 1.0 - t;
    let (b0, b1, b2, b3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    Pt::new(
        b0 * p0.x + b1 * p1.x + b2 * p2.x + b3 * p3.x,
        b0 * p0.y + b1 * p1.y + b2 * p2.y + b3 * p3.y,
    )
}

/// Tapered organic branch from `a` to `b`, then a straight underline of
/// length `tail` continuing in `dir` (+1 right, -1 left) so a label can sit
/// on it. `w0` is the width at the parent end, `w1` at the tip. `wobble`
/// (0..1) adds hand drawn irregularity.
#[allow(clippy::too_many_arguments)]
pub fn branch(
    a: Pt,
    b: Pt,
    w0: f32,
    w1: f32,
    seed: u64,
    wobble: f32,
    tail: f32,
    dir: f32,
) -> BranchGeom {
    let steps = steps_for(chord(a, b));
    stroke(curve(a, b, seed, wobble), steps, w0, w1, seed, wobble, tail, dir)
}

fn chord(a: Pt, b: Pt) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    (dx * dx + dy * dy).sqrt().max(1.0)
}

/// Width of a branch at a part `t`, from 0 to 1, of its whole length.
pub(crate) fn taper(w0: f32, w1: f32, t: f32) -> f32 {
    w0 + (w1 - w0) * (t * t * (3.0 - 2.0 * t))
}

/// In how many pieces a curve of this length is drawn.
pub fn steps_for(length: f32) -> usize {
    ((length / 8.0) as usize).clamp(14, 56)
}

/// Control points of a branch that leaves and arrives horizontally, like a
/// growing one, with a seeded sideways drift so no two are identical.
pub fn curve(a: Pt, b: Pt, seed: u64, wobble: f32) -> [Pt; 4] {
    let mut rng = Rng(seed);
    let dx = b.x - a.x;
    let drift = wobble * chord(a, b) * 0.10;
    let p1 = Pt::new(a.x + dx * 0.55, a.y + rng.signed() * drift);
    let p2 = Pt::new(b.x - dx * 0.40, b.y + rng.signed() * drift * 0.4);
    [a, p1, p2, b]
}

/// Control points of a branch that leaves in the direction `out`, a unit
/// vector, and arrives horizontally, going towards `dir`. The drift is kept
/// small: neighbours that start close together must not cross.
pub fn curve_outward(a: Pt, b: Pt, out: Pt, seed: u64, wobble: f32, dir: f32) -> [Pt; 4] {
    let mut rng = Rng(seed);
    let len = chord(a, b);
    let drift = (wobble * len * 0.10).min(8.0);
    let (reach, aside) = (len * 0.45, rng.signed() * drift * 0.6);
    let p1 = Pt::new(
        a.x + out.x * reach - out.y * aside,
        a.y + out.y * reach + out.x * aside,
    );
    let back = (b.x - a.x).abs().max(20.0) * 0.5;
    let p2 = Pt::new(b.x - dir * back, b.y + rng.signed() * drift * 0.4);
    [a, p1, p2, b]
}

/// The tapered stroke along a curve, in `steps` pieces, followed by its
/// underline. The other arguments are those of `branch`.
#[allow(clippy::too_many_arguments)]
pub fn stroke(
    [a, p1, p2, b]: [Pt; 4],
    steps: usize,
    w0: f32,
    w1: f32,
    seed: u64,
    wobble: f32,
    tail: f32,
    dir: f32,
) -> BranchGeom {
    let mut rng = Rng(seed);
    // The first two numbers went into the curve.
    rng.signed();
    rng.signed();
    let phase = rng.signed() * std::f32::consts::PI;

    // Centreline: bezier part followed by the straight tail.
    let mut center: Vec<Pt> = (0..=steps)
        .map(|i| cubic(a, p1, p2, b, i as f32 / steps as f32))
        .collect();
    let tail_steps = (tail / 10.0).ceil() as usize;
    for i in 1..=tail_steps {
        let t = i as f32 / tail_steps as f32;
        // Tiny hand wobble in the underline so it is not ruler straight.
        let y = b.y + wobble * 1.2 * (t * 5.0 + phase).sin();
        center.push(Pt::new(b.x + dir * tail * t, y));
    }
    // Arc length parametrisation for a smooth taper over the whole stroke.
    let mut acc = vec![0.0f32; center.len()];
    for i in 1..center.len() {
        let (p, q) = (center[i - 1], center[i]);
        acc[i] = acc[i - 1] + ((q.x - p.x).powi(2) + (q.y - p.y).powi(2)).sqrt();
    }
    let total = acc.last().copied().unwrap_or(1.0).max(1.0);

    let mut left = Vec::with_capacity(center.len());
    let mut right = Vec::with_capacity(center.len());
    let mut last_w = w1;
    for i in 0..center.len() {
        let t = acc[i] / total;
        let prev = center[i.saturating_sub(1)];
        let next = center[(i + 1).min(center.len() - 1)];
        let (tx, ty) = (next.x - prev.x, next.y - prev.y);
        let tl = (tx * tx + ty * ty).sqrt().max(1e-3);
        let (nx, ny) = (-ty / tl, tx / tl);
        let ripple = 1.0 + wobble * 0.10 * (t * 6.0 + phase).sin();
        let w = (taper(w0, w1, t) * ripple).max(0.8);
        last_w = w;
        let c = center[i];
        left.push(Pt::new(c.x + nx * w / 2.0, c.y + ny * w / 2.0));
        right.push(Pt::new(c.x - nx * w / 2.0, c.y - ny * w / 2.0));
    }
    // Round tip cap.
    let tip = *center.last().unwrap();
    let prev = center[center.len().saturating_sub(2)];
    let (ux, uy) = (tip.x - prev.x, tip.y - prev.y);
    let ul = (ux * ux + uy * uy).sqrt().max(1e-3);
    let (ux, uy) = (ux / ul, uy / ul);
    let r = last_w / 2.0;
    let mut outline = left;
    for k in 1..=3 {
        let ang = std::f32::consts::FRAC_PI_2 - k as f32 * std::f32::consts::FRAC_PI_2 / 2.0;
        // From the left side (normal) around to the right side.
        let (nx, ny) = (-uy, ux);
        outline.push(Pt::new(
            tip.x + nx * r * ang.sin() + ux * r * ang.cos(),
            tip.y + ny * r * ang.sin() + uy * r * ang.cos(),
        ));
    }
    right.reverse();
    outline.extend(right);
    BranchGeom {
        outline,
        centerline: center,
    }
}

/// Smooth closed or open curve through `pts` as SVG path data, using
/// Catmull Rom to cubic bezier conversion. Offset by (ox, oy).
pub fn smooth_path(pts: &[Pt], ox: f32, oy: f32, closed: bool) -> String {
    let n = pts.len();
    if n < 3 {
        return String::new();
    }
    let at = |i: isize| -> Pt {
        if closed {
            pts[i.rem_euclid(n as isize) as usize]
        } else {
            pts[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let mut d = format!("M{:.1} {:.1}", pts[0].x + ox, pts[0].y + oy);
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs as isize {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        let c1 = Pt::new(p1.x + (p2.x - p0.x) / 6.0, p1.y + (p2.y - p0.y) / 6.0);
        let c2 = Pt::new(p2.x - (p3.x - p1.x) / 6.0, p2.y - (p3.y - p1.y) / 6.0);
        d.push_str(&format!(
            " C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
            c1.x + ox,
            c1.y + oy,
            c2.x + ox,
            c2.y + oy,
            p2.x + ox,
            p2.y + oy
        ));
    }
    if closed {
        d.push('Z');
    }
    d
}

/// Points along a hand drawn marker frame (rounded rectangle). The stroke
/// overshoots its start and slips inward, like a real marker loop.
pub fn marker_frame(w: f32, h: f32, seed: u64) -> Vec<Pt> {
    use std::f32::consts::{FRAC_PI_2, PI};
    let mut rng = Rng(seed);
    let (hw, hh) = (w / 2.0, h / 2.0);
    let r = (hh.min(hw) * 0.42).clamp(8.0, 30.0);
    let jit = 1.1;
    let mut out: Vec<Pt> = Vec::new();
    let mut p = |x: f32, y: f32, rng: &mut Rng| {
        out.push(Pt::new(x + rng.signed() * jit, y + rng.signed() * jit));
    };
    let edge = |i: usize, n: usize| i as f32 / n as f32;
    for i in 0..=8 {
        p(-hw + r + (w - 2.0 * r) * edge(i, 8), -hh, &mut rng);
    }
    for i in 0..=6 {
        let a = -FRAC_PI_2 + FRAC_PI_2 * edge(i, 6);
        p(hw - r + r * a.cos(), -hh + r + r * a.sin(), &mut rng);
    }
    for i in 0..=5 {
        p(hw, -hh + r + (h - 2.0 * r) * edge(i, 5), &mut rng);
    }
    for i in 0..=6 {
        let a = FRAC_PI_2 * edge(i, 6);
        p(hw - r + r * a.cos(), hh - r + r * a.sin(), &mut rng);
    }
    for i in 0..=8 {
        p(hw - r - (w - 2.0 * r) * edge(i, 8), hh, &mut rng);
    }
    for i in 0..=6 {
        let a = FRAC_PI_2 + FRAC_PI_2 * edge(i, 6);
        p(-hw + r + r * a.cos(), hh - r + r * a.sin(), &mut rng);
    }
    for i in 0..=5 {
        p(-hw, hh - r - (h - 2.0 * r) * edge(i, 5), &mut rng);
    }
    for i in 0..=6 {
        let a = PI + FRAC_PI_2 * edge(i, 6);
        p(-hw + r + r * a.cos(), -hh + r + r * a.sin(), &mut rng);
    }
    // Overshoot: a second pass along the top edge, shifted up and inward.
    for i in 1..=5 {
        let t = 0.1 + 0.5 * edge(i, 5);
        p(
            -hw + r + (w - 2.0 * r) * t,
            -hh - 5.0 + 4.0 * edge(i, 5),
            &mut rng,
        );
    }
    out
}

/// Cloud outline made of scalloped arcs, as SVG path data relative to centre.
pub fn cloud_path(w: f32, h: f32, seed: u64) -> String {
    let mut rng = Rng(seed);
    let (hw, hh) = (w / 2.0, h / 2.0);
    let n = ((w + h) / 26.0).round().max(8.0) as usize;
    // Sample an ellipse perimeter and bulge each arc outward.
    let pt = |i: usize| {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        Pt::new(hw * a.cos(), hh * a.sin())
    };
    let mut d = String::new();
    let start = pt(0);
    d.push_str(&format!("M{:.1} {:.1}", start.x, start.y));
    for i in 0..n {
        let a = pt(i);
        let b = pt(i + 1);
        let mid = a.lerp(b, 0.5);
        let k = 1.42 + rng.signed() * 0.05;
        let ctrl = Pt::new(mid.x * k, mid.y * k);
        d.push_str(&format!(
            " Q{:.1} {:.1} {:.1} {:.1}",
            ctrl.x, ctrl.y, b.x, b.y
        ));
    }
    d.push('Z');
    d
}

/// Speech bubble: rounded rectangle with a small tail at the bottom left,
/// as SVG path data relative to the node centre.
pub fn bubble_path(w: f32, h: f32) -> String {
    let (hw, hh) = (w / 2.0, h / 2.0);
    let r = (hh.min(hw) * 0.45).clamp(8.0, 26.0);
    let tail_x = -hw + r + 4.0;
    format!(
        "M{:.1} {:.1} H{:.1} A{r:.1} {r:.1} 0 0 1 {:.1} {:.1} V{:.1} A{r:.1} {r:.1} 0 0 1 {:.1} {:.1} \
         H{:.1} L{:.1} {:.1} L{:.1} {:.1} H{:.1} A{r:.1} {r:.1} 0 0 1 {:.1} {:.1} V{:.1} A{r:.1} {r:.1} 0 0 1 {:.1} {:.1}Z",
        -hw + r, -hh, hw - r, hw, -hh + r, hh - r, hw - r, hh,
        tail_x + 30.0, tail_x - 8.0, hh + 18.0, tail_x + 4.0, hh, -hw + r,
        -hw, hh - r, -hh + r, -hw + r, -hh
    )
}

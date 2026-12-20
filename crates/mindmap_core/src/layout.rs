use crate::branch_label;
use crate::content::{self, Block};
use crate::geom::Rect;
use crate::icons::{IconPlace, NodeIcon};
use crate::model::{MapLayout, MindMap, Node, NodeId, Side, IMAGE_PAD_FRAMED, IMAGE_PAD_PLAIN};
use crate::rich;
use std::collections::BTreeMap;

const H_GAP: f32 = 70.0;
const V_GAP: f32 = 14.0;
/// Space between the main branches in the radial layout.
const MAIN_GAP: f32 = 44.0;
/// Closest a main branch comes to the vertical line through its central idea.
const MAIN_NEAR: f32 = 50.0;
/// Empty space between the trees of two central ideas.
const TREE_GAP: f32 = 140.0;

/// Gap between a picture and its caption.
const CAPTION_GAP: f32 = 6.0;
/// Space a label without a frame keeps from its underline.
const UNDERLINE_GAP: f32 = 8.0;
/// Distance between the lines of a plain label, as a fraction of the size.
const LINE_PITCH: f32 = 1.25;
/// Air the background leaves around the text, and above the underline.
const BACKGROUND_PAD_X: f32 = 6.0;
const BACKGROUND_PAD_Y: f32 = 2.0;
const UNDERLINE_CLEAR: f32 = 4.0;

/// Gap between an icon and the text, in sizes of the text, and the least it
/// can be: the background of the text is wider than the text.
const ICON_GAP: f32 = 0.4;
const ICON_GAP_MIN: f32 = 8.0;

/// Side of the signs for a note and an address, and the space between them, in
/// sizes of the text.
const SIGN_SIZE: f32 = 0.8;
const SIGN_GAP: f32 = 0.3;

/// Padding around the picture of an image node.
pub fn image_pad(framed: bool) -> f32 {
    if framed {
        IMAGE_PAD_FRAMED
    } else {
        IMAGE_PAD_PLAIN
    }
}

/// Headroom over the summed glyph widths, for kerning and rounding.
pub const TEXT_SLACK: f32 = 1.02;

/// Size of the label of a node, without padding.
fn label_size(n: &Node, block: Option<&Block>) -> (f32, f32) {
    // Without text a block is nothing at all, even if its line was aligned.
    if let Some(b) = block.filter(|_| !n.text.is_empty()) {
        return (b.width * TEXT_SLACK, b.height);
    }
    let longest = n
        .text
        .lines()
        .map(|l| crate::fonts::text_width(l, &n.font, n.bold, n.font_size) * TEXT_SLACK)
        // An empty label still needs something to click on.
        .fold(n.font_size, f32::max);
    let lines = n.text.lines().count().max(1) as f32;
    (longest, lines * n.font_size * 1.3)
}

/// Space around the content of a node without a picture.
fn padding(n: &Node) -> (f32, f32) {
    let pad = if n.shape == crate::model::Shape::None {
        14.0
    } else {
        36.0
    };
    (pad, pad * 0.8)
}

/// Size of a node with its text only.
fn text_size(map: &MindMap, n: &Node) -> (f32, f32) {
    let (w, h) = label_size(n, content::block(map, n).as_ref());
    let (px, py) = padding(n);
    (w + px, h + py + map.underline_room(n))
}

/// Side of an icon, and its distance from the text.
fn icon_size(n: &Node, icon: &NodeIcon) -> (f32, f32) {
    (n.font_size * icon.size.scale(), icon_gap(n))
}

fn icon_gap(n: &Node) -> f32 {
    (n.font_size * ICON_GAP).max(ICON_GAP_MIN)
}

/// Width of the signs of a node, side by side.
fn signs_width(n: &Node) -> f32 {
    let count = n.signs() as f32;
    n.font_size * (SIGN_SIZE * count + SIGN_GAP * (count - 1.0).max(0.0))
}

/// Room the signs take after the text, with the gap before them.
fn signs_room(n: &Node) -> f32 {
    if n.signs() == 0 {
        0.0
    } else {
        icon_gap(n) + signs_width(n)
    }
}

fn no_text(n: &Node) -> bool {
    n.text.trim().is_empty()
}

/// Size of a node without a picture: its text, its icon and its signs.
fn content_size(map: &MindMap, n: &Node) -> (f32, f32) {
    let (w, h) = text_size(map, n);
    let signs = signs_room(n);
    let w = w + signs;
    let Some(icon) = map.shown_icon(n.id) else {
        return (w, h);
    };
    let (side, gap) = icon_size(n, icon);
    let (px, py) = padding(n);
    let py = py + map.underline_room(n);
    if no_text(n) {
        return (side + px + signs, side + py);
    }
    match icon.place {
        IconPlace::Left => (w + side + gap, h.max(side + py)),
        IconPlace::Above => (w.max(side + px), h + side + gap),
    }
}

/// The part of a node its text has for itself: all of it, or what its icon and
/// its signs leave. It is as high as the node would be without the icon, so a
/// text is placed in it as in a node of its own.
pub fn text_area(map: &MindMap, n: &Node, r: &Rect) -> Rect {
    if map.node_image_size(n.id).is_some() && n.text.is_empty() {
        return *r; // the signs are under the picture
    }
    let signs = signs_room(n);
    let r = &Rect {
        cx: r.cx - signs / 2.0,
        w: r.w - signs,
        ..*r
    };
    let icon = match map.shown_icon(n.id) {
        Some(i) if !no_text(n) => i,
        _ => return *r,
    };
    let (side, gap) = icon_size(n, icon);
    let h = text_size(map, n).1;
    match icon.place {
        IconPlace::Left => Rect {
            cx: r.cx + (side + gap) / 2.0,
            cy: r.cy,
            w: r.w - side - gap,
            h,
        },
        IconPlace::Above => Rect {
            cx: r.cx,
            cy: r.bottom() - h / 2.0,
            w: r.w,
            h,
        },
    }
}

/// Where the icon of a node goes. None if it shows none.
pub fn icon_rect(map: &MindMap, n: &Node, r: &Rect) -> Option<Rect> {
    let icon = map.shown_icon(n.id)?;
    let (side, _) = icon_size(n, icon);
    let (px, py) = padding(n);
    let (cx, mut cy) = if no_text(n) {
        (text_area(map, n, r).cx, r.cy)
    } else if icon.place == IconPlace::Left {
        // Level with the text as it is seen, not with its area.
        let text = label_rect(map, n, &text_area(map, n, r));
        (r.left() + (px + side) / 2.0, text.map_or(r.cy, |t| t.cy))
    } else {
        (r.cx, r.top() + (py + side) / 2.0)
    };
    if n.shape == crate::model::Shape::None {
        cy = cy.min(r.bottom() - UNDERLINE_GAP - map.underline_room(n) - side / 2.0);
    }
    Some(Rect {
        cx,
        cy,
        w: side,
        h: side,
    })
}

/// Where the signs of a node go: after the text, level with it, the note first.
/// Under a picture without a caption.
pub fn sign_rects(map: &MindMap, n: &Node, r: &Rect) -> Vec<Rect> {
    let side = n.font_size * SIGN_SIZE;
    let framed = n.shape != crate::model::Shape::None;
    let area = text_area(map, n, r);
    let (left, cy) = if map.node_image_size(n.id).is_some() && n.text.is_empty() {
        let bottom = r.bottom() - image_pad(framed);
        (r.cx - signs_width(n) / 2.0, bottom - side / 2.0)
    } else if let Some(icon) = icon_rect(map, n, r).filter(|_| no_text(n)) {
        (icon.right() + icon_gap(n), icon.cy)
    } else {
        let width = label_size(n, content::block(map, n).as_ref()).0;
        let space = label_space(map, n, width);
        let text = label_rect(map, n, &area);
        (
            area.cx + space / 2.0 + icon_gap(n),
            text.map_or(area.cy, |t| t.cy),
        )
    };
    (0..n.signs())
        .map(|i| Rect {
            cx: left + side / 2.0 + i as f32 * n.font_size * (SIGN_SIZE + SIGN_GAP),
            cy,
            w: side,
            h: side,
        })
        .collect()
}

/// Baseline of the last line of a plain label, in the area of the text.
pub fn text_baseline(map: &MindMap, n: &Node, r: &Rect) -> f32 {
    let framed = n.shape != crate::model::Shape::None;
    if map.node_image_size(n.id).is_some() {
        // The text is a caption under the picture.
        r.bottom() - image_pad(framed) - n.font_size * 0.3
    } else if framed {
        let extra = (n.text.lines().count().max(1) as f32 - 1.0) * n.font_size * LINE_PITCH / 2.0;
        r.cy + n.font_size * 0.35 + extra
    } else {
        r.bottom() - 12.0 - map.underline_room(n)
    }
}

/// The area behind the text of a node, for its background: as big as the
/// text plus a little air. `r` is the area of the text. None without text.
pub fn label_rect(map: &MindMap, n: &Node, r: &Rect) -> Option<Rect> {
    if n.text.trim().is_empty() {
        return None;
    }
    let block = content::block(map, n);
    let (w, h) = label_size(n, block.as_ref());
    let w = label_space(map, n, w);
    let (top, bottom) = if block.is_some() {
        let top = block_top(map, n, r, h);
        (top, top + h)
    } else {
        let last = text_baseline(map, n, r);
        let first = last - (n.text.lines().count() as f32 - 1.0) * n.font_size * LINE_PITCH;
        (first - n.font_size * 0.95, last + n.font_size * 0.35)
    };
    let mut bottom = bottom + BACKGROUND_PAD_Y;
    if n.shape == crate::model::Shape::None && map.node_image_size(n.id).is_none() {
        // Never over the underline the label sits on.
        bottom = bottom.min(r.bottom() - UNDERLINE_CLEAR - map.underline_room(n));
    }
    let top = top - BACKGROUND_PAD_Y;
    Some(Rect {
        cx: r.cx,
        cy: (top + bottom) / 2.0,
        // An aligned caption can be as wide as its picture: never wider than
        // the node.
        w: (w + BACKGROUND_PAD_X * 2.0).min(r.w),
        h: bottom - top,
    })
}

/// Where the text of a node is seen, as wide as it takes on the canvas, for
/// the handle of its width. `r` is the area of the text. None for a caption,
/// which follows its picture, and without text.
pub fn text_rect(map: &MindMap, n: &Node, r: &Rect) -> Option<Rect> {
    if map.node_image_size(n.id).is_some() {
        return None;
    }
    let around = label_rect(map, n, r)?;
    let w = label_size(n, content::block(map, n).as_ref()).0;
    Some(Rect {
        cx: r.cx,
        cy: around.cy,
        w,
        h: around.h - BACKGROUND_PAD_Y * 2.0,
    })
}

/// The width in which the lines of a label are aligned: that of the label, or
/// of the picture it is the caption of, less its signs, if larger.
fn label_space(map: &MindMap, n: &Node, width: f32) -> f32 {
    match map.node_image_size(n.id) {
        Some((iw, _)) if rich::is_aligned(n) => width.max(iw - signs_room(n)),
        _ => width,
    }
}

/// The label of a node with formulas, mixed styles, lists or aligned lines,
/// placed inside the area of the text. Empty for a plain text label.
pub fn place_runs(map: &MindMap, n: &Node, r: &Rect) -> Vec<content::Run> {
    let Some(block) = content::block(map, n) else {
        return vec![];
    };
    let top = block_top(map, n, r, block.height);
    let space = label_space(map, n, block.width);
    block.place(r.cx, top, space)
}

fn block_top(map: &MindMap, n: &Node, r: &Rect, height: f32) -> f32 {
    let framed = n.shape != crate::model::Shape::None;
    if map.node_image_size(n.id).is_some() {
        r.bottom() - image_pad(framed) - height
    } else if framed {
        r.cy - height / 2.0
    } else {
        r.bottom() - UNDERLINE_GAP - map.underline_room(n) - height
    }
}

/// Where everything in sight goes.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub rects: BTreeMap<NodeId, Rect>,
    /// How much longer than usual the branch that reaches a node is, to make
    /// room for its label. Only those that are.
    pub runs: BTreeMap<NodeId, f32>,
}

/// Where the nodes go.
pub fn layout(map: &MindMap) -> BTreeMap<NodeId, Rect> {
    arrange(map).rects
}

pub fn arrange(map: &MindMap) -> Places {
    let mut sizes = BTreeMap::new();
    for (id, n) in &map.nodes {
        let framed = n.shape != crate::model::Shape::None;
        let size = match map.node_image_size(*id) {
            // A picture node is the picture with its text, if any, as a caption.
            Some((iw, ih)) => {
                let pad = image_pad(framed) * 2.0;
                let (lw, lh) = label_size(n, content::block(map, n).as_ref());
                if n.text.is_empty() && n.signs() > 0 {
                    let under = CAPTION_GAP + n.font_size * SIGN_SIZE;
                    (iw.max(signs_width(n)) + pad, ih + under + pad)
                } else if n.text.is_empty() {
                    (iw + pad, ih + pad)
                } else {
                    // Some air beside a caption wider than its picture.
                    (iw.max(lw + 14.0 + signs_room(n)) + pad, ih + CAPTION_GAP + lh + pad)
                }
            }
            None => content_size(map, n),
        };
        sizes.insert(*id, size);
    }
    let mut out = Places::default();
    // Where the next central idea's tree may start: the bottom of the trees
    // above it, measured without their own manual offset, so dragging one
    // central idea never shoves the others.
    let mut cursor = 0.0_f32;
    for (i, root) in map.roots().into_iter().enumerate() {
        let mut tree = Places::default();
        let (rw, rh) = sizes[&root];
        tree.rects.insert(
            root,
            Rect {
                cx: 0.0,
                cy: 0.0,
                w: rw,
                h: rh,
            },
        );
        for side in [Side::Right, Side::Left] {
            match map.layout {
                MapLayout::Columns => place_children(map, root, side, &sizes, &mut tree),
                MapLayout::Radial => place_arc(map, root, side, &sizes, &mut tree),
            }
        }
        // Manual offsets are applied top down so they carry the whole subtree.
        let Places { rects: mut tree, runs } = tree;
        apply_offsets(map, root, 0.0, 0.0, &mut tree);
        let rdy = map.nodes[&root].dy;
        let top = tree.values().map(|r| r.top()).fold(f32::MAX, f32::min) - rdy;
        let bottom = tree.values().map(|r| r.bottom()).fold(f32::MIN, f32::max) - rdy;
        // The first tree stays centred on the origin; later ones stack below.
        let ty = if i == 0 { 0.0 } else { cursor + TREE_GAP - top };
        for r in tree.values_mut() {
            r.cy += ty;
        }
        cursor = bottom + ty;
        out.rects.extend(tree);
        out.runs.extend(runs);
    }
    out
}

fn visible_children(map: &MindMap, id: NodeId, side: Option<Side>) -> Vec<NodeId> {
    let n = &map.nodes[&id];
    if n.collapsed {
        return vec![];
    }
    n.children
        .iter()
        .copied()
        .filter(|c| side.is_none_or(|s| map.nodes[c].side == s))
        .collect()
}

/// The branches in sight that hang where this one does, on the same side, in
/// their order from top to bottom.
pub(crate) fn visible_siblings(map: &MindMap, id: NodeId) -> Vec<NodeId> {
    let n = &map.nodes[&id];
    n.parent
        .map_or(vec![], |p| visible_children(map, p, Some(n.side)))
}

/// Moves the nodes just placed on one side of a parent out of the way of the
/// labels of their branches, each as much as it needs.
fn make_room(map: &MindMap, kids: &[NodeId], side: Side, out: &mut Places) {
    let dir = if side == Side::Right { 1.0 } else { -1.0 };
    // From the top: each label keeps away from the branch above it.
    for k in kids {
        let run = branch_label::longer_by(map, out, *k);
        if run > 0.0 {
            out.runs.insert(*k, run);
            if let Some(r) = out.rects.get_mut(k) {
                r.cx += dir * run;
            }
        }
    }
}

/// Space between the branches that hang on a node, wider for thick ones.
fn gap_under(map: &MindMap, parent: NodeId) -> f32 {
    V_GAP + map.extra_reach(map.depth(parent) + 1)
}

/// Vertical space a node and its visible descendants need.
fn subtree_height(map: &MindMap, id: NodeId, sizes: &BTreeMap<NodeId, (f32, f32)>) -> f32 {
    let own = branch_label::band(map, &map.nodes[&id], sizes[&id].1);
    let kids = visible_children(map, id, None);
    if kids.is_empty() {
        return own;
    }
    let sum: f32 = kids
        .iter()
        .map(|k| subtree_height(map, *k, sizes))
        .sum::<f32>()
        + gap_under(map, id) * (kids.len() as f32 - 1.0);
    sum.max(own)
}

fn place_children(
    map: &MindMap,
    parent: NodeId,
    side: Side,
    sizes: &BTreeMap<NodeId, (f32, f32)>,
    out: &mut Places,
) {
    let is_root = map.nodes[&parent].parent.is_none();
    let kids = visible_children(map, parent, if is_root { Some(side) } else { None });
    if kids.is_empty() {
        return;
    }
    let hs: Vec<f32> = kids
        .iter()
        .map(|k| subtree_height(map, *k, sizes))
        .collect();
    let gap = gap_under(map, parent);
    let total: f32 = hs.iter().sum::<f32>() + gap * (kids.len() as f32 - 1.0);
    let p = out.rects[&parent];
    let dir = if side == Side::Right { 1.0 } else { -1.0 };
    let mut y = p.cy - total / 2.0;
    for (k, h) in kids.iter().zip(hs) {
        let (w, nh) = sizes[k];
        let edge = if dir > 0.0 { p.right() } else { p.left() };
        let cx = edge + dir * (H_GAP + w / 2.0);
        out.rects.insert(
            *k,
            Rect {
                cx,
                cy: y + h / 2.0,
                w,
                h: nh,
            },
        );
        y += h + gap;
    }
    make_room(map, &kids, side, out);
    for k in kids {
        place_children(map, k, side, sizes, out);
    }
}

/// Places the main branches of one side on an arc around the central idea, and
/// what hangs on them as usual. Each one has a band of its own height, so they
/// cannot overlap; the closer a band is to the middle, the further out it is,
/// so their branches do not run into each other.
fn place_arc(
    map: &MindMap,
    root: NodeId,
    side: Side,
    sizes: &BTreeMap<NodeId, (f32, f32)>,
    out: &mut Places,
) {
    let kids = visible_children(map, root, Some(side));
    if kids.is_empty() {
        return;
    }
    let p = out.rects[&root];
    let heights: Vec<f32> = kids
        .iter()
        .map(|k| subtree_height(map, *k, sizes))
        .collect();
    let gap = MAIN_GAP + map.extra_reach(1);
    let total: f32 = heights.iter().sum::<f32>() + gap * (kids.len() as f32 - 1.0);
    let mut y = -total / 2.0;
    let mut bands = vec![];
    for h in heights {
        bands.push((y + h / 2.0, h));
        y += h + gap;
    }
    let reach = bands.iter().map(|(cy, _)| cy.abs()).fold(0.0, f32::max);
    let beside = p.w / 2.0 + H_GAP;
    let widest = beside + (reach * 0.3).min(160.0);
    let tallest = (reach * 1.12).max(1.0);
    let dir = if side == Side::Right { 1.0 } else { -1.0 };
    for (k, (cy, h)) in kids.iter().zip(bands) {
        let arc = widest * (1.0 - (cy / tallest).powi(2)).max(0.0).sqrt();
        // Beside the frame it must clear it; above and below it can come in.
        let clear = if cy.abs() - h / 2.0 < p.h / 2.0 + MAIN_GAP / 2.0 {
            beside
        } else {
            MAIN_NEAR
        };
        let (w, nh) = sizes[k];
        out.rects.insert(
            *k,
            Rect {
                cx: p.cx + dir * (arc.max(clear) + w / 2.0),
                cy: p.cy + cy,
                w,
                h: nh,
            },
        );
    }
    make_room(map, &kids, side, out);
    for k in kids {
        place_children(map, k, side, sizes, out);
    }
}

fn apply_offsets(map: &MindMap, id: NodeId, ax: f32, ay: f32, out: &mut BTreeMap<NodeId, Rect>) {
    let n = &map.nodes[&id];
    let (tx, ty) = (ax + n.dx, ay + n.dy);
    if let Some(r) = out.get_mut(&id) {
        r.cx += tx;
        r.cy += ty;
    }
    for c in visible_children(map, id, None) {
        apply_offsets(map, c, tx, ty, out);
    }
}

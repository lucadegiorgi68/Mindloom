use crate::content::{self, Block};
use crate::geom::Rect;
use crate::model::{MindMap, Node, NodeId, Side, IMAGE_PAD_FRAMED, IMAGE_PAD_PLAIN};
use std::collections::BTreeMap;

const H_GAP: f32 = 70.0;
const V_GAP: f32 = 14.0;
/// Empty space between the trees of two central ideas.
const TREE_GAP: f32 = 140.0;

/// Gap between a picture and its caption.
const CAPTION_GAP: f32 = 6.0;
/// Space a label without a frame keeps from its underline.
const UNDERLINE_GAP: f32 = 8.0;

/// Padding around the picture of an image node.
pub fn image_pad(framed: bool) -> f32 {
    if framed {
        IMAGE_PAD_FRAMED
    } else {
        IMAGE_PAD_PLAIN
    }
}

/// Headroom over the summed glyph widths, for kerning and rounding.
const TEXT_SLACK: f32 = 1.02;

/// Size of the label of a node, without padding.
fn label_size(n: &Node, block: Option<&Block>) -> (f32, f32) {
    if let Some(b) = block {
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

/// The label of a node with formulas, placed inside the node's rectangle.
/// Empty for a plain text label.
pub fn place_runs(map: &MindMap, n: &Node, r: &Rect) -> Vec<content::Run> {
    let Some(block) = content::block(map, n) else {
        return vec![];
    };
    let framed = n.shape != crate::model::Shape::None;
    let top = if map.node_image_size(n.id).is_some() {
        r.bottom() - image_pad(framed) - block.height
    } else if framed {
        r.cy - block.height / 2.0
    } else {
        r.bottom() - UNDERLINE_GAP - block.height
    };
    block.place(r.cx, top)
}

pub fn layout(map: &MindMap) -> BTreeMap<NodeId, Rect> {
    let mut sizes = BTreeMap::new();
    for (id, n) in &map.nodes {
        let framed = n.shape != crate::model::Shape::None;
        let (lw, lh) = label_size(n, content::block(map, n).as_ref());
        let size = match map.node_image_size(*id) {
            // A picture node is the picture with its text, if any, as a caption.
            Some((iw, ih)) => {
                let pad = image_pad(framed) * 2.0;
                if n.text.is_empty() {
                    (iw + pad, ih + pad)
                } else {
                    // Some air beside a caption wider than its picture.
                    (iw.max(lw + 14.0) + pad, ih + CAPTION_GAP + lh + pad)
                }
            }
            None => {
                let pad = if framed { 36.0 } else { 14.0 };
                (lw + pad, lh + pad * 0.8)
            }
        };
        sizes.insert(*id, size);
    }
    let mut out = BTreeMap::new();
    // Where the next central idea's tree may start: the bottom of the trees
    // above it, measured without their own manual offset, so dragging one
    // central idea never shoves the others.
    let mut cursor = 0.0_f32;
    for (i, root) in map.roots().into_iter().enumerate() {
        let mut tree = BTreeMap::new();
        let (rw, rh) = sizes[&root];
        tree.insert(
            root,
            Rect {
                cx: 0.0,
                cy: 0.0,
                w: rw,
                h: rh,
            },
        );
        for side in [Side::Right, Side::Left] {
            place_children(map, root, side, &sizes, &mut tree);
        }
        // Manual offsets are applied top down so they carry the whole subtree.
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
        out.extend(tree);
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

/// Vertical space a node and its visible descendants need.
fn subtree_height(map: &MindMap, id: NodeId, sizes: &BTreeMap<NodeId, (f32, f32)>) -> f32 {
    let own = sizes[&id].1;
    let kids = visible_children(map, id, None);
    if kids.is_empty() {
        return own;
    }
    let sum: f32 = kids
        .iter()
        .map(|k| subtree_height(map, *k, sizes))
        .sum::<f32>()
        + V_GAP * (kids.len() as f32 - 1.0);
    sum.max(own)
}

fn place_children(
    map: &MindMap,
    parent: NodeId,
    side: Side,
    sizes: &BTreeMap<NodeId, (f32, f32)>,
    out: &mut BTreeMap<NodeId, Rect>,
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
    let total: f32 = hs.iter().sum::<f32>() + V_GAP * (kids.len() as f32 - 1.0);
    let p = out[&parent];
    let dir = if side == Side::Right { 1.0 } else { -1.0 };
    let mut y = p.cy - total / 2.0;
    for (k, h) in kids.iter().zip(hs) {
        let (w, nh) = sizes[k];
        let edge = if dir > 0.0 { p.right() } else { p.left() };
        let cx = edge + dir * (H_GAP + w / 2.0);
        out.insert(
            *k,
            Rect {
                cx,
                cy: y + h / 2.0,
                w,
                h: nh,
            },
        );
        place_children(map, *k, side, sizes, out);
        y += h + V_GAP;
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

//! How thick the branches of the whole map are.
use crate::model::{MindMap, Node, NodeId, Shape};

/// Thickness in hundredths of the usual one, and its limits.
pub const DEFAULT_THICKNESS: f32 = 100.0;
pub const MIN_THICKNESS: f32 = 50.0;
pub const MAX_THICKNESS: f32 = 200.0;

/// Width at the tip of a branch nothing hangs on.
const TIP: f32 = 2.5;

pub(crate) fn default_thickness() -> f32 {
    DEFAULT_THICKNESS
}

/// Usual width at the start of a branch, by its distance from the central idea.
fn usual_width(depth: usize) -> f32 {
    match depth {
        0 | 1 => 16.0,
        2 => 9.0,
        3 => 6.0,
        _ => 4.0,
    }
}

impl MindMap {
    /// Makes every branch this thick, in hundredths of the usual thickness, or
    /// the nearest one allowed. False if nothing changes.
    pub fn set_thickness(&mut self, percent: f32) -> bool {
        if !percent.is_finite() {
            return false;
        }
        let percent = percent.round().clamp(MIN_THICKNESS, MAX_THICKNESS);
        let changed = percent != self.thickness;
        self.thickness = percent;
        changed
    }

    /// Replaces a thickness that makes no sense, from a damaged file.
    pub fn check_thickness(&mut self) {
        if !(MIN_THICKNESS..=MAX_THICKNESS).contains(&self.thickness) {
            self.thickness = DEFAULT_THICKNESS;
        }
    }

    /// Width of the branch that reaches a node, at its start and at its tip.
    pub(crate) fn branch_widths(&self, id: NodeId) -> (f32, f32) {
        let depth = self.depth(id);
        let tip = if self.nodes[&id].children.is_empty() {
            TIP
        } else {
            usual_width(depth + 1)
        };
        let scale = self.thickness / 100.0;
        (usual_width(depth) * scale, tip * scale)
    }

    /// How much further than usual a branch at this depth reaches to each side
    /// of its line. Nothing for thin ones: they leave the layout as it is.
    pub(crate) fn extra_reach(&self, depth: usize) -> f32 {
        usual_width(depth) * (self.thickness / 100.0 - 1.0).max(0.0) / 2.0
    }

    /// Further room a label keeps from the branch that runs under it. None for
    /// what has no branch under it: frames, pictures and central ideas.
    pub(crate) fn underline_room(&self, n: &Node) -> f32 {
        if n.shape != Shape::None || n.parent.is_none() || self.node_image_size(n.id).is_some() {
            return 0.0;
        }
        self.extra_reach(self.depth(n.id))
    }
}

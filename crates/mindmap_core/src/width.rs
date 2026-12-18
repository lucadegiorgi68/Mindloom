//! The largest width chosen by hand for the text of a node.
use crate::content::text_widths;
use crate::layout::TEXT_SLACK;
use crate::model::{MindMap, NodeId};

/// A width this close to that of the longest line is the automatic one.
const NEAR_FULL: f32 = 0.5;

impl MindMap {
    /// Gives the text of a node a largest width, as wide as it is seen on the
    /// canvas, or its automatic width with None. The width stays between the
    /// least the text can have and that of the longest line; the longest line
    /// or more is the automatic width. It is kept in sizes of the text, so it
    /// follows the size. False if nothing changes, or for a node with a
    /// picture or without text.
    pub fn set_text_width(&mut self, id: NodeId, shown: Option<f32>) -> bool {
        let Some(n) = self.nodes.get(&id) else {
            return false;
        };
        if self.node_image_size(id).is_some() || n.text.trim().is_empty() {
            return false;
        }
        let wrap = match shown {
            None => None,
            Some(w) if !w.is_finite() => return false,
            Some(w) => {
                let (least, most) = text_widths(self, n);
                let w = (w / TEXT_SLACK).max(least);
                (w < most - NEAR_FULL).then(|| w / n.font_size)
            }
        };
        if wrap == n.wrap {
            return false;
        }
        if let Some(n) = self.nodes.get_mut(&id) {
            n.wrap = wrap;
        }
        true
    }
}

//! Reorganising a map: moving the selection, changing the order and the side
//! of branches, and copying them.
use crate::curve::{branch_curve, Bend};
use crate::geom::Pt;
use crate::layout::{arrange, layout};
use crate::model::{
    clamp_image_width, BranchStyle, Link, MapLayout, MindMap, NodeId, NodeImage, Shape, Side,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl MindMap {
    // ---------- Moving the selection ----------

    /// The node an arrow key leads to from `id`. None if there is none.
    pub fn neighbour(&self, id: NodeId, direction: Direction) -> Option<NodeId> {
        let node = self.nodes.get(&id)?;
        let rects = layout(self);
        let here = rects.get(&id)?.cy;
        let nearest = |ids: Vec<NodeId>| {
            ids.into_iter()
                .filter_map(|n| Some((n, (rects.get(&n)?.cy - here).abs())))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(n, _)| n)
        };
        let side = match direction {
            Direction::Left => Side::Left,
            Direction::Right => Side::Right,
            Direction::Up | Direction::Down => {
                return self.above_or_below(id, direction == Direction::Up, &rects);
            }
        };
        if node.parent.is_some() && node.side != side {
            return node.parent;
        }
        nearest(
            node.children
                .iter()
                .copied()
                .filter(|c| self.nodes[c].side == side)
                .collect(),
        )
    }

    fn above_or_below(
        &self,
        id: NodeId,
        up: bool,
        rects: &BTreeMap<NodeId, crate::geom::Rect>,
    ) -> Option<NodeId> {
        let mut line: Vec<NodeId> = if self.is_central(id) {
            self.roots()
        } else {
            let (tree, depth, side) = (self.tree_of(id), self.depth(id), self.nodes[&id].side);
            let mut same: Vec<NodeId> = rects
                .keys()
                .copied()
                .filter(|n| {
                    self.nodes[n].side == side
                        && self.depth(*n) == depth
                        && self.tree_of(*n) == tree
                })
                .collect();
            same.sort_by(|a, b| rects[a].cy.total_cmp(&rects[b].cy));
            same
        };
        if up {
            line.reverse();
        }
        let at = line.iter().position(|n| *n == id)?;
        line.get(at + 1).copied()
    }

    /// The central idea a node belongs to.
    fn tree_of(&self, mut id: NodeId) -> NodeId {
        while let Some(p) = self.nodes.get(&id).and_then(|n| n.parent) {
            id = p;
        }
        id
    }

    // ---------- Order and side ----------

    /// Swaps a branch with the sibling above or below it on the same side. It
    /// goes back to its automatic place, or the new order might not show.
    pub fn reorder(&mut self, id: NodeId, up: bool) -> bool {
        let Some(parent) = self.nodes.get(&id).and_then(|n| n.parent) else {
            return false;
        };
        let side = self.nodes[&id].side;
        let kids = &self.nodes[&parent].children;
        let Some(at) = kids.iter().position(|c| *c == id) else {
            return false;
        };
        let same_side = |i: &usize| self.nodes[&kids[*i]].side == side;
        let other = if up {
            (0..at).rev().find(same_side)
        } else {
            (at + 1..kids.len()).find(same_side)
        };
        let Some(other) = other else {
            return false;
        };
        if let Some(p) = self.nodes.get_mut(&parent) {
            p.children.swap(at, other);
        }
        self.reset_offset(id);
        true
    }

    /// Sends a main branch to a side of its central idea, last in order and in
    /// its automatic place. False if it is there already, or no main branch.
    pub fn set_side(&mut self, id: NodeId, side: Side) -> bool {
        let Some(parent) = self.main_branch_parent(id) else {
            return false;
        };
        if self.nodes[&id].side == side {
            return false;
        }
        self.turn(id, side);
        self.reset_offset(id);
        if let Some(p) = self.nodes.get_mut(&parent) {
            p.children.retain(|c| *c != id);
            p.children.push(id);
        }
        true
    }

    /// Moves a node by hand. A main branch dropped beyond the centre of its
    /// central idea changes side, and stays where it was dropped.
    pub fn move_node(&mut self, id: NodeId, dx: f32, dy: f32) -> bool {
        if !self.nodes.contains_key(&id) {
            return false;
        }
        if !self.drop_on_other_side(id, dx, dy) {
            if let Some(n) = self.nodes.get_mut(&id) {
                n.dx += dx;
                n.dy += dy;
            }
        }
        true
    }

    fn drop_on_other_side(&mut self, id: NodeId, dx: f32, dy: f32) -> bool {
        let Some(parent) = self.main_branch_parent(id) else {
            return false;
        };
        let before = layout(self);
        let (Some(r), Some(centre)) = (before.get(&id), before.get(&parent)) else {
            return false;
        };
        // Where it was dropped, seen from the central idea.
        let (x, y) = (r.cx + dx - centre.cx, r.cy + dy - centre.cy);
        let side = match self.nodes[&id].side {
            Side::Right if x < 0.0 => Side::Left,
            Side::Left if x > 0.0 => Side::Right,
            _ => return false,
        };
        self.set_side(id, side);
        // Its place in the order follows from the height.
        let kids = &self.nodes[&parent].children;
        let below = kids.iter().position(|c| {
            *c != id
                && self.nodes[c].side == side
                && before.get(c).is_some_and(|k| k.cy - centre.cy > y)
        });
        if let (Some(at), Some(p)) = (below, self.nodes.get_mut(&parent)) {
            p.children.pop();
            p.children.insert(at, id);
        }
        let after = layout(self);
        if let (Some(r), Some(centre)) = (after.get(&id), after.get(&parent)) {
            let offset = (x - (r.cx - centre.cx), y - (r.cy - centre.cy));
            if let Some(n) = self.nodes.get_mut(&id) {
                (n.dx, n.dy) = offset;
            }
        }
        true
    }

    /// The central idea a main branch hangs on. None for any other node.
    fn main_branch_parent(&self, id: NodeId) -> Option<NodeId> {
        let parent = self.nodes.get(&id)?.parent?;
        self.is_central(parent).then_some(parent)
    }

    /// Puts a whole branch on a side. Moves and bends by hand are mirrored.
    fn turn(&mut self, id: NodeId, side: Side) {
        let mut stack = vec![id];
        while let Some(i) = stack.pop() {
            if let Some(n) = self.nodes.get_mut(&i) {
                if n.side != side {
                    n.side = side;
                    n.dx = -n.dx;
                    n.bend = n.bend.map(Bend::mirrored);
                }
                stack.extend(n.children.iter().copied());
            }
        }
    }

    fn reset_offset(&mut self, id: NodeId) {
        if let Some(n) = self.nodes.get_mut(&id) {
            n.dx = 0.0;
            n.dy = 0.0;
        }
    }

    // ---------- Shape ----------

    /// False if the map has this layout already.
    pub fn set_layout(&mut self, layout: MapLayout) -> bool {
        let changed = self.layout != layout;
        self.layout = layout;
        changed
    }

    /// Draws a branch and everything under it with another line. False if it
    /// is all like that already.
    pub fn set_branch_style(&mut self, id: NodeId, style: BranchStyle) -> bool {
        let mut changed = false;
        let mut stack = vec![id];
        while let Some(i) = stack.pop() {
            if let Some(n) = self.nodes.get_mut(&i) {
                changed |= n.branch_style != style;
                n.branch_style = style;
                stack.extend(n.children.iter().copied());
            }
        }
        changed
    }

    /// Moves one of the two dots (0 or 1) of the branch that reaches a node.
    /// False if it has none: a central idea, a straight or a hidden branch.
    pub fn bend_branch(&mut self, id: NodeId, dot: usize, to: Pt) -> bool {
        let Some(curve) = branch_curve(self, &arrange(self), id) else {
            return false;
        };
        if curve.style == BranchStyle::Straight || !to.x.is_finite() || !to.y.is_finite() {
            return false;
        }
        let mut dots = curve.dots();
        let Some(d) = dots.get_mut(dot) else {
            return false;
        };
        *d = to;
        let (a, b) = (curve.points[0], curve.end());
        match self.nodes.get_mut(&id) {
            Some(n) => {
                n.bend = Some(Bend::from_dots(a, b, dots));
                true
            }
            None => false,
        }
    }

    /// Gives a branch its automatic curve back. False if it has it already.
    pub fn unbend_branch(&mut self, id: NodeId) -> bool {
        self.nodes
            .get_mut(&id)
            .is_some_and(|n| n.bend.take().is_some())
    }

    /// Takes away every move and bend made by hand, keeping the order in which
    /// the branches are seen. False if there are none.
    pub fn clean_up(&mut self) -> bool {
        self.order_by_height();
        let mut changed = false;
        for n in self.nodes.values_mut() {
            changed |= n.dx != 0.0 || n.dy != 0.0 || n.bend.is_some();
            n.dx = 0.0;
            n.dy = 0.0;
            n.bend = None;
        }
        changed
    }

    /// Puts siblings of the same side in the order they have on the canvas,
    /// from top to bottom. Without moves by hand that is the order they have
    /// already. Folded branches, which have no place there, keep theirs.
    fn order_by_height(&mut self) {
        let rects = layout(self);
        let parents: Vec<NodeId> = self.nodes.keys().copied().collect();
        for parent in parents {
            let mut kids = self.nodes[&parent].children.clone();
            for side in [Side::Left, Side::Right] {
                // The places this side takes in the list stay the same.
                let slots: Vec<usize> = (0..kids.len())
                    .filter(|i| self.nodes[&kids[*i]].side == side && rects.contains_key(&kids[*i]))
                    .collect();
                let mut seen: Vec<NodeId> = slots.iter().map(|i| kids[*i]).collect();
                seen.sort_by(|a, b| rects[a].cy.total_cmp(&rects[b].cy));
                for (slot, kid) in slots.into_iter().zip(seen) {
                    kids[slot] = kid;
                }
            }
            if let Some(n) = self.nodes.get_mut(&parent) {
                n.children = kids;
            }
        }
    }

    // ---------- Copies ----------

    /// A branch as a map of its own, with the branch in the place of the
    /// central idea and only the links, pictures and formulas it uses.
    pub fn extract(&self, id: NodeId) -> Option<MindMap> {
        let mut out = self.clone();
        out.nodes.retain(|n, _| self.is_descendant(*n, id));
        out.nodes.get_mut(&id)?.parent = None;
        out.root = id;
        out.extra_roots.clear();
        out.free_images.clear();
        let nodes = &out.nodes;
        out.links
            .retain(|l| nodes.contains_key(&l.from) && nodes.contains_key(&l.to));
        out.prune_assets();
        out.prune_formulas();
        Some(out)
    }

    /// Adds a branch made by `extract`, maybe from another map, as the last
    /// child of `parent`, or as a new central idea. None if the parent does
    /// not exist or the branch is not a proper tree; the map may then be left
    /// half changed, so this belongs in `Document::edit`.
    pub fn paste_branch(&mut self, branch: &MindMap, parent: Option<NodeId>) -> Option<NodeId> {
        let Some(parent) = parent else {
            return self.paste_central(branch);
        };
        let home = self.nodes.get(&parent)?;
        let central = home.parent.is_none();
        let side = if central {
            self.lighter_side(parent)
        } else {
            home.side
        };
        let id = self.graft(branch, Some(parent))?;
        let home = self.nodes.get_mut(&parent)?;
        home.collapsed = false;
        home.children.push(id);
        let slot = home.children.len() - 1;
        self.turn(id, side);
        self.reset_offset(id);
        self.unbend_branch(id);
        // Same rule as a branch that changes parent.
        self.clear_colors(id);
        if central {
            let color = self.branch_color(slot);
            self.nodes.get_mut(&id)?.color = Some(color);
        }
        Some(id)
    }

    fn paste_central(&mut self, branch: &MindMap) -> Option<NodeId> {
        let id = self.graft(branch, None)?;
        self.reset_offset(id);
        self.unbend_branch(id);
        let color = self.central_color();
        let n = self.nodes.get_mut(&id)?;
        n.color = Some(color);
        n.label = None; // no branch reaches it now
        if n.shape == Shape::None && n.image.is_none() {
            n.shape = Shape::Marker;
        }
        // Main branches have a colour of their own. Children without one were
        // not main branches yet: they get a colour, and share the two sides.
        let kids = n.children.clone();
        let (mut left, mut right) = (0, 0);
        for (slot, kid) in kids.into_iter().enumerate() {
            let color = self.branch_color(slot);
            let k = self.nodes.get_mut(&kid)?;
            let mut side = k.side;
            if k.color.is_none() {
                k.color = Some(color);
                side = if right <= left {
                    Side::Right
                } else {
                    Side::Left
                };
                self.turn(kid, side);
            }
            match side {
                Side::Left => left += 1,
                Side::Right => right += 1,
            }
        }
        self.extra_roots.push(id);
        Some(id)
    }

    /// Copies a branch right after itself, with the same side and colours. The
    /// copy of a central idea is a new central idea.
    pub fn duplicate(&mut self, id: NodeId) -> Option<NodeId> {
        let branch = self.extract(id)?;
        let parent = self.nodes.get(&id)?.parent;
        let new = self.graft(&branch, parent)?;
        self.reset_offset(new);
        match parent {
            Some(p) => {
                let kids = &mut self.nodes.get_mut(&p)?.children;
                let at = kids.iter().position(|c| *c == id)? + 1;
                kids.insert(at, new);
            }
            None => self.extra_roots.push(new),
        }
        Some(new)
    }

    /// Copies the nodes of `branch` in this map under new ids, with their
    /// pictures, formulas and links. The caller hangs the result on `parent`.
    /// The branch may come from outside, so its structure is not trusted. Its
    /// colours go from the theme it was copied with to that of this map.
    fn graft(&mut self, branch: &MindMap, parent: Option<NodeId>) -> Option<NodeId> {
        let mut branch = branch.clone();
        branch.recolor(self.palette());
        let branch = &branch;
        let mut ids: BTreeMap<NodeId, NodeId> = BTreeMap::new();
        let mut stack = vec![(branch.root, None)];
        while let Some((old, above)) = stack.pop() {
            let n = branch.nodes.get(&old)?;
            if n.parent != above || ids.contains_key(&old) {
                return None;
            }
            ids.insert(old, self.next_id);
            self.next_id += 1;
            stack.extend(n.children.iter().rev().map(|c| (*c, Some(old))));
        }
        for (old, new) in &ids {
            let mut n = branch.nodes[old].clone();
            n.id = *new;
            n.parent = match n.parent {
                Some(p) => Some(ids[&p]),
                None => parent,
            };
            for c in &mut n.children {
                *c = ids[&*c];
            }
            n.image = n.image.take().and_then(|i| {
                let a = branch.assets.get(&i.asset)?;
                Some(NodeImage {
                    asset: self.add_asset(&a.mime, &a.data, a.w, a.h)?,
                    width: clamp_image_width(i.width),
                })
            });
            self.nodes.insert(*new, n);
        }
        let mut next_link = self.links.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        for l in &branch.links {
            if let (Some(from), Some(to)) = (ids.get(&l.from), ids.get(&l.to)) {
                self.links.push(Link {
                    id: next_link,
                    from: *from,
                    to: *to,
                    ..l.clone()
                });
                next_link += 1;
            }
        }
        for (key, drawing) in &branch.formulas {
            if !self.formulas.contains_key(key) {
                self.formulas.insert(key.clone(), drawing.clone());
            }
        }
        ids.get(&branch.root).copied()
    }
}

//! Commands that reorganise a map: arrow keys, order and side of branches,
//! copy, paste and duplicate, layout, shape and labels of the branches.
use crate::{id, is_base64, is_hex, num, text, Session, MAX_IMAGE_B64};
use mindmap_core::branch_label::{self, MAX_LABEL};
use mindmap_core::{BranchStyle, Direction, MapLayout, MindMap, Pt, Side};
use serde_json::{json, Value};

const UNREADABLE: &str = "the copied branch cannot be read";

/// One of the named values of an argument, for example a side.
pub(crate) fn choice<T: serde::de::DeserializeOwned>(args: &Value, key: &str) -> Result<T, String> {
    args.get(key)
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .ok_or_else(|| format!("missing or unknown '{key}'"))
}

/// Reads a branch from the clipboard. Anything can be there, and its values end
/// up in the page and in exports, so they are checked one by one. The structure
/// is checked when the branch is pasted.
fn read_branch(json: &str) -> Result<MindMap, String> {
    let map = mindmap_io::from_json(json).map_err(|_| UNREADABLE)?;
    let hex = |c: &Option<String>| c.as_deref().is_none_or(is_hex);
    let nodes = map.nodes.values().all(|n| {
        hex(&n.color)
            && hex(&n.background)
            && n.dx.is_finite()
            && n.dy.is_finite()
            && n.font_size.is_finite()
            && n.image.as_ref().is_none_or(|i| i.width.is_finite())
    });
    let links = map
        .links
        .iter()
        .all(|l| hex(&l.color) && l.bend.is_finite());
    let pictures = map
        .assets
        .values()
        .all(|a| a.data.len() <= MAX_IMAGE_B64 && is_base64(&a.data));
    if nodes && links && pictures {
        Ok(map)
    } else {
        Err(UNREADABLE.into())
    }
}

impl Session {
    /// Runs a command about branches. None if it is another kind of command.
    pub(crate) fn branch_command(&mut self, cmd: &str, a: &Value) -> Option<Result<Value, String>> {
        Some(match cmd {
            "neighbour" => self.neighbour(a),
            "reorder" => self.reorder(a),
            "set_side" => self.set_side(a),
            "copy_branch" => self.copy_branch(a),
            "paste_branch" => self.paste_branch(a),
            "duplicate" => self.duplicate(a),
            "set_layout" => self.set_layout(a),
            "set_branch_style" => self.set_branch_style(a),
            "bend_branch" => self.bend_branch(a),
            "unbend_branch" => self.unbend_branch(a),
            "set_label" => self.set_label(a),
            _ => return None,
        })
    }

    /// Where an arrow key leads: `{ "id": ... }`. Without a starting node it is
    /// the first central idea, and with nothing there it is null.
    fn neighbour(&self, a: &Value) -> Result<Value, String> {
        let to = match a.get("id").and_then(Value::as_u64) {
            Some(i) => self.doc.map.neighbour(i, choice(a, "direction")?),
            None => Some(self.doc.map.root),
        };
        Ok(json!({ "id": to }))
    }

    // At the end of the list, or on that side already, there is nothing to do:
    // no error, and no undo step.
    fn reorder(&mut self, a: &Value) -> Result<Value, String> {
        let i = self.known(a)?;
        let direction: Direction = choice(a, "direction")?;
        let up = match direction {
            Direction::Up => true,
            Direction::Down => false,
            _ => return Err("the order goes up or down".into()),
        };
        self.doc.edit(|m| m.reorder(i, up).then_some(()));
        Ok(self.state())
    }

    fn set_side(&mut self, a: &Value) -> Result<Value, String> {
        let i = self.known(a)?;
        let side: Side = choice(a, "side")?;
        self.doc.edit(|m| m.set_side(i, side).then_some(()));
        Ok(self.state())
    }

    /// `json` is for pasting here, `text` for other programs. With `cut`, it
    /// refuses a branch that could not be deleted afterwards.
    fn copy_branch(&self, a: &Value) -> Result<Value, String> {
        let i = id(a, "id")?;
        let cut = a.get("cut").and_then(Value::as_bool).unwrap_or(false);
        if cut && i == self.doc.map.root {
            return Err("the first central idea can be copied but not cut".into());
        }
        let branch = self.doc.map.extract(i).ok_or("no such node")?;
        Ok(json!({
            "json": mindmap_io::to_json(&branch),
            "text": mindmap_io::to_outline(&branch),
        }))
    }

    /// Without a `parent` the branch becomes a new central idea.
    fn paste_branch(&mut self, a: &Value) -> Result<Value, String> {
        let branch = read_branch(text(a, "json")?)?;
        let parent = match a.get("parent") {
            None | Some(Value::Null) => None,
            Some(_) => {
                let p = id(a, "parent")?;
                self.doc.map.get(p).ok_or("no such node")?;
                Some(p)
            }
        };
        let new = self.doc.edit(|m| m.paste_branch(&branch, parent));
        self.with_new(new.ok_or(UNREADABLE)?)
    }

    fn duplicate(&mut self, a: &Value) -> Result<Value, String> {
        let i = id(a, "id")?;
        let new = self.doc.edit(|m| m.duplicate(i)).ok_or("no such node")?;
        self.with_new(new)
    }

    fn set_layout(&mut self, a: &Value) -> Result<Value, String> {
        let layout: MapLayout = choice(a, "layout")?;
        self.doc.edit(|m| m.set_layout(layout).then_some(()));
        Ok(self.state())
    }

    /// The style holds for the branch and everything under it.
    fn set_branch_style(&mut self, a: &Value) -> Result<Value, String> {
        let i = self.known(a)?;
        let style: BranchStyle = choice(a, "style")?;
        self.doc
            .edit(|m| m.set_branch_style(i, style).then_some(()));
        Ok(self.state())
    }

    /// Moves `dot` 0 or 1 of the branch that reaches a node to (x, y).
    fn bend_branch(&mut self, a: &Value) -> Result<Value, String> {
        let (i, dot) = (id(a, "id")?, id(a, "dot")? as usize);
        let (x, y) = num(a, "x").zip(num(a, "y")).ok_or("missing 'x' or 'y'")?;
        self.doc
            .edit(|m| m.bend_branch(i, dot, Pt::new(x, y)).then_some(()))
            .ok_or("this branch cannot be bent")?;
        Ok(self.state())
    }

    fn unbend_branch(&mut self, a: &Value) -> Result<Value, String> {
        let i = self.known(a)?;
        self.doc.edit(|m| m.unbend_branch(i).then_some(()));
        Ok(self.state())
    }

    /// Gives the branch that reaches a node its label. Blanks are no label.
    fn set_label(&mut self, a: &Value) -> Result<Value, String> {
        let i = self.known(a)?;
        if self.doc.map.is_central(i) {
            return Err("no branch reaches a central idea".into());
        }
        let label = branch_label::clean(text(a, "text")?);
        if label.as_ref().is_some_and(|l| l.chars().count() > MAX_LABEL) {
            return Err(format!("a label has {MAX_LABEL} characters at most"));
        }
        self.doc.edit(|m| m.set_label(i, label).then_some(()));
        Ok(self.state())
    }

    pub(crate) fn known(&self, a: &Value) -> Result<u64, String> {
        let i = id(a, "id")?;
        self.doc.map.get(i).ok_or("no such node")?;
        Ok(i)
    }

    fn with_new(&self, new: u64) -> Result<Value, String> {
        let mut s = self.state();
        s["new_id"] = json!(new);
        Ok(s)
    }
}

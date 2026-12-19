//! Commands for the width of the text of a node, and of the branches.
use crate::{num, Session};
use mindmap_core::build_scene;
use mindmap_core::thickness::{MAX_THICKNESS, MIN_THICKNESS};
use serde_json::{json, Value};

impl Session {
    /// Runs a command about a width. None if it is another kind.
    pub(crate) fn width_command(&mut self, cmd: &str, a: &Value) -> Option<Result<Value, String>> {
        Some(match cmd {
            "set_text_width" => self.set_text_width(a),
            "preview_text_width" => self.preview_text_width(a),
            "set_thickness" => self.set_thickness(a),
            "preview_thickness" => self.preview_thickness(a),
            _ => return None,
        })
    }

    /// `{ id, width }`: the width as seen on the canvas, or null for the
    /// automatic one.
    fn width_of(&self, a: &Value) -> Result<(u64, Option<f32>), String> {
        let i = self.known(a)?;
        let width = match a.get("width") {
            None | Some(Value::Null) => None,
            Some(v) => Some(v.as_f64().ok_or("width must be a number")? as f32),
        };
        if self.doc.map.node_image_size(i).is_some() {
            return Err("the text under a picture is as wide as the picture".into());
        }
        Ok((i, width))
    }

    /// Chooses the width, in one step. The same width is no change.
    fn set_text_width(&mut self, a: &Value) -> Result<Value, String> {
        let (i, width) = self.width_of(a)?;
        self.doc.edit(|m| m.set_text_width(i, width).then_some(()));
        Ok(self.state())
    }

    /// The scene as it would be with that width, while the handle moves.
    /// Changes nothing.
    fn preview_text_width(&mut self, a: &Value) -> Result<Value, String> {
        let (i, width) = self.width_of(a)?;
        let map = &mut self.doc.map;
        let before = map.nodes[&i].wrap;
        map.set_text_width(i, width);
        let scene = build_scene(map);
        if let Some(n) = map.nodes.get_mut(&i) {
            n.wrap = before;
        }
        Ok(json!({ "preview": scene }))
    }

    pub(crate) fn thickness_json(&self) -> Value {
        json!({ "percent": self.doc.map.thickness, "least": MIN_THICKNESS, "most": MAX_THICKNESS })
    }

    /// `{ percent }`: how thick all the branches are, in one step. The same
    /// thickness is no change.
    fn set_thickness(&mut self, a: &Value) -> Result<Value, String> {
        let percent = num(a, "percent").ok_or("missing 'percent'")?;
        self.doc.edit(|m| m.set_thickness(percent).then_some(()));
        Ok(self.state())
    }

    /// The scene as it would be with that thickness, while the slider moves.
    /// Changes nothing.
    fn preview_thickness(&mut self, a: &Value) -> Result<Value, String> {
        let percent = num(a, "percent").ok_or("missing 'percent'")?;
        let map = &mut self.doc.map;
        let before = map.thickness;
        map.set_thickness(percent);
        let scene = build_scene(map);
        map.thickness = before;
        Ok(json!({ "preview": scene }))
    }
}

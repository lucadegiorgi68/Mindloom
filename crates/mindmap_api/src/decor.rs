//! Commands for what decorates a node or the whole map: fills, icons, themes
//! and shadows.
use crate::branches::choice;
use crate::Session;
use mindmap_core::icons::{self, Fill, NodeIcon, ICONS};
use mindmap_core::{theme, Shadows, Shape};
use serde_json::{json, Value};

impl Session {
    /// Runs a command about decorations. None if it is another kind.
    pub(crate) fn decor_command(&mut self, cmd: &str, a: &Value) -> Option<Result<Value, String>> {
        Some(match cmd {
            "icons" => Ok(catalogue()),
            "themes" => Ok(themes()),
            "set_theme" => self.set_theme(a),
            "set_shadows" => self.set_shadows(a),
            "set_fill" => self.set_fill(a),
            "set_icon" => self.set_icon(a),
            _ => return None,
        })
    }

    fn set_theme(&mut self, a: &Value) -> Result<Value, String> {
        let name = a.get("name").and_then(Value::as_str).ok_or("missing 'name'")?;
        theme::find(name).ok_or("no such theme")?;
        self.doc.edit(|m| m.set_theme(name));
        Ok(self.state())
    }

    fn set_shadows(&mut self, a: &Value) -> Result<Value, String> {
        let shadows: Shadows = choice(a, "shadows")?;
        self.doc.edit(|m| m.set_shadows(shadows).then_some(()));
        Ok(self.state())
    }

    fn set_fill(&mut self, a: &Value) -> Result<Value, String> {
        let i = self.known(a)?;
        let fill: Fill = choice(a, "fill")?;
        if self.doc.map.nodes[&i].shape == Shape::None {
            return Err("a node without a frame cannot be filled".into());
        }
        self.doc.edit(|m| m.set_fill(i, fill).then_some(()));
        Ok(self.state())
    }

    /// `name` chooses the icon, or takes it away if null; `place` and `size`
    /// change the one there is. What is missing stays as it is.
    fn set_icon(&mut self, a: &Value) -> Result<Value, String> {
        let i = self.known(a)?;
        if self.doc.map.node_image_size(i).is_some() {
            return Err("a node with a picture cannot have an icon".into());
        }
        let mut icon = self.doc.map.nodes[&i].icon.clone();
        match a.get("name") {
            None => {}
            Some(Value::Null) => icon = None,
            Some(v) => {
                let name = v.as_str().and_then(icons::find).ok_or("unknown icon")?.name;
                icon = Some(NodeIcon {
                    name: name.into(),
                    ..icon.unwrap_or_default()
                });
            }
        }
        if a.get("place").is_some() {
            icon.as_mut().ok_or("this node has no icon")?.place = choice(a, "place")?;
        }
        if a.get("size").is_some() {
            icon.as_mut().ok_or("this node has no icon")?.size = choice(a, "size")?;
        }
        self.doc.edit(|m| m.set_icon(i, icon).then_some(()));
        Ok(self.state())
    }
}

/// All the icons with their drawings, in groups, for the picker and the map.
fn catalogue() -> Value {
    let groups: Vec<Value> = ICONS
        .iter()
        .map(|g| {
            let icons: Vec<Value> = g
                .icons
                .iter()
                .map(|i| json!({ "name": i.name, "body": i.body() }))
                .collect();
            json!({ "name": g.name, "icons": icons })
        })
        .collect();
    json!({ "groups": groups })
}

/// What the panel shows of each theme. A null canvas is that of the mode.
fn themes() -> Value {
    let all = theme::THEMES.iter();
    all.map(|t| json!({ "name": t.name, "canvas": t.canvas, "colors": t.branches }))
        .collect()
}

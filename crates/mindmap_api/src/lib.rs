//! Command layer shared by the desktop shell and the dev server.
//! Every UI action is a named command with JSON arguments, so the shell
//! stays a thin wrapper and all behaviour is testable here.
mod branches;
mod decor;
mod files;
mod notes;
mod search;
mod width;
pub use mindmap_io::files::write_file;

use mindmap_core::canvas::is_hex;
use mindmap_core::content::{self, Formula, Segment};
use mindmap_core::rich::{self, Align, Line, ListKind, MAX_SIZE, MIN_SIZE};
use mindmap_core::{build_scene, Document, LinkArrow, LinkStyle, MindMap, Shape};
use serde_json::{json, Value};

pub struct Session {
    pub doc: Document,
    file: Option<files::CurrentFile>,
    files: Option<files::Files>,
}

fn id(args: &Value, key: &str) -> Result<u64, String> {
    args.get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("missing '{key}'"))
}

fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing '{key}'"))
}

/// Largest picture accepted, as base64 text (about 9 MB of image data).
const MAX_IMAGE_B64: usize = 12_000_000;

fn is_base64(s: &str) -> bool {
    s.len() & 3 == 0
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=')
}

fn num(args: &Value, key: &str) -> Option<f32> {
    args.get(key).and_then(Value::as_f64).map(|v| v as f32)
}

/// Renderings sent along with a command: `[{ tex, display, svg }]`.
fn renderings(args: &Value) -> Vec<(Formula, &str)> {
    let Some(list) = args.get("formulas").and_then(Value::as_array) else {
        return vec![];
    };
    list.iter()
        .filter_map(|f| {
            let formula = Formula {
                tex: f.get("tex")?.as_str()?.to_string(),
                display: f.get("display")?.as_bool()?,
            };
            Some((formula, f.get("svg")?.as_str()?))
        })
        .collect()
}

/// Keeps the renderings the labels are waiting for. One that is not a plain
/// drawing is refused, and its formula simply stays in the missing list.
fn store_renderings(map: &mut MindMap, list: &[(Formula, &str)]) {
    let missing = map.missing_formulas();
    for (formula, svg) in list.iter().filter(|(f, _)| missing.contains(f)) {
        map.add_formula(formula, svg);
    }
}

fn formula_json(f: &Formula) -> Value {
    json!({ "key": f.key(), "tex": f.tex, "display": f.display })
}

impl Session {
    pub fn new(title: &str) -> Self {
        Self {
            doc: Document::new(MindMap::new(title)),
            file: None,
            files: None,
        }
    }

    fn state(&self) -> Value {
        json!({
            "scene": build_scene(&self.doc.map),
            "can_undo": self.doc.can_undo(),
            "can_redo": self.doc.can_redo(),
            "modified": self.doc.is_modified(),
            "file": self.file_json(),
            // Whether maps are opened and saved here, or by the browser.
            "has_files": self.files.is_some(),
            "root": self.doc.map.root,
            "layout": self.doc.map.layout,
            // The name as saved, and the colours to choose from.
            "theme": {
                "name": self.doc.map.theme,
                "colors": self.doc.map.palette().branches,
            },
            "text_size": { "size": self.doc.map.text_size, "least": MIN_SIZE, "most": MAX_SIZE },
            "thickness": self.thickness_json(),
            "roots": self.doc.map.roots(),
            "missing_formulas": self.doc.map.missing_formulas().iter()
                .map(formula_json).collect::<Vec<_>>(),
            "title": self.doc.map.nodes[&self.doc.map.root].text,
            "nodes": self.doc.map.nodes.values().map(|n| json!({
                "id": n.id, "bold": n.bold, "italic": n.italic,
                "underline": n.underline, "strike": n.strike,
                "background": n.background, "fill": n.fill, "icon": n.icon,
                // The text with its formatting, for the editor.
                "lines": rich::lines(n),
                "font_size": n.font_size, "shape": n.shape,
                "branch_style": n.branch_style, "label": n.label,
                "font": mindmap_core::fonts::resolve(&n.font).name,
                "image_width": n.image.as_ref().map(|i| i.width),
            })).collect::<Vec<_>>(),
            "fonts": mindmap_core::fonts::FONTS.iter().map(|f| json!({
                "name": f.name, "stack": f.stack,
                "files": f.files.iter().map(|(w, file)| json!({"weight": w, "file": file})).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })
    }

    /// Runs one command. Editing commands return the new state; export
    /// commands return `{ "data": "..." }`.
    pub fn invoke(&mut self, cmd: &str, a: &Value) -> Result<Value, String> {
        if let Some(done) = self.file_command(cmd, a) {
            return done;
        }
        if let Some(done) = self.branch_command(cmd, a) {
            return done;
        }
        if let Some(done) = self.decor_command(cmd, a) {
            return done;
        }
        if let Some(done) = self.note_command(cmd, a) {
            return done;
        }
        if let Some(done) = self.search_command(cmd, a) {
            return done;
        }
        if let Some(done) = self.width_command(cmd, a) {
            return done;
        }
        match cmd {
            "state" => {}
            "add_child" => {
                let p = id(a, "parent")?;
                let new = self
                    .doc
                    .edit(|m| m.add_child(p, text(a, "text").unwrap_or("")))
                    .ok_or("cannot add child")?;
                let mut s = self.state();
                s["new_id"] = json!(new);
                return Ok(s);
            }
            "add_central_idea" => {
                let new = self
                    .doc
                    .edit(|m| Some(m.add_central_idea(text(a, "text").unwrap_or("Central idea"))))
                    .ok_or("cannot add a central idea")?;
                let mut s = self.state();
                s["new_id"] = json!(new);
                return Ok(s);
            }
            "add_sibling" => {
                let i = id(a, "id")?;
                let new = self
                    .doc
                    .edit(|m| m.add_sibling(i, text(a, "text").unwrap_or("")))
                    .ok_or("the central idea has no siblings")?;
                let mut s = self.state();
                s["new_id"] = json!(new);
                return Ok(s);
            }
            "set_text" => {
                let i = id(a, "id")?;
                // Either `lines`, with their formatting, or a plain `text`.
                let lines: Option<Vec<Line>> = match a.get("lines") {
                    Some(v) => {
                        Some(serde_json::from_value(v.clone()).map_err(|_| "unreadable 'lines'")?)
                    }
                    None => None,
                };
                let plain = if lines.is_none() {
                    text(a, "text")?
                } else {
                    ""
                };
                // Text and renderings go in together: one step of undo.
                let list = renderings(a);
                self.doc
                    .edit(|m| {
                        match &lines {
                            Some(l) => m.set_rich_text(i, l),
                            None => m.set_text(i, plain),
                        }
                        .then(|| store_renderings(m, &list))
                    })
                    .ok_or("no such node")?;
            }
            "parse_text" => {
                // How a label splits in lines of text and formulas, for the
                // preview. Changes nothing.
                let lines: Vec<Vec<Value>> = content::parse(text(a, "text")?)
                    .iter()
                    .map(|line| {
                        line.iter()
                            .map(|s| match s {
                                Segment::Text(t) => json!({ "text": t }),
                                Segment::Formula(f) => formula_json(f),
                            })
                            .collect()
                    })
                    .collect();
                return Ok(json!({ "lines": lines }));
            }
            "store_formulas" => {
                // Renderings are a cache, not an edit by the user: no undo
                // step, and whatever could be redone still can.
                store_renderings(&mut self.doc.map, &renderings(a));
            }
            "get_formulas" => {
                let keys = a.get("keys").and_then(Value::as_array);
                let found: serde_json::Map<String, Value> = keys
                    .ok_or("missing 'keys'")?
                    .iter()
                    .filter_map(|k| {
                        let key = k.as_str()?;
                        let f = self.doc.map.formulas.get(key)?;
                        Some((key.to_string(), json!(&*f.body)))
                    })
                    .collect();
                return Ok(json!({ "formulas": found }));
            }
            "delete" => {
                let i = id(a, "id")?;
                self.doc
                    .edit(|m| m.delete(i).then_some(()))
                    .ok_or("cannot delete this node")?;
            }
            "reparent" => {
                let (i, p) = (id(a, "id")?, id(a, "parent")?);
                self.doc
                    .edit(|m| m.reparent(i, p).then_some(()))
                    .ok_or("cannot move there")?;
            }
            "move_node" => {
                let i = id(a, "id")?;
                let dx = a.get("dx").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                let dy = a.get("dy").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                self.doc
                    .edit(|m| m.move_node(i, dx, dy).then_some(()))
                    .ok_or("no such node")?;
            }
            "set_color" => {
                let (i, c) = (id(a, "id")?, text(a, "color")?.to_string());
                if !(c.len() == 7
                    && c.starts_with('#')
                    && c[1..].chars().all(|h| h.is_ascii_hexdigit()))
                {
                    return Err("colour must look like #rrggbb".into());
                }
                self.doc
                    .edit(|m| {
                        m.nodes.get_mut(&i)?.color = Some(c);
                        Some(())
                    })
                    .ok_or("no such node")?;
            }
            "set_background" => {
                // `color` is null, or missing, for no background.
                let i = id(a, "id")?;
                let color = match a.get("color") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(c)) if is_hex(c) => Some(c.clone()),
                    Some(_) => return Err("colour must look like #rrggbb".into()),
                };
                self.doc
                    .edit(|m| {
                        m.nodes.get_mut(&i)?.background = color;
                        Some(())
                    })
                    .ok_or("no such node")?;
            }
            "set_shape" => {
                let i = id(a, "id")?;
                let shape: Shape =
                    serde_json::from_value(a.get("shape").cloned().unwrap_or(Value::Null))
                        .map_err(|_| "unknown shape")?;
                self.doc
                    .edit(|m| {
                        m.nodes.get_mut(&i)?.shape = shape;
                        Some(())
                    })
                    .ok_or("no such node")?;
            }
            "set_format" => {
                let i = id(a, "id")?;
                let font = a.get("font").and_then(Value::as_str);
                if let Some(f) = font {
                    if mindmap_core::fonts::find(f).is_none() {
                        return Err(format!("unknown font '{f}'"));
                    }
                }
                let list: Option<ListKind> = match a.get("list") {
                    Some(v) => {
                        Some(serde_json::from_value(v.clone()).map_err(|_| "unknown list kind")?)
                    }
                    None => None,
                };
                let align: Option<Align> = match a.get("align") {
                    Some(v) => {
                        Some(serde_json::from_value(v.clone()).map_err(|_| "unknown alignment")?)
                    }
                    None => None,
                };
                let flag = |key: &str| a.get(key).and_then(Value::as_bool);
                self.doc
                    .edit(|m| {
                        let n = m.nodes.get_mut(&i)?;
                        rich::set_marks(
                            n,
                            flag("bold"),
                            flag("italic"),
                            flag("underline"),
                            flag("strike"),
                        );
                        if let Some(l) = list {
                            rich::set_list(n, l);
                        }
                        if let Some(f) = font {
                            rich::set_font(n, f);
                        }
                        if let Some(f) = num(a, "font_size") {
                            rich::set_size(n, f);
                        }
                        if let Some(al) = align {
                            rich::set_align(n, al);
                        }
                        Some(())
                    })
                    .ok_or("no such node")?;
            }
            "add_link" => {
                let (f, t) = (id(a, "from")?, id(a, "to")?);
                let new = self
                    .doc
                    .edit(|m| m.add_link(f, t))
                    .ok_or("cannot link these nodes (same node, or already linked that way)")?;
                let mut st = self.state();
                st["new_link"] = json!(new);
                return Ok(st);
            }
            "delete_link" => {
                let i = id(a, "id")?;
                self.doc
                    .edit(|m| m.delete_link(i).then_some(()))
                    .ok_or("no such link")?;
            }
            "set_link" => {
                let i = id(a, "id")?;
                let style: Option<LinkStyle> = match a.get("style") {
                    Some(v) => {
                        Some(serde_json::from_value(v.clone()).map_err(|_| "unknown link style")?)
                    }
                    None => None,
                };
                let arrow: Option<LinkArrow> = match a.get("arrow") {
                    Some(v) => {
                        Some(serde_json::from_value(v.clone()).map_err(|_| "unknown arrow")?)
                    }
                    None => None,
                };
                let color = match a.get("color").and_then(Value::as_str) {
                    Some(c) if is_hex(c) => Some(c.to_string()),
                    Some(_) => return Err("colour must look like #rrggbb".into()),
                    None => None,
                };
                let bend = a.get("bend").and_then(Value::as_f64).map(|b| b as f32);
                let ends = match (a.get("from"), a.get("to")) {
                    (None, None) => None,
                    _ => Some((id(a, "from")?, id(a, "to")?)),
                };
                if let Some((f, t)) = ends {
                    self.doc
                        .edit(|m| m.reconnect_link(i, f, t).then_some(()))
                        .ok_or(
                            "cannot move the link there (same node, or already linked that way)",
                        )?;
                }
                if let Some(b) = bend {
                    self.doc
                        .edit(|m| m.set_link_bend(i, b).then_some(()))
                        .ok_or("no such link")?;
                }
                if style.is_none() && arrow.is_none() && color.is_none() {
                    return Ok(self.state());
                }
                self.doc
                    .edit(|m| {
                        let l = m.links.iter_mut().find(|l| l.id == i)?;
                        if let Some(s) = style {
                            l.style = s;
                        }
                        if let Some(r) = arrow {
                            l.arrow = r;
                        }
                        if let Some(c) = color {
                            l.color = Some(c);
                        }
                        Some(())
                    })
                    .ok_or("no such link")?;
            }
            "add_image" => {
                // mode "node": new child of `parent` showing the picture.
                // mode "attach": give existing node `id` the picture.
                // mode "free": place it on the canvas at (x, y).
                let mime = text(a, "mime")?.to_string();
                let data = text(a, "data")?.to_string();
                if data.len() > MAX_IMAGE_B64 {
                    return Err("image is too large (limit about 9 MB)".into());
                }
                if !is_base64(&data) {
                    return Err("image data is not valid base64".into());
                }
                let pw = a.get("pixel_width").and_then(Value::as_u64).unwrap_or(0) as u32;
                let ph = a.get("pixel_height").and_then(Value::as_u64).unwrap_or(0) as u32;
                let width = num(a, "width");
                let mode = text(a, "mode")?.to_string();
                let (px, py) = (num(a, "x").unwrap_or(0.0), num(a, "y").unwrap_or(0.0));
                let target = a
                    .get("id")
                    .or_else(|| a.get("parent"))
                    .and_then(Value::as_u64);
                let new = self
                    .doc
                    .edit(|m| {
                        let asset = m.add_asset(&mime, &data, pw, ph)?;
                        match mode.as_str() {
                            "node" => m
                                .add_image_child(target.unwrap_or(m.root), asset, width)
                                .map(|n| ("new_id", n)),
                            "attach" => m
                                .set_node_image(target?, asset, width)
                                .then(|| ("new_id", target.unwrap())),
                            "free" => m
                                .add_free_image(asset, px, py, width)
                                .map(|f| ("new_free", f)),
                            _ => None,
                        }
                    })
                    .ok_or("cannot add this image (unknown format, empty, or no such node)")?;
                let mut st = self.state();
                st[new.0] = json!(new.1);
                return Ok(st);
            }
            "remove_node_image" => {
                let i = id(a, "id")?;
                self.doc
                    .edit(|m| m.remove_node_image(i).then_some(()))
                    .ok_or("this node has no image")?;
            }
            "set_image_width" => {
                let i = id(a, "id")?;
                let w = num(a, "width").ok_or("missing 'width'")?;
                let centre = num(a, "x").zip(num(a, "y"));
                let free = match a.get("kind").and_then(Value::as_str) {
                    Some("free") => true,
                    Some("node") => false,
                    _ => return Err("kind must be 'node' or 'free'".into()),
                };
                self.doc
                    .edit(|m| {
                        if free {
                            m.set_free_image_width(i, w, centre)
                        } else {
                            m.set_node_image_width(i, w)
                        }
                        .then_some(())
                    })
                    .ok_or("no such image")?;
            }
            "move_free_image" => {
                let i = id(a, "id")?;
                let (dx, dy) = (num(a, "dx").unwrap_or(0.0), num(a, "dy").unwrap_or(0.0));
                self.doc
                    .edit(|m| m.move_free_image(i, dx, dy).then_some(()))
                    .ok_or("no such image")?;
            }
            "delete_free_image" => {
                let i = id(a, "id")?;
                self.doc
                    .edit(|m| m.delete_free_image(i).then_some(()))
                    .ok_or("no such image")?;
            }
            "get_asset" => {
                let i = id(a, "id")?;
                let asset = self.doc.map.assets.get(&i).ok_or("no such asset")?;
                return Ok(json!({ "mime": asset.mime, "data": &*asset.data }));
            }
            "toggle_collapse" => {
                let i = id(a, "id")?;
                self.doc
                    .edit(|m| {
                        let n = m.nodes.get_mut(&i)?;
                        if n.children.is_empty() {
                            return None;
                        }
                        n.collapsed = !n.collapsed;
                        Some(())
                    })
                    .ok_or("nothing to collapse")?;
            }
            "clean_up" => {
                // Drop everything done by hand, back to the automatic layout.
                self.doc.edit(|m| m.clean_up().then_some(()));
            }
            "set_text_size" => {
                let size = num(a, "size").ok_or("missing 'size'")?;
                self.doc.edit(|m| m.set_text_size(size).then_some(()));
            }
            "set_dark" => {
                let on = a.get("on").and_then(Value::as_bool).unwrap_or(false);
                self.doc.edit(|m| {
                    m.dark_mode = on;
                    Some(())
                });
            }
            "set_canvas" => {
                // What is missing stays as it is; a null `color` is that of the mode.
                let color = match a.get("color") {
                    None => self.doc.map.canvas.clone(),
                    Some(Value::Null) => None,
                    Some(Value::String(c)) if is_hex(c) => Some(c.clone()),
                    Some(_) => return Err("colour must look like #rrggbb".into()),
                };
                let pattern = match a.get("pattern") {
                    None => self.doc.map.pattern,
                    Some(_) => branches::choice(a, "pattern")?,
                };
                self.doc
                    .edit(|m| m.set_canvas(color, pattern).then_some(()));
            }
            "undo" => {
                self.doc.undo();
            }
            "redo" => {
                self.doc.redo();
            }
            "new" => {
                let map = MindMap::new(text(a, "title").unwrap_or("Central idea"));
                self.replace_map(Document::new(map), None);
            }
            "load_json" => {
                let map = mindmap_io::from_json(text(a, "json")?)?;
                self.replace_map(Document::new(map), None);
            }
            "import_opml" => {
                let map = mindmap_io::from_opml(text(a, "xml")?)?;
                self.replace_map(Document::new_unsaved(map), None);
            }
            "save_json" => {
                // Nothing is saved until the caller has written the data, and
                // says so with `mark_saved` and this revision.
                return Ok(json!({
                    "data": mindmap_io::to_json(&self.doc.map),
                    "revision": self.doc.revision(),
                }));
            }
            "mark_saved" => self.doc.mark_saved(id(a, "revision")?),
            "export" => {
                let data = match text(a, "format")? {
                    "svg" => mindmap_io::to_svg(&self.doc.map),
                    "markdown" => mindmap_io::to_markdown(&self.doc.map),
                    "opml" => mindmap_io::to_opml(&self.doc.map),
                    other => return Err(format!("unknown export format '{other}'")),
                };
                return Ok(json!({ "data": data }));
            }
            other => return Err(format!("unknown command '{other}'")),
        }
        Ok(self.state())
    }
}

//! Commands on the user's files. They work only in a session made with
//! `with_files`: the dev server has none, so a web page can never reach them.
use crate::{id, text, Session};
use mindmap_core::rich::Line;
use mindmap_core::{branch_label, Document, MindMap};
use mindmap_io::files::{self, Store};
use serde_json::{json, Value};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The file the map came from, as it was when last read or written.
pub(crate) struct CurrentFile {
    path: PathBuf,
    print: Option<u64>,
}

/// What is still being typed: the text of a node, its note, the label of its
/// branch.
#[derive(Default)]
struct Typed {
    lines: Option<(u64, Vec<Line>)>,
    note: Option<(u64, String)>,
    label: Option<(u64, String)>,
}

pub(crate) struct Files {
    store: Store,
    /// What the recovery copy holds: a revision, and the text being typed.
    copied: Option<(u64, Option<String>)>,
}

impl Session {
    /// A session that can open and save files. `dir` is the app's own data
    /// folder, for recovery copies and the list of recent files.
    pub fn with_files(title: &str, dir: PathBuf) -> Self {
        let mut s = Self::new(title);
        s.files = Some(Files {
            store: Store::new(dir),
            copied: None,
        });
        s
    }

    pub(crate) fn file_json(&self) -> Value {
        match &self.file {
            Some(f) => json!({ "path": f.path, "name": files::file_name(&f.path) }),
            None => Value::Null,
        }
    }

    /// Puts another map in place of the current one, whose recovery copy is
    /// no longer needed.
    pub(crate) fn replace_map(&mut self, doc: Document, file: Option<CurrentFile>) {
        self.doc = doc;
        self.file = file;
        self.drop_copy();
    }

    fn drop_copy(&mut self) {
        if let Some(f) = &mut self.files {
            f.store.drop_copy();
            f.copied = None;
        }
    }

    /// Brings the recovery copy up to date. What is still being typed goes in
    /// the copy, not in the map.
    fn update_copy(&mut self, typed: Typed) -> Result<(), String> {
        let Some(f) = &mut self.files else {
            return Ok(());
        };
        let typing = typed.lines.is_some() || typed.note.is_some() || typed.label.is_some();
        if !typing && !self.doc.is_modified() {
            self.drop_copy();
            return Ok(());
        }
        let typed_key = typing.then(|| json!([typed.lines, typed.note, typed.label]).to_string());
        let key = (self.doc.revision(), typed_key);
        if f.copied.as_ref() == Some(&key) {
            return Ok(());
        }
        let with_text: Option<MindMap> = typing.then(|| {
            let mut map = self.doc.map.clone();
            if let Some((node, lines)) = &typed.lines {
                map.set_rich_text(*node, lines);
            }
            if let Some((node, note)) = &typed.note {
                map.set_note(*node, mindmap_core::notes::note(note));
            }
            if let Some((node, label)) = &typed.label {
                map.set_label(*node, branch_label::from_file(label));
            }
            map
        });
        let file = self.file.as_ref();
        f.store.write_copy(
            with_text.as_ref().unwrap_or(&self.doc.map),
            file.map(|c| c.path.as_path()),
            file.and_then(|c| c.print),
        )?;
        f.copied = Some(key);
        Ok(())
    }

    /// Runs a file command. `None` means it is not one.
    pub(crate) fn file_command(&mut self, cmd: &str, a: &Value) -> Option<Result<Value, String>> {
        const COMMANDS: [&str; 9] = [
            "open_file",
            "save_file",
            "update_recovery",
            "drop_recovery",
            "list_recovery",
            "recover",
            "discard_recovery",
            "recent_files",
            "clear_recent",
        ];
        if !COMMANDS.contains(&cmd) {
            return None;
        }
        Some(self.run_file_command(cmd, a))
    }

    fn run_file_command(&mut self, cmd: &str, a: &Value) -> Result<Value, String> {
        let files = self.files.as_mut().ok_or("files are not available here")?;
        match cmd {
            "open_file" => {
                let path = PathBuf::from(text(a, "path")?);
                let bytes = match std::fs::read(&path) {
                    Ok(b) => b,
                    Err(e) if e.kind() == ErrorKind::NotFound => {
                        files.store.remove_recent(&path);
                        return Err(format!("{} no longer exists", files::file_name(&path)));
                    }
                    Err(e) => return Err(format!("could not read {}: {e}", path.display())),
                };
                let print = Some(files::fingerprint(&bytes));
                let data = String::from_utf8(bytes).map_err(|_| "not a Mindloom file")?;
                let map = mindmap_io::from_json(&data)?;
                files.store.add_recent(&path);
                self.replace_map(Document::new(map), Some(CurrentFile { path, print }));
            }
            "save_file" => return self.save_file(a),
            "update_recovery" => {
                let lines = match a.get("lines") {
                    Some(v) => Some((
                        id(a, "id")?,
                        serde_json::from_value(v.clone()).map_err(|_| "unreadable 'lines'")?,
                    )),
                    None => None,
                };
                let other = |key: &str| match a.get(key) {
                    Some(n) => Ok(Some((id(n, "id")?, text(n, "text")?.to_string()))),
                    None => Ok::<_, String>(None),
                };
                let (note, label) = (other("note")?, other("label")?);
                self.update_copy(Typed { lines, note, label })?;
                return Ok(json!({}));
            }
            "drop_recovery" => {
                self.drop_copy();
                return Ok(json!({}));
            }
            "list_recovery" => {
                let copies: Vec<Value> = files
                    .store
                    .orphans()
                    .into_iter()
                    .map(|c| json!({ "id": c.id, "name": c.name, "time": c.time }))
                    .collect();
                return Ok(json!({ "copies": copies }));
            }
            "recover" => {
                let copy = text(a, "copy")?;
                let r = files.store.recover(copy)?;
                let print = r.print;
                let file = r.file.map(|path| CurrentFile { path, print });
                self.replace_map(Document::new_unsaved(r.map), file);
                // The old copy goes only once this run has its own.
                if self.update_copy(Typed::default()).is_ok() {
                    if let Some(f) = &mut self.files {
                        let _ = f.store.discard(copy);
                    }
                }
            }
            "discard_recovery" => {
                files.store.discard(text(a, "copy")?)?;
                return Ok(json!({}));
            }
            "recent_files" => {}
            "clear_recent" => files.store.clear_recent(),
            _ => return Err(format!("unknown command '{cmd}'")),
        }
        if cmd.ends_with("recent") || cmd.starts_with("recent") {
            return Ok(self.recent_json());
        }
        Ok(self.state())
    }

    fn recent_json(&self) -> Value {
        let list = self.files.as_ref().map(|f| f.store.recent());
        let list: Vec<Value> = list
            .unwrap_or_default()
            .iter()
            .map(|p| {
                let folder = p.parent().unwrap_or(Path::new(""));
                json!({ "path": p, "name": files::file_name(p), "folder": folder })
            })
            .collect();
        json!({ "files": list })
    }

    /// Saves to `path`, which becomes the current file, or to the current one.
    /// If that was changed by something else, nothing is written and the answer
    /// is `{ "conflict": true }`, unless `overwrite` is set.
    fn save_file(&mut self, a: &Value) -> Result<Value, String> {
        let chosen = a.get("path").and_then(Value::as_str).map(PathBuf::from);
        let overwrite = a.get("overwrite").and_then(Value::as_bool) == Some(true);
        let path = match (chosen, &self.file) {
            // The user has just picked it, and agreed to replace what is there.
            (Some(path), _) => path,
            (None, Some(f)) => {
                if !overwrite {
                    match std::fs::read(&f.path) {
                        Ok(b) if Some(files::fingerprint(&b)) != f.print => {
                            return Ok(json!({ "conflict": true }));
                        }
                        Err(e) if e.kind() != ErrorKind::NotFound => {
                            return Err(format!("could not read {}: {e}", f.path.display()));
                        }
                        _ => {}
                    }
                }
                f.path.clone()
            }
            (None, None) => return Err("this map has no file yet".into()),
        };
        let data = mindmap_io::to_json(&self.doc.map);
        files::write_file(&path, &data)?;
        self.doc.mark_saved(self.doc.revision());
        self.drop_copy();
        if let Some(f) = &self.files {
            f.store.add_recent(&path);
        }
        self.file = Some(CurrentFile {
            path,
            print: Some(files::fingerprint(data.as_bytes())),
        });
        Ok(self.state())
    }
}

//! Commands for the notes and the web addresses of the nodes.
use crate::{id, text, Session};
use mindmap_core::notes;
use serde_json::{json, Value};

impl Session {
    /// Runs a command about notes and addresses. None if it is another kind.
    pub(crate) fn note_command(&mut self, cmd: &str, a: &Value) -> Option<Result<Value, String>> {
        Some(match cmd {
            "set_note" => self.set_note(a),
            "set_web" => self.set_web(a),
            "web_address" => self.web_address(a),
            _ => return None,
        })
    }

    fn set_note(&mut self, a: &Value) -> Result<Value, String> {
        let i = self.known(a)?;
        let note = notes::note(text(a, "text")?);
        if note.as_ref().is_some_and(|n| n.chars().count() > notes::MAX_NOTE) {
            return Err(format!("a note has {} characters at most", notes::MAX_NOTE));
        }
        self.doc.edit(|m| m.set_note(i, note).then_some(()));
        Ok(self.state())
    }

    /// `address` is null, or blank, for no address.
    fn set_web(&mut self, a: &Value) -> Result<Value, String> {
        let i = self.known(a)?;
        let typed = match a.get("address") {
            Some(Value::Null) => "",
            _ => text(a, "address")?.trim(),
        };
        let web = match typed {
            "" => None,
            t => Some(notes::address(t).ok_or("this is not a web or mail address")?),
        };
        self.doc.edit(|m| m.set_web(i, web).then_some(()));
        Ok(self.state())
    }

    /// The address of a node, to open it now. Files come from anywhere, so its
    /// kind is checked here, every time.
    fn web_address(&self, a: &Value) -> Result<Value, String> {
        let node = self.doc.map.get(id(a, "id")?).ok_or("no such node")?;
        let web = node.web.as_deref().ok_or("this node has no address")?;
        if !notes::can_open(web) {
            return Err("only web and mail addresses can be opened".into());
        }
        Ok(json!({ "address": web }))
    }
}

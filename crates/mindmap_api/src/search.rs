//! Commands of the search: finding words, and opening the way to a result.
use crate::{id, text, Session};
use mindmap_core::search::MAX_QUERY;
use serde_json::{json, Value};

impl Session {
    /// Runs a command of the search. None if it is another kind.
    pub(crate) fn search_command(&mut self, cmd: &str, a: &Value) -> Option<Result<Value, String>> {
        Some(match cmd {
            "search" => self.search(a),
            "reveal" => self.reveal(a),
            _ => return None,
        })
    }

    /// `{ words, from }`: the results, and the one to start from, which is the
    /// node `from` or the next one after it.
    fn search(&self, a: &Value) -> Result<Value, String> {
        let words = text(a, "words")?;
        if words.chars().count() > MAX_QUERY {
            return Err(format!("a search has {MAX_QUERY} characters at most"));
        }
        let map = &self.doc.map;
        let found = map.search(words);
        let start = map.first_from(&found, id(a, "from").ok());
        Ok(json!({ "found": found, "start": start }))
    }

    /// Opens the folds above a node, in one step. Nothing to open is no change.
    fn reveal(&mut self, a: &Value) -> Result<Value, String> {
        let i = self.known(a)?;
        self.doc.edit(|m| m.reveal(i).then_some(()));
        Ok(self.state())
    }
}

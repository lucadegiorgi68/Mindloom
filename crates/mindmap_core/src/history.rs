use crate::model::MindMap;

/// A map plus snapshot based undo and redo. Maps are small, so cloning
/// per edit is simple and robust.
///
/// Every state of the map has a revision number, which undo and redo bring
/// back with it. Comparing it with the saved one tells if there are unsaved
/// changes.
pub struct Document {
    pub map: MindMap,
    undo: Vec<(u64, MindMap)>,
    redo: Vec<(u64, MindMap)>,
    revision: u64,
    last_revision: u64,
    saved: Option<u64>,
}

impl Document {
    /// A map with nothing to save: just created, or just opened.
    pub fn new(map: MindMap) -> Self {
        Self {
            map,
            undo: vec![],
            redo: vec![],
            revision: 0,
            last_revision: 0,
            saved: Some(0),
        }
    }

    /// A map that exists nowhere else yet, for example an imported outline.
    pub fn new_unsaved(map: MindMap) -> Self {
        Self {
            saved: None,
            ..Self::new(map)
        }
    }

    /// Identifies the current state of the map.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Records that the state with this revision was saved. It is the revision
    /// that was written, which may no longer be the current one.
    pub fn mark_saved(&mut self, revision: u64) {
        self.saved = Some(revision);
    }

    pub fn is_modified(&self) -> bool {
        self.saved != Some(self.revision)
    }

    /// Runs an edit. The snapshot is kept only if the edit reports a change.
    pub fn edit<R>(&mut self, f: impl FnOnce(&mut MindMap) -> Option<R>) -> Option<R> {
        let before = self.map.clone();
        let out = f(&mut self.map);
        if out.is_some() {
            self.undo.push((self.revision, before));
            self.last_revision += 1;
            self.revision = self.last_revision;
            self.redo.clear();
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
        } else {
            self.map = before;
        }
        out
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some((revision, prev)) => {
                let map = std::mem::replace(&mut self.map, prev);
                self.redo.push((self.revision, map));
                self.revision = revision;
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some((revision, next)) => {
                let map = std::mem::replace(&mut self.map, next);
                self.undo.push((self.revision, map));
                self.revision = revision;
                true
            }
            None => false,
        }
    }
}

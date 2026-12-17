//! What a node carries besides its drawing: a note, and a web address.
use crate::model::{MindMap, Node, NodeId};

/// Longest note and address that can be given, in characters.
pub const MAX_NOTE: usize = 20_000;
pub const MAX_ADDRESS: usize = 2_000;

/// How every address that can be opened starts.
const STARTS: [&str; 3] = ["https://", "http://", "mailto:"];

/// The note a typed text makes. None if there is nothing but blanks.
pub fn note(typed: &str) -> Option<String> {
    let text = typed.replace("\r\n", "\n").replace('\r', "\n");
    (!text.trim().is_empty()).then_some(text)
}

/// The address a typed text stands for, with its beginning. None if it is not
/// a web or mail address.
pub fn address(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let odd = |c: char| c.is_whitespace() || c.is_control() || "\"<>\\`".contains(c);
    if typed.chars().count() > MAX_ADDRESS || typed.contains(odd) {
        return None;
    }
    let lower = typed.to_ascii_lowercase();
    if let Some(start) = STARTS.iter().find(|s| lower.starts_with(**s)) {
        let rest = &typed[start.len()..];
        let real = !rest.is_empty() && !rest.starts_with(['/', '?', '#', ':']);
        return real.then(|| typed.to_string());
    }
    // Without a beginning it must look like a site, maybe with a port: a colon
    // followed by anything else is another kind of address.
    let site = typed.split(['/', '?', '#']).next().unwrap_or("");
    let (name, port) = site.split_once(':').unwrap_or((site, "0"));
    let named = name == "localhost" || (name.contains('.') && !name.starts_with('.'));
    if !named || port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if typed.contains('@') && site == typed {
        return Some(format!("mailto:{typed}"));
    }
    let full = format!("https://{typed}");
    (full.chars().count() <= MAX_ADDRESS).then_some(full)
}

/// Whether an address, maybe from a file, is of a kind that can be opened.
pub fn can_open(address: &str) -> bool {
    self::address(address).as_deref() == Some(address)
}

impl Node {
    /// How many signs the node shows.
    pub(crate) fn signs(&self) -> usize {
        usize::from(self.note.is_some()) + usize::from(self.web.is_some())
    }
}

impl MindMap {
    /// Gives a node a note, or takes it away. False if nothing changes.
    pub fn set_note(&mut self, id: NodeId, text: Option<String>) -> bool {
        match self.nodes.get_mut(&id) {
            Some(n) if n.note != text => {
                n.note = text;
                true
            }
            _ => false,
        }
    }

    /// Gives a node a web address, or takes it away. False if nothing changes.
    pub fn set_web(&mut self, id: NodeId, address: Option<String>) -> bool {
        match self.nodes.get_mut(&id) {
            Some(n) if n.web != address => {
                n.web = address;
                true
            }
            _ => false,
        }
    }
}

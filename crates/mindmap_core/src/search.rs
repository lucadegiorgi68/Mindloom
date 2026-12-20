//! Finding words in a map: in the texts, the notes, the addresses and
//! the labels of the branches.
use crate::model::{MindMap, NodeId};
use serde::Serialize;

/// Longest text that can be searched for, in characters.
pub const MAX_QUERY: usize = 1_000;

/// Letters with an accent, and the letter they are compared as.
const PLAIN: [(&str, char); 19] = [
    ("àáâãäåāăąǎ", 'a'),
    ("çćĉċč", 'c'),
    ("ďđ", 'd'),
    ("èéêëēĕėęě", 'e'),
    ("ĝğġģ", 'g'),
    ("ĥħ", 'h'),
    ("ìíîïĩīĭįıǐ", 'i'),
    ("ĵ", 'j'),
    ("ķ", 'k'),
    ("ĺļľŀł", 'l'),
    ("ñńņňŉ", 'n'),
    ("òóôõöøōŏőǒ", 'o'),
    ("ŕŗř", 'r'),
    ("śŝşšș", 's'),
    ("ţťŧț", 't'),
    ("ùúûüũūŭůűųǔ", 'u'),
    ("ŵ", 'w'),
    ("ýÿŷ", 'y'),
    ("źżž", 'z'),
];

/// Accents written as a mark after their letter.
fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

fn plain(c: char) -> char {
    PLAIN
        .iter()
        .find(|(accented, _)| accented.contains(c))
        .map_or(c, |(_, base)| *base)
}

/// A text as it is compared: small letters without accents, and blanks as
/// one space. With, for each of its letters, the place in the text it comes
/// from, counted in characters.
fn folded(text: &str) -> (Vec<char>, Vec<usize>) {
    let (mut out, mut from) = (vec![], vec![]);
    let mut blank = false;
    for (i, c) in text.chars().enumerate() {
        if c.is_whitespace() {
            if !blank {
                out.push(' ');
                from.push(i);
            }
            blank = true;
            continue;
        }
        blank = false;
        for small in c.to_lowercase().filter(|s| !is_mark(*s)) {
            out.push(plain(small));
            from.push(i);
        }
    }
    (out, from)
}

/// Where the words are found in a text, as ranges of characters, the first
/// first. Nothing for words of only blanks.
pub fn matches(text: &str, words: &str) -> Vec<(usize, usize)> {
    let (q, _) = folded(words);
    if q.iter().all(|c| *c == ' ') || q.len() > MAX_QUERY {
        return vec![];
    }
    let (t, from) = folded(text);
    let mut found = vec![];
    let mut k = 0;
    while k + q.len() <= t.len() {
        if t[k..k + q.len()] == q[..] {
            found.push((from[k], from[k + q.len() - 1] + 1));
            k += q.len();
        } else {
            k += 1;
        }
    }
    found
}

/// A node where the words are found, and where in it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    pub id: NodeId,
    /// In its text, captions and formulas as written included.
    pub text: bool,
    /// In its note, with the places in it.
    pub note: Vec<(usize, usize)>,
    /// In its address.
    pub web: bool,
    /// In the label of the branch that reaches it.
    pub label: bool,
}

impl MindMap {
    /// Every node where the words are found, in the order of the map, folded
    /// branches included.
    pub fn search(&self, words: &str) -> Vec<Found> {
        let mut out = vec![];
        let found_in = |text: &Option<String>| {
            text.as_deref()
                .map_or(vec![], |t| matches(t, words))
        };
        self.visit_depth_first(|n, _| {
            let found = Found {
                id: n.id,
                text: !matches(&n.text, words).is_empty(),
                note: found_in(&n.note),
                web: !found_in(&n.web).is_empty(),
                label: n.parent.is_some() && !found_in(&n.label).is_empty(),
            };
            if found.text || found.web || found.label || !found.note.is_empty() {
                out.push(found);
            }
        });
        out
    }

    /// The first of the results that is `from`, or comes after it in the
    /// order of the map. The first of all without `from`, or after the last.
    pub fn first_from(&self, found: &[Found], from: Option<NodeId>) -> usize {
        let mut order = vec![];
        self.visit_depth_first(|n, _| order.push(n.id));
        let place = |id: NodeId| order.iter().position(|o| *o == id);
        let Some(start) = from.and_then(place) else {
            return 0;
        };
        found
            .iter()
            .position(|f| place(f.id).is_some_and(|p| p >= start))
            .unwrap_or(0)
    }

    /// Opens the folded branches above a node, so it can be seen. False if
    /// none was folded.
    pub fn reveal(&mut self, id: NodeId) -> bool {
        let mut opened = false;
        let mut up = self.nodes.get(&id).and_then(|n| n.parent);
        while let Some(p) = up {
            let Some(n) = self.nodes.get_mut(&p) else {
                break;
            };
            opened |= std::mem::replace(&mut n.collapsed, false);
            up = n.parent;
        }
        opened
    }
}

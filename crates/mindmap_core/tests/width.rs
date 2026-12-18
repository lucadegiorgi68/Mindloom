use mindmap_core::content::Run;
use mindmap_core::rich::{Align, Line, ListKind, Part, Style};
use mindmap_core::scene::SceneNode;
use mindmap_core::{build_scene, MindMap};

const TEXT: &str = "the quick brown fox jumps over the lazy dog";

fn sample(text: &str) -> (MindMap, u64) {
    let mut m = MindMap::new("Root");
    let id = m.add_child(1, text).unwrap();
    (m, id)
}

fn node(m: &MindMap, id: u64) -> SceneNode {
    build_scene(m).nodes.into_iter().find(|n| n.id == id).unwrap()
}

/// The text runs of a node, line by line, by their baseline.
fn lines(n: &SceneNode) -> Vec<String> {
    let mut out: Vec<(f32, String)> = vec![];
    for r in &n.runs {
        let Run::Text { y, text, .. } = r else {
            continue;
        };
        match out.last_mut() {
            Some((at, line)) if (*at - y).abs() < 0.01 => {
                line.push(' ');
                line.push_str(text.trim());
            }
            _ => out.push((*y, text.trim().to_string())),
        }
    }
    out.into_iter().map(|(_, l)| l).collect()
}

/// The largest width of a node's text, as seen on the canvas.
fn most(m: &MindMap, id: u64) -> f32 {
    node(m, id).wrap.unwrap().most
}

#[test]
fn a_narrower_text_breaks_between_words_and_grows_taller() {
    let (mut m, id) = sample(TEXT);
    let before = node(&m, id);
    assert!(before.runs.is_empty(), "a plain text is drawn as it was");
    let wrap = before.wrap.clone().unwrap();
    assert!(wrap.limit.is_none());
    assert!((wrap.most - wrap.rect.w).abs() < 0.5);
    assert!(m.set_text_width(id, Some(wrap.most / 2.0)));
    let after = node(&m, id);
    let shown = lines(&after);
    assert!(shown.len() >= 2, "{shown:?}");
    assert_eq!(shown.join(" "), TEXT, "no word is cut");
    assert!(after.rect.h > before.rect.h);
    assert!(after.rect.w < before.rect.w);
    let now = after.wrap.unwrap();
    assert!(now.rect.w <= wrap.most / 2.0 + 0.5);
    assert!((now.limit.unwrap() - wrap.most / 2.0).abs() < 0.5);
    // The same map always gives the same drawing.
    assert_eq!(
        serde_json::to_string(&build_scene(&m)).unwrap(),
        serde_json::to_string(&build_scene(&m.clone())).unwrap()
    );
}

#[test]
fn words_that_fit_are_not_broken() {
    let (mut m, id) = sample(TEXT);
    assert!(m.set_text_width(id, Some(80.0)));
    let shown = lines(&node(&m, id));
    assert!(shown.len() >= 5, "{shown:?}");
    assert_eq!(shown.join(" "), TEXT);
}

#[test]
fn a_text_can_become_a_column_of_single_characters() {
    // Narrow letters too, which would fit in pairs beside a wide one.
    for text in ["il Willi", "ugfs\u{f2}ergfe", "Ciao", "ii"] {
        let (mut m, id) = sample(text);
        assert!(m.set_text_width(id, Some(0.0)), "{text}");
        let shown = lines(&node(&m, id));
        assert!(shown.iter().all(|l| l.chars().count() == 1), "{shown:?}");
        assert_eq!(shown.concat(), text.replace(' ', ""));
    }
    let (mut m, id) = sample("W");
    assert!(!m.set_text_width(id, Some(0.0)), "one character has nowhere to go");
}

#[test]
fn the_full_width_or_more_is_the_automatic_one() {
    let (mut m, id) = sample(TEXT);
    let full = most(&m, id);
    assert!(m.set_text_width(id, Some(full / 2.0)));
    assert!(!m.set_text_width(id, Some(full / 2.0)), "the same width is no change");
    assert!(m.set_text_width(id, Some(full + 50.0)));
    assert!(m.nodes[&id].wrap.is_none());
    assert!(node(&m, id).runs.is_empty());
    assert!(!m.set_text_width(id, None));
    assert!(!m.set_text_width(id, Some(f32::NAN)));
}

#[test]
fn the_width_is_a_limit_that_follows_the_text() {
    let (mut m, id) = sample(TEXT);
    assert!(m.set_text_width(id, Some(most(&m, id) / 2.0)));
    // A shorter text stays as narrow as it is.
    assert!(m.set_text(id, "short"));
    let (alone, other) = sample("short");
    let (a, b) = (node(&m, id), node(&alone, other));
    assert!(a.runs.is_empty());
    assert!((a.rect.w - b.rect.w).abs() < 0.01 && (a.rect.h - b.rect.h).abs() < 0.01);
    // A longer one breaks by itself.
    assert!(m.set_text(id, TEXT));
    assert!(lines(&node(&m, id)).len() >= 2);
}

#[test]
fn the_width_follows_the_size_of_the_text() {
    let (mut m, id) = sample(TEXT);
    assert!(m.set_text_width(id, Some(most(&m, id) / 2.0)));
    let before = node(&m, id);
    m.nodes.get_mut(&id).unwrap().font_size = 40.0;
    let after = node(&m, id);
    let limit = |n: &SceneNode| n.wrap.as_ref().unwrap().limit.unwrap();
    let (l1, l2) = (limit(&before), limit(&after));
    assert!((l2 - 2.0 * l1).abs() < 0.01);
    assert_eq!(lines(&before), lines(&after), "the block keeps its shape");
}

#[test]
fn lines_broken_by_hand_still_begin_a_line() {
    let text = "one\ntwo three four five six seven";
    let (mut m, id) = sample(text);
    assert!(m.set_text_width(id, Some(most(&m, id) / 2.0)));
    let shown = lines(&node(&m, id));
    assert_eq!(shown[0], "one");
    assert!(shown[1].starts_with("two"));
    assert!(shown.len() >= 3, "{shown:?}");
}

#[test]
fn following_lines_of_an_item_start_where_its_text_starts() {
    let mut m = MindMap::new("Root");
    let id = m.add_child(1, "").unwrap();
    let item = Line {
        list: ListKind::Bullet,
        align: Align::Center,
        parts: vec![Part {
            text: TEXT.to_string(),
            style: Style::default(),
        }],
    };
    assert!(m.set_rich_text(id, &[item]));
    assert!(m.set_text_width(id, Some(most(&m, id) / 2.0)));
    let n = node(&m, id);
    let xs: Vec<(f32, &str)> = n
        .runs
        .iter()
        .filter_map(|r| match r {
            Run::Text { x, text, .. } => Some((*x, text.as_str())),
            Run::Formula { .. } => None,
        })
        .collect();
    assert_eq!(xs[0].1, "\u{2022}");
    assert!(xs.len() >= 3, "{xs:?}");
    for (x, _) in &xs[2..] {
        assert!((x - xs[1].0).abs() < 0.01, "{xs:?}");
    }
    assert!(xs[1].0 > xs[0].0);
}

#[test]
fn a_node_without_text_has_no_width_to_choose() {
    let (mut m, id) = sample("");
    assert!(node(&m, id).wrap.is_none());
    assert!(!m.set_text_width(id, Some(40.0)));
    assert!(!m.set_text_width(999, Some(40.0)));
}

#[test]
fn a_word_wider_than_the_limit_is_broken_inside() {
    for (text, bold) in [("ugfs\u{f2}ergfeg\u{f2}faeghfuiopqwerty", false), ("WWWWiiiiWWWWiiii", true)] {
        let (mut m, id) = sample(text);
        m.nodes.get_mut(&id).unwrap().bold = bold;
        let before = node(&m, id);
        let wide = before.wrap.as_ref().unwrap().most;
        assert!(m.set_text_width(id, Some(wide / 2.0)), "a single word can be narrowed");
        let after = node(&m, id);
        let shown = lines(&after);
        assert!(shown.len() >= 2, "{shown:?}");
        assert_eq!(shown.concat(), text, "nothing is lost or added");
        assert!(after.wrap.as_ref().unwrap().rect.w <= wide / 2.0 + 0.5);
        assert!(after.rect.h > before.rect.h);
    }
}

#[test]
fn a_long_word_is_broken_only_after_the_short_ones_around_it() {
    let (mut m, id) = sample("si abcdefghijklmnopqrstuvwxyz no");
    assert!(m.set_text_width(id, Some(120.0)));
    let shown = lines(&node(&m, id));
    assert_eq!(shown[0], "si");
    assert!(shown[1].starts_with("abc"));
    assert!(shown.last().unwrap().ends_with("no"));
}

#[test]
fn a_letter_keeps_its_accent_when_a_word_is_broken() {
    let text = "e\u{301}".repeat(20);
    let (mut m, id) = sample(&text);
    assert!(m.set_text_width(id, Some(1.0)));
    let shown = lines(&node(&m, id));
    assert!(shown.len() >= 2);
    assert!(shown.iter().all(|l| l.starts_with('e') && l.ends_with('\u{301}')), "{shown:?}");
}

#[test]
fn a_formula_is_never_broken() {
    let source = r"\(abcdefghijklmnopqrstuvwxyz\)";
    let (mut m, id) = sample(&format!("prima {source} dopo"));
    assert!(m.set_text_width(id, Some(1.0)));
    assert!(lines(&node(&m, id)).iter().any(|l| l == source));
}

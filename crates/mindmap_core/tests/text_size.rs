use mindmap_core::rich::{Line, Part, Style};
use mindmap_core::{build_scene, MindMap};

/// A node at 20 with a word at 40.
fn mixed(m: &mut MindMap) -> u64 {
    let id = m.add_child(1, "").unwrap();
    let part = |text: &str, size| Part {
        text: text.into(),
        style: Style { size, ..Default::default() },
    };
    let line = Line {
        parts: vec![part("small ", None), part("large", Some(40.0))],
        ..Default::default()
    };
    assert!(m.set_rich_text(id, &[line]));
    id
}

fn sizes(m: &MindMap) -> Vec<f32> {
    m.nodes
        .values()
        .flat_map(|n| std::iter::once(n.font_size).chain(n.spans.iter().filter_map(|s| s.style.size)))
        .collect()
}

#[test]
fn every_text_is_resized_in_proportion_also_in_folded_branches() {
    let mut m = MindMap::new("Root");
    let a = mixed(&mut m);
    m.add_child(a, "hidden").unwrap();
    m.nodes.get_mut(&a).unwrap().collapsed = true;
    assert_eq!(sizes(&m), [30.0, 20.0, 40.0, 20.0]);
    assert!(m.set_text_size(30.0));
    assert_eq!(sizes(&m), [45.0, 30.0, 60.0, 30.0]);
    assert!(!m.set_text_size(30.0), "the same size is no change");
}

#[test]
fn new_nodes_get_the_size_of_the_map() {
    let mut m = MindMap::new("Root");
    assert!(m.set_text_size(14.0));
    let a = m.add_child(1, "a").unwrap();
    let b = m.add_sibling(a, "b").unwrap();
    let c = m.add_central_idea("c");
    assert_eq!([a, b, c].map(|i| m.nodes[&i].font_size), [14.0, 14.0, 21.0]);
}

#[test]
fn it_stops_before_any_text_leaves_the_limits() {
    let mut m = MindMap::new("Root");
    assert_eq!(m.text_size_range(), (8.0, 53.0));
    mixed(&mut m);
    assert!(m.set_text_size(1000.0));
    assert_eq!(m.text_size, 40.0);
    assert_eq!(sizes(&m), [60.0, 40.0, 80.0]);
    assert!(!m.set_text_size(42.0));
    assert!(m.set_text_size(0.0));
    assert_eq!(sizes(&m), [12.0, 8.0, 16.0]);
    assert!(!m.set_text_size(f32::NAN));
}

#[test]
fn many_changes_lose_no_proportion() {
    let mut m = MindMap::new("Root");
    let a = mixed(&mut m);
    m.nodes.get_mut(&a).unwrap().font_size = 17.0;
    let before = sizes(&m);
    for s in [22.0, 24.0, 26.0, 13.0, 11.0, 38.0, 9.0 + 2.0, 20.0] {
        assert!(m.set_text_size(s));
    }
    assert_eq!(sizes(&m), before);
}

#[test]
fn the_chosen_width_follows() {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "the quick brown fox jumps over the lazy dog").unwrap();
    assert!(m.set_text_width(a, Some(150.0)));
    let rect = |m: &MindMap| build_scene(m).nodes.iter().find(|n| n.id == a).unwrap().rect;
    let before = rect(&m);
    assert!(m.set_text_size(40.0));
    assert!(rect(&m).h > before.h * 1.7 && rect(&m).w > before.w * 1.7);
}

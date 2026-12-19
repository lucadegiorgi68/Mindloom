use mindmap_core::scene::{INK_DARK, INK_LIGHT};
use mindmap_core::{build_scene, Fill, MindMap, Pattern, Shape};

#[test]
fn a_map_starts_on_the_ground_of_its_mode() {
    let mut m = MindMap::new("Root");
    let c = build_scene(&m).canvas;
    assert_eq!((c.color.as_str(), c.text_color.as_str()), ("#ffffff", INK_DARK));
    assert!(!c.chosen && c.tile.is_empty());
    m.dark_mode = true;
    let c = build_scene(&m).canvas;
    assert_eq!((c.color.as_str(), c.text_color.as_str()), ("#1c1f26", INK_LIGHT));
}

#[test]
fn text_and_soft_fills_follow_the_chosen_ground_whatever_the_mode() {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "a").unwrap();
    let n = m.nodes.get_mut(&a).unwrap();
    (n.shape, n.color) = (Shape::RoundedBox, Some("#ff0000".into()));
    m.set_fill(a, Fill::Soft);
    let mut look = |color: &str, dark: bool| {
        m.dark_mode = dark;
        m.set_canvas(Some(color.into()), Pattern::None);
        let s = build_scene(&m);
        let fill = s.nodes.iter().find(|n| n.id == a).unwrap().fill.clone();
        (s.canvas.text_color, fill.unwrap())
    };
    for dark in [false, true] {
        let (ink, fill) = look("#102040", dark);
        assert_eq!((ink.as_str(), fill.text_color.as_str()), (INK_LIGHT, INK_LIGHT));
        assert_eq!(fill.color, "#5c162c", "the tint is mixed with the ground");
        let (ink, fill) = look("#fbf4e6", dark);
        assert_eq!((ink.as_str(), fill.text_color.as_str()), (INK_DARK, INK_DARK));
    }
}

#[test]
fn only_a_real_change_counts_and_only_colours_are_taken() {
    let mut m = MindMap::new("Root");
    assert!(!m.set_canvas(None, Pattern::None));
    assert!(!m.set_canvas(Some("red\"/>".into()), Pattern::Dots));
    assert_eq!((&m.canvas, m.pattern), (&None, Pattern::None));
    assert!(m.set_canvas(Some("#fbf4e6".into()), Pattern::Dots));
    assert!(!m.set_canvas(Some("#fbf4e6".into()), Pattern::Dots));
    for p in [Pattern::Dots, Pattern::Lines, Pattern::Grid] {
        m.set_canvas(None, p);
        assert!(!build_scene(&m).canvas.tile.is_empty());
    }
}

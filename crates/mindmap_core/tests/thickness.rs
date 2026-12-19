use mindmap_core::layout::{label_rect, layout, text_area};
use mindmap_core::{build_scene, BranchStyle, IconPlace, MapLayout, MindMap, NodeIcon, Shape};

/// A central idea with `a`, `b` and `c`; `d` and `e` hang on `a`.
fn sample() -> (MindMap, [u64; 5]) {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "first").unwrap();
    let b = m.add_child(1, "second").unwrap();
    let c = m.add_child(1, "third").unwrap();
    let d = m.add_child(a, "fourth").unwrap();
    let e = m.add_child(a, "fifth").unwrap();
    (m, [a, b, c, d, e])
}

fn widths(m: &MindMap) -> Vec<f32> {
    build_scene(m).branches.iter().map(|b| b.width).collect()
}

#[test]
fn every_branch_changes_in_proportion() {
    let (mut m, [a, ..]) = sample();
    m.nodes.get_mut(&a).unwrap().branch_style = BranchStyle::Dotted;
    let usual = widths(&m);
    for percent in [50.0, 200.0] {
        assert!(m.set_thickness(percent));
        let scaled: Vec<f32> = usual.iter().map(|w| w * percent / 100.0).collect();
        assert_eq!(widths(&m), scaled);
    }
    assert!(!m.set_thickness(200.0), "the same thickness is no change");
}

#[test]
fn the_thickness_stays_within_the_limits() {
    let (mut m, _) = sample();
    assert!(m.set_thickness(1000.0));
    assert_eq!(m.thickness, 200.0);
    assert!(m.set_thickness(0.0));
    assert_eq!(m.thickness, 50.0);
    assert!(!m.set_thickness(f32::NAN));
}

#[test]
fn thin_branches_leave_every_node_in_its_place() {
    let (mut m, _) = sample();
    let before = layout(&m);
    assert!(m.set_thickness(50.0));
    assert_eq!(format!("{:?}", layout(&m)), format!("{before:?}"));
}

#[test]
fn thick_branches_do_not_touch_texts_or_nodes() {
    for kind in [MapLayout::Radial, MapLayout::Columns] {
        for place in [None, Some(IconPlace::Left), Some(IconPlace::Above)] {
            let (mut m, ids) = sample();
            m.layout = kind;
            if let Some(place) = place {
                for id in ids {
                    let icon = NodeIcon { name: "star".into(), place, size: Default::default() };
                    m.nodes.get_mut(&id).unwrap().icon = Some(icon);
                }
            }
            // How much air the text has above the stroke that runs under it.
            let air = |m: &MindMap, id: u64| {
                let (n, r) = (&m.nodes[&id], layout(m)[&id]);
                let text = label_rect(m, n, &text_area(m, n, &r)).unwrap();
                let scene = build_scene(m);
                let branch = scene.branches.iter().find(|b| b.to == id).unwrap();
                let top = branch
                    .outline
                    .iter()
                    .filter(|p| p.x > text.left() && p.x < text.right())
                    .map(|p| p.y)
                    .fold(f32::MAX, f32::min);
                top - text.bottom()
            };
            let usual = ids.map(|id| air(&m, id));
            assert!(m.set_thickness(200.0));
            for (id, before) in ids.into_iter().zip(usual) {
                assert!(air(&m, id) >= before - 0.1, "{id}: {} {before}", air(&m, id));
            }
            let rects = layout(&m);
            let scene = build_scene(&m);
            for b in &scene.branches {
                for id in ids.into_iter().filter(|id| *id != b.to && *id != b.from) {
                    let r = rects[&id];
                    let inside = |p: &mindmap_core::Pt| {
                        p.x > r.left() && p.x < r.right() && p.y > r.top() && p.y < r.bottom()
                    };
                    assert!(!b.outline.iter().any(inside), "{} over {id}", b.to);
                }
            }
        }
    }
}

#[test]
fn frames_keep_their_size() {
    let (mut m, [a, ..]) = sample();
    m.nodes.get_mut(&a).unwrap().shape = Shape::RoundedBox;
    let before = layout(&m);
    assert!(m.set_thickness(200.0));
    let after = layout(&m);
    for id in [1, a] {
        assert_eq!((after[&id].w, after[&id].h), (before[&id].w, before[&id].h));
    }
}

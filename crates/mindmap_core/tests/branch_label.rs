use mindmap_core::branch_label::{clean, SceneLabel, MAX_LABEL};
use mindmap_core::layout::layout;
use mindmap_core::*;

const WORDS: [&str; 5] = [
    "because",
    "for example",
    "is a part of",
    "a label with sixty letters, as long as one can ever be typed",
    "of",
];

/// Main branches with that many children each. One label in `every` branches.
fn map_with(kind: MapLayout, sizes: &[usize], every: u64) -> MindMap {
    let mut m = MindMap::new("Central idea");
    m.layout = kind;
    for (i, kids) in sizes.iter().enumerate() {
        let b = m.add_child(1, &format!("Main branch {i}")).unwrap();
        for k in 0..*kids {
            let c = m.add_child(b, &format!("Child {k}")).unwrap();
            if k == 0 {
                m.add_child(c, "Deeper").unwrap();
            }
        }
    }
    for id in 2..m.next_id {
        if id % every == 0 {
            m.set_label(id, Some(WORDS[(id % 5) as usize].into()));
        }
    }
    m
}

fn labels(m: &MindMap) -> Vec<(NodeId, SceneLabel)> {
    let branches = build_scene(m).branches.into_iter();
    branches.filter_map(|b| Some((b.to, b.label?))).collect()
}

fn inside(p: Pt, area: &[Pt]) -> bool {
    let mut odd = false;
    for i in 0..area.len() {
        let (a, b) = (area[i], area[(i + 1) % area.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
    }
    odd
}

fn samples() -> Vec<(String, MindMap)> {
    let mut out = vec![];
    let shapes: [&[usize]; 5] = [&[0], &[2, 1], &[0; 9], &[3, 0, 5, 1, 0, 8, 2], &[1; 16]];
    for kind in [MapLayout::Radial, MapLayout::Columns] {
        for sizes in shapes {
            for every in [1, 3] {
                let plain = map_with(kind, sizes, every);
                let name = |what| format!("{kind:?} {sizes:?} {every} {what}");
                for (what, size, percent, shape, style) in [
                    ("plain", 20.0, 100.0, Shape::None, BranchStyle::Organic),
                    ("straight", 20.0, 100.0, Shape::None, BranchStyle::Straight),
                    ("small", 8.0, 50.0, Shape::None, BranchStyle::Dotted),
                    ("large thick", 60.0, 200.0, Shape::None, BranchStyle::Organic),
                    ("framed thick", 14.0, 200.0, Shape::Cloud, BranchStyle::Organic),
                ] {
                    let mut m = plain.clone();
                    m.set_text_size(size);
                    m.set_thickness(percent);
                    m.set_branch_style(1, style);
                    for id in 2..m.next_id {
                        m.nodes.get_mut(&id).unwrap().shape = shape;
                    }
                    out.push((name(what), m));
                }
            }
        }
    }
    out
}

#[test]
fn automatic_labels_are_whole_and_nothing_overlaps() {
    for (name, m) in samples() {
        let rects = layout(&m);
        let scene = build_scene(&m);
        let branches = scene.branches.iter();
        let all: Vec<_> = branches.filter_map(|b| Some((b.to, b.label.clone()?))).collect();
        let given = m.nodes.values().filter(|n| n.label.is_some()).count();
        assert_eq!(all.len(), given);
        for (id, l) in &all {
            assert_eq!(Some(&l.text), m.nodes[id].label.as_ref(), "{name}: {id} is cut");
            for (other, r) in &rects {
                let hit = l
                    .area
                    .iter()
                    .any(|p| (p.x - r.cx).abs() < r.w / 2.0 && (p.y - r.cy).abs() < r.h / 2.0);
                assert!(!hit, "{name}: label {id} on node {other}");
            }
            for (other, k) in all.iter().filter(|(o, _)| o != id) {
                let hit = l.area.iter().any(|p| inside(*p, &k.area));
                assert!(!hit, "{name}: label {id} on label {other}");
            }
            for b in scene.branches.iter().filter(|b| b.to != *id) {
                // The outline of a dotted branch is not what is drawn.
                let hit = if b.style == BranchStyle::Dotted {
                    b.centerline.iter().any(|p| inside(*p, &l.area))
                } else {
                    l.area.iter().any(|p| inside(*p, &b.outline))
                };
                assert!(!hit, "{name}: label {id} on branch {}", b.to);
            }
        }
        for (id, a) in &rects {
            for (other, b) in rects.range(..id) {
                let apart = a.left() >= b.right()
                    || b.left() >= a.right()
                    || a.top() >= b.bottom()
                    || b.top() >= a.bottom();
                assert!(apart, "{name}: {id} on {other}");
            }
        }
        if m.layout != MapLayout::Radial || m.nodes[&2].branch_style == BranchStyle::Straight {
            continue;
        }
        let main: Vec<_> = scene.branches.iter().filter(|b| b.from == 1).collect();
        for (k, a) in main.iter().enumerate() {
            for b in &main[..k] {
                assert!(!crosses(&a.centerline, &b.centerline), "{name}: {} {}", a.to, b.to);
            }
        }
    }
}

fn crosses(a: &[Pt], b: &[Pt]) -> bool {
    let turn = |p: Pt, q: Pt, r: Pt| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    a.windows(2).any(|s| {
        b.windows(2).any(|t| {
            turn(s[0], s[1], t[0]) * turn(s[0], s[1], t[1]) < 0.0
                && turn(t[0], t[1], s[0]) * turn(t[0], t[1], s[1]) < 0.0
        })
    })
}

#[test]
fn only_the_branch_that_needs_it_gets_longer() {
    for kind in [MapLayout::Radial, MapLayout::Columns] {
        let mut m = map_with(kind, &[0, 0, 0, 0, 2, 0], 99);
        let before = layout(&m);
        assert!(m.set_label(4, Some(WORDS[3].into())));
        let after = layout(&m);
        for (id, r) in &before {
            if *id == 4 {
                assert!(after[id].cx > r.cx + 50.0 && after[id].cy == r.cy);
            } else {
                assert_eq!(after[id], *r);
            }
        }
        // What hangs on it follows, and without the label all goes back.
        assert!(m.set_label(4, None) && !m.set_label(4, None));
        assert_eq!(layout(&m), before);
    }
    // One that fits moves nothing.
    let mut m = map_with(MapLayout::Radial, &[0; 10], 99);
    let before = layout(&m);
    m.set_label(2, Some("of".into()));
    assert_eq!(layout(&m), before);
}

/// First and last point of the line the text is written on.
fn ends(l: &SceneLabel) -> (Pt, Pt) {
    let n: Vec<f32> = l
        .path
        .split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
        .filter_map(|t| t.parse().ok())
        .collect();
    (Pt::new(n[0], n[1]), Pt::new(n[n.len() - 2], n[n.len() - 1]))
}

#[test]
fn labels_read_from_left_to_right_on_both_sides() {
    let mut sides = vec![];
    for (id, l) in labels(&map_with(MapLayout::Radial, &[2, 2, 0, 0, 1, 1], 1)) {
        let (a, b) = ends(&l);
        assert!(a.x < b.x, "{id}");
        sides.push(a.x > 0.0);
    }
    assert!(sides.contains(&true) && sides.contains(&false));
}

#[test]
fn a_label_follows_the_branch_bent_by_hand() {
    let mut m = map_with(MapLayout::Columns, &[0], 99);
    m.move_node(2, 150.0, 0.0);
    m.set_label(2, Some("because".into()));
    let middle = |m: &MindMap| {
        let l = labels(m).remove(0).1;
        l.area.iter().map(|p| p.y).sum::<f32>() / l.area.len() as f32
    };
    let before = middle(&m);
    let dots = build_scene(&m).branches[0].dots.unwrap();
    for (i, d) in dots.iter().enumerate() {
        assert!(m.bend_branch(2, i, Pt::new(d.x, d.y - 80.0)));
    }
    assert!((middle(&m) - before + 80.0).abs() < 25.0);
    let b = build_scene(&m);
    let l = b.branches[0].label.as_ref().unwrap();
    for p in &l.area {
        assert!(p.y >= b.bounds.top() - 0.1 && p.x <= b.bounds.right() + 0.1);
    }
}

#[test]
fn odd_places_by_hand_never_break_a_label() {
    for side in [1, 2] {
        for (dx, dy) in [(0.0, 0.0), (-70.0, 3.0), (-400.0, 0.0), (-90.0, 200.0), (900.0, -900.0)] {
            for dot in [(0.0, 0.0), (200.0, -300.0), (-200.0, 90.0)] {
                let mut m = map_with(MapLayout::Radial, &[1, 1], 1);
                let id = [2, 5][side - 1];
                let n = m.nodes.get_mut(&id).unwrap();
                (n.dx, n.dy) = (dx, dy);
                if dot != (0.0, 0.0) {
                    let d = build_scene(&m).branches.iter().find(|b| b.to == id).unwrap().dots;
                    let d = d.unwrap()[0];
                    m.bend_branch(id, 0, Pt::new(d.x + dot.0, d.y + dot.1));
                }
                for (_, l) in labels(&m) {
                    assert!(!l.text.is_empty() && !l.path.contains("NaN") && !l.path.contains("inf"));
                    let (a, b) = ends(&l);
                    assert!(a.x <= b.x + 1.0);
                }
            }
        }
    }
}

#[test]
fn a_branch_made_short_by_hand_cuts_the_drawing_not_the_label() {
    let mut m = map_with(MapLayout::Columns, &[0], 99);
    m.set_label(2, Some("for example, and more".into()));
    let l = labels(&m).remove(0).1;
    assert_eq!(l.text, "for example, and more");
    m.move_node(2, -110.0, 0.0);
    let l = labels(&m).remove(0).1;
    assert!(l.text.ends_with('\u{2026}') && l.text.len() > 4, "{}", l.text);
    assert_eq!(m.nodes[&2].label.as_deref(), Some("for example, and more"));
}

#[test]
fn a_label_takes_the_font_of_the_node_and_a_part_of_its_size() {
    let mut m = map_with(MapLayout::Columns, &[0], 1);
    m.nodes.get_mut(&2).unwrap().font = "Lora".into();
    let l = labels(&m).remove(0).1;
    assert_eq!((l.font.as_str(), l.size), ("Lora", 14.0));
    m.set_text_size(8.0);
    assert_eq!(labels(&m)[0].1.size, 8.0);
}

#[test]
fn copies_keep_the_label_unless_no_branch_is_left() {
    let mut m = map_with(MapLayout::Radial, &[1, 1], 1);
    let label = m.nodes[&2].label.clone();
    let copy = m.duplicate(2).unwrap();
    assert_eq!(m.nodes[&copy].label, label);
    let branch = m.extract(2).unwrap();
    let pasted = m.paste_branch(&branch, Some(5)).unwrap();
    assert_eq!(m.nodes[&pasted].label, label);
    assert!(m.reparent(2, 5));
    assert_eq!(m.nodes[&2].label, label);
    let central = m.paste_branch(&branch, None).unwrap();
    assert!(m.nodes[&central].label.is_none());
    assert!(!m.set_label(1, Some("x".into())));
    // Folded away, it is not drawn.
    m.nodes.get_mut(&5).unwrap().collapsed = true;
    assert!(labels(&m).iter().all(|(id, _)| *id != 2));
}

#[test]
fn labels_are_one_line_and_files_are_put_right() {
    assert_eq!(clean("  one\n two\t\u{7}three "), Some("one two three".into()));
    assert_eq!(clean(" \n "), None);
    let mut m = map_with(MapLayout::Radial, &[0], 99);
    m.nodes.get_mut(&2).unwrap().label = Some("è".repeat(90));
    m.check_labels();
    assert_eq!(m.nodes[&2].label.as_ref().unwrap().chars().count(), MAX_LABEL);
}

#[test]
fn the_search_finds_labels() {
    let mut m = map_with(MapLayout::Radial, &[0, 0], 99);
    m.set_label(3, Some("Perché".into()));
    let found = m.search("perche");
    assert_eq!(found.len(), 1);
    assert!(found[0].id == 3 && found[0].label && !found[0].text);
}

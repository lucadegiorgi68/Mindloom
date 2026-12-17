use mindmap_core::layout::layout;
use mindmap_core::*;

/// A map with as many main branches as sizes, each with that many children.
fn map_with(title: &str, sizes: &[usize]) -> MindMap {
    let mut m = MindMap::new(title);
    for (i, kids) in sizes.iter().enumerate() {
        let b = m.add_child(1, &format!("Main branch {i}")).unwrap();
        for k in 0..*kids {
            m.add_child(b, &format!("Child {k}")).unwrap();
        }
    }
    m
}

fn samples() -> Vec<MindMap> {
    let mut out = vec![
        map_with("Root", &[0, 0]),
        map_with("Root", &[0; 5]),
        map_with("A rather long central idea", &[0; 12]),
        map_with("Root", &[3, 0, 5, 1, 0, 12, 2, 0, 1]),
        map_with("x", &[9, 0, 0, 9, 0, 0, 9, 0, 0, 9]),
        map_with("Two\nlines", &[1; 30]),
    ];
    // Big texts, pictures and frames.
    let mut m = map_with("Root", &[2, 1, 0, 4, 0, 3]);
    let pic = m.add_asset("image/png", "AAAA", 300, 500).unwrap();
    let kids = m.nodes[&1].children.clone();
    m.set_node_image(kids[0], pic, Some(300.0));
    m.set_node_image(1, pic, Some(400.0));
    m.nodes.get_mut(&kids[1]).unwrap().font_size = 80.0;
    m.nodes.get_mut(&kids[2]).unwrap().shape = Shape::Cloud;
    out.push(m);
    for shape in [Shape::Cloud, Shape::Bubble, Shape::RoundedBox, Shape::None] {
        let mut m = map_with("Root", &[0, 2, 0, 1, 0, 3, 0]);
        m.nodes.get_mut(&1).unwrap().shape = shape;
        out.push(m);
    }
    out
}

fn branch_to(m: &MindMap, id: NodeId) -> scene::SceneBranch {
    let s = build_scene(m);
    s.branches.into_iter().find(|b| b.to == id).unwrap()
}

fn near(p: Pt, q: Pt) -> bool {
    (p.x - q.x).abs() < 0.2 && (p.y - q.y).abs() < 0.2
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
fn new_maps_are_radial_and_older_files_keep_their_columns() {
    let m = map_with("Root", &[0, 0]);
    assert_eq!(m.layout, MapLayout::Radial);
    let mut v = serde_json::to_value(&m).unwrap();
    v.as_object_mut().unwrap().remove("layout");
    for n in v["nodes"].as_object_mut().unwrap().values_mut() {
        n.as_object_mut().unwrap().remove("bend");
    }
    let old: MindMap = serde_json::from_value(v).unwrap();
    assert_eq!(old.layout, MapLayout::Columns);
    assert!(old.nodes.values().all(|n| n.bend.is_none()));
}

#[test]
fn columns_are_drawn_as_before() {
    let mut m = map_with("Root", &[0; 6]);
    assert!(m.set_layout(MapLayout::Columns));
    assert!(!m.set_layout(MapLayout::Columns));
    let rects = layout(&m);
    let root = rects[&1];
    for id in &m.nodes[&1].children {
        let (r, right) = (rects[id], m.nodes[id].side == Side::Right);
        let gap = if right {
            r.left() - root.right()
        } else {
            root.left() - r.right()
        };
        assert!((gap - 70.0).abs() < 0.01);
        // The branch is still the one `organic::branch` draws.
        let b = branch_to(&m, *id);
        assert_eq!(b.start.y, root.cy);
        let seed = id.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA5A5;
        let dir = if right { 1.0 } else { -1.0 };
        let same = organic::branch(b.start, b.end, 16.0, 2.5, seed, 0.7, r.w, dir);
        assert_eq!(same.outline, b.outline);
    }
}

#[test]
fn radial_goes_all_around_the_central_idea() {
    let m = map_with("Root", &[0; 10]);
    let rects = layout(&m);
    let root = rects[&1];
    for side in [Side::Right, Side::Left] {
        let ids: Vec<_> = m.nodes[&1]
            .children
            .iter()
            .filter(|c| m.nodes[c].side == side)
            .copied()
            .collect();
        assert_eq!(ids.len(), 5);
        let out = |i: usize| rects[&ids[i]].cx.abs() - rects[&ids[i]].w / 2.0;
        assert!(ids.windows(2).all(|w| rects[&w[0]].cy < rects[&w[1]].cy));
        assert!(out(2) > out(1) && out(1) > out(0));
        assert!(out(2) > out(3) && out(3) > out(4));
        assert!(rects[&ids[0]].bottom() < root.top());
        assert!(rects[&ids[4]].top() > root.bottom());
        // High branches leave from the top edge, the middle one from the side.
        let start = |i: usize| branch_to(&m, ids[i]).start;
        assert!(start(0).y < root.top() + 8.0 && start(0).x.abs() < root.w / 2.0 - 10.0);
        assert!(start(4).y > root.bottom() - 8.0);
        assert!(start(2).x.abs() > root.w / 2.0 - 8.0);
    }
    // One branch on a side is level with the central idea.
    let m = map_with("Root", &[3]);
    let only = m.nodes[&1].children[0];
    assert!((layout(&m)[&only].cy - layout(&m)[&1].cy).abs() < 0.01);
}

#[test]
fn radial_nodes_never_overlap() {
    for (i, m) in samples().iter().enumerate() {
        let rects: Vec<_> = layout(m).into_iter().collect();
        for (k, (id, a)) in rects.iter().enumerate() {
            for (other, b) in &rects[..k] {
                let apart = a.left() >= b.right()
                    || b.left() >= a.right()
                    || a.top() >= b.bottom()
                    || b.top() >= a.bottom();
                assert!(apart, "map {i}: {id} {a:?} on {other} {b:?}");
            }
        }
    }
}

#[test]
fn radial_main_branches_never_cross() {
    for (i, m) in samples().iter().enumerate() {
        let s = build_scene(m);
        let main: Vec<_> = s.branches.iter().filter(|b| b.from == 1).collect();
        for (k, a) in main.iter().enumerate() {
            for b in &main[..k] {
                assert!(
                    !crosses(&a.centerline, &b.centerline),
                    "map {i}: {} and {}",
                    a.to,
                    b.to
                );
            }
        }
    }
}

#[test]
fn a_dragged_dot_lands_where_it_is_dropped_and_the_rest_stays() {
    let mut m = map_with("Root", &[2, 2]);
    let a = m.nodes[&1].children[0];
    let before = branch_to(&m, a);
    let dots = before.dots.unwrap();
    let to = Pt::new(dots[0].x + 10.0, dots[0].y - 40.0);
    assert!(m.bend_branch(a, 0, to));
    let after = branch_to(&m, a);
    assert!(near(after.dots.unwrap()[0], to));
    assert!(near(after.dots.unwrap()[1], dots[1]));
    assert!(near(after.start, before.start) && near(after.end, before.end));
    // The curve really passes there.
    assert!(after
        .centerline
        .iter()
        .any(|p| (p.x - to.x).hypot(p.y - to.y) < 10.0));
    assert!(m.unbend_branch(a) && !m.unbend_branch(a));
    assert_eq!(branch_to(&m, a).outline, before.outline);
    // No branch reaches a central idea, and there are only two dots.
    assert!(!m.bend_branch(1, 0, to));
    assert!(!m.bend_branch(a, 2, to));
    assert!(!m.bend_branch(a, 0, Pt::new(f32::NAN, 0.0)));
}

#[test]
fn a_bend_follows_the_nodes_is_limited_and_mirrored() {
    let mut m = map_with("Root", &[2, 2]);
    let a = m.nodes[&1].children[0];
    let a1 = m.nodes[&a].children[0];
    let d = branch_to(&m, a1).dots.unwrap()[1];
    assert!(m.bend_branch(a1, 1, Pt::new(d.x, d.y + 30.0)));
    let bend = m.nodes[&a1].bend.unwrap();
    m.move_node(a1, 80.0, -50.0);
    assert_eq!(m.nodes[&a1].bend, Some(bend));
    assert!(m.set_side(a, Side::Left));
    let turned = m.nodes[&a1].bend.unwrap();
    assert_eq!(turned.second.y, -bend.second.y);
    assert_eq!(turned.second.x, bend.second.x);

    assert!(m.bend_branch(a1, 0, Pt::new(1e6, 1e6)));
    let b = branch_to(&m, a1);
    let length = (b.end.x - b.start.x).hypot(b.end.y - b.start.y);
    let dot = b.dots.unwrap()[0];
    let far = (dot.x - b.start.x).hypot(dot.y - b.start.y);
    assert!(far < length * 3.0);
    // The whole curve is inside the drawing.
    let s = build_scene(&m);
    let curve = s.branches.iter().find(|b| b.to == a1).unwrap();
    assert!(curve.centerline.iter().all(|p| {
        p.x >= s.bounds.left() - 0.1
            && p.x <= s.bounds.right() + 0.1
            && p.y >= s.bounds.top() - 0.1
            && p.y <= s.bounds.bottom() + 0.1
    }));
}

#[test]
fn copies_keep_inner_bends_and_moved_branches_lose_their_own() {
    let mut m = map_with("Root", &[1, 1]);
    let (a, b) = (m.nodes[&1].children[0], m.nodes[&1].children[1]);
    let a1 = m.nodes[&a].children[0];
    for id in [a, a1] {
        let d = branch_to(&m, id).dots.unwrap()[0];
        assert!(m.bend_branch(id, 0, Pt::new(d.x, d.y + 15.0)));
    }
    let inner = m.nodes[&a1].bend.unwrap();
    let branch = m.extract(a).unwrap();
    let new = m.paste_branch(&branch, Some(1)).unwrap();
    assert!(m.nodes[&new].bend.is_none());
    let kid = m.nodes[&new].children[0];
    assert_eq!(
        m.nodes[&kid].bend.unwrap().first.y.abs(),
        inner.first.y.abs()
    );
    assert!(m.reparent(a, b));
    assert!(m.nodes[&a].bend.is_none());
    // Moved from the right to the left side.
    assert_eq!(m.nodes[&a1].bend, Some(inner.mirrored()));
    assert!(m.clean_up());
    assert!(m.nodes.values().all(|n| n.bend.is_none()));
    assert!(!m.clean_up());
}

#[test]
fn a_style_holds_for_the_branch_and_what_is_added_to_it() {
    let mut m = map_with("Root", &[2, 1]);
    let (a, b) = (m.nodes[&1].children[0], m.nodes[&1].children[1]);
    let a1 = m.nodes[&a].children[0];
    assert!(m.set_branch_style(a, BranchStyle::Dotted));
    assert!(!m.set_branch_style(a, BranchStyle::Dotted));
    assert_eq!(m.nodes[&a1].branch_style, BranchStyle::Dotted);
    assert_eq!(m.nodes[&b].branch_style, BranchStyle::Organic);
    let new = m.add_child(a1, "new").unwrap();
    assert_eq!(m.nodes[&new].branch_style, BranchStyle::Dotted);
    // A re-parented branch keeps its own.
    assert!(m.reparent(a1, b));
    assert_eq!(m.nodes[&new].branch_style, BranchStyle::Dotted);
    // From a central idea, the whole tree and its future branches.
    assert!(m.set_branch_style(1, BranchStyle::Straight));
    let c = m.add_child(1, "C").unwrap();
    assert!(m
        .nodes
        .values()
        .all(|n| n.branch_style == BranchStyle::Straight));
    assert!(build_scene(&m).branches.iter().any(|s| s.to == c));
}

#[test]
fn a_straight_branch_is_a_line_and_remembers_its_bend() {
    let mut m = map_with("Root", &[0; 5]);
    let a = m.nodes[&1].children[0];
    let d = branch_to(&m, a).dots.unwrap()[0];
    assert!(m.bend_branch(a, 0, Pt::new(d.x, d.y - 20.0)));
    let bent = branch_to(&m, a);
    m.set_branch_style(a, BranchStyle::Straight);
    let s = branch_to(&m, a);
    assert!(s.dots.is_none());
    assert!(!m.bend_branch(a, 0, d));
    let (dx, dy) = (s.end.x - s.start.x, s.end.y - s.start.y);
    let length = dx.hypot(dy);
    let reached = s.centerline.iter().position(|p| near(*p, s.end)).unwrap();
    for p in &s.centerline[..=reached] {
        let off = ((p.x - s.start.x) * dy - (p.y - s.start.y) * dx) / length;
        assert!(off.abs() < 0.1, "{off}");
    }
    m.set_branch_style(a, BranchStyle::Organic);
    assert_eq!(branch_to(&m, a).outline, bent.outline);
}

use mindmap_core::layout::layout;
use mindmap_core::*;

/// Root with four main branches: A and C on the right, B and D on the left.
/// A has the children A1 and A2, B has B1.
struct Sample {
    m: MindMap,
    a: u64,
    b: u64,
    c: u64,
    d: u64,
    a1: u64,
    a2: u64,
    b1: u64,
}

fn sample() -> Sample {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "A").unwrap();
    let b = m.add_child(1, "B").unwrap();
    let c = m.add_child(1, "C").unwrap();
    let d = m.add_child(1, "D").unwrap();
    let a1 = m.add_child(a, "A1").unwrap();
    let a2 = m.add_child(a, "A2").unwrap();
    let b1 = m.add_child(b, "B1").unwrap();
    Sample {
        m,
        a,
        b,
        c,
        d,
        a1,
        a2,
        b1,
    }
}

fn texts(m: &MindMap, ids: &[u64]) -> Vec<String> {
    ids.iter().map(|i| m.nodes[i].text.clone()).collect()
}

#[test]
fn arrows_follow_the_tree_on_both_sides() {
    use Direction::*;
    let s = sample();
    let go = |id, d| s.m.neighbour(id, d);
    // Outwards is the child, inwards the parent, whatever the side.
    assert_eq!(go(s.b, Left), Some(s.b1));
    assert_eq!(go(s.b1, Right), Some(s.b));
    assert_eq!(go(s.b, Right), Some(1));
    assert_eq!(go(s.a1, Left), Some(s.a));
    assert_eq!(go(s.a1, Right), None);
    assert!([s.a, s.c].contains(&go(1, Right).unwrap()));
    assert!([s.b, s.d].contains(&go(1, Left).unwrap()));
    // Up and down stay on the same side and level.
    assert_eq!(go(s.a, Down), Some(s.c));
    assert_eq!(go(s.c, Up), Some(s.a));
    assert_eq!(go(s.a, Up), None);
    assert_eq!(go(s.b, Down), Some(s.d));
    assert_eq!(go(99, Up), None);
}

#[test]
fn arrows_cross_parents_but_not_trees_and_skip_folded_nodes() {
    use Direction::*;
    let mut s = sample();
    let c1 = s.m.add_child(s.c, "C1").unwrap();
    assert_eq!(s.m.neighbour(s.a2, Down), Some(c1));
    let other = s.m.add_central_idea("Other");
    let x = s.m.add_child(other, "X").unwrap();
    assert_eq!(s.m.neighbour(s.c, Down), None);
    assert_eq!(s.m.neighbour(x, Up), None);
    assert_eq!(s.m.neighbour(1, Down), Some(other));
    assert_eq!(s.m.neighbour(other, Up), Some(1));
    assert_eq!(s.m.neighbour(other, Down), None);
    s.m.nodes.get_mut(&s.a).unwrap().collapsed = true;
    assert_eq!(s.m.neighbour(s.a, Right), None);
    assert_eq!(s.m.neighbour(c1, Up), None);
}

#[test]
fn reorder_swaps_siblings_of_the_same_side() {
    let mut s = sample();
    s.m.move_node(s.c, 10.0, 20.0);
    s.m.move_node(s.a, 5.0, 6.0);
    assert!(s.m.reorder(s.c, true));
    // B and D, on the other side, are not touched.
    assert_eq!(texts(&s.m, &s.m.nodes[&1].children), ["C", "B", "A", "D"]);
    // Only the moved branch goes back to its automatic place.
    assert_eq!((s.m.nodes[&s.c].dx, s.m.nodes[&s.c].dy), (0.0, 0.0));
    assert_eq!((s.m.nodes[&s.a].dx, s.m.nodes[&s.a].dy), (5.0, 6.0));
    assert!(!s.m.reorder(s.c, true));
    assert!(!s.m.reorder(1, true));
    assert!(s.m.reorder(s.a1, false));
    assert_eq!(s.m.nodes[&s.a].children, [s.a2, s.a1]);
    assert!(!s.m.reorder(s.a1, false));
}

#[test]
fn set_side_turns_the_branch_and_mirrors_manual_moves() {
    let mut s = sample();
    s.m.move_node(s.a1, 30.0, 7.0);
    let color = s.m.color_of(s.a);
    assert!(s.m.set_side(s.a, Side::Left));
    for i in [s.a, s.a1, s.a2] {
        assert_eq!(s.m.nodes[&i].side, Side::Left);
    }
    assert_eq!((s.m.nodes[&s.a1].dx, s.m.nodes[&s.a1].dy), (-30.0, 7.0));
    assert_eq!(s.m.color_of(s.a), color);
    assert_eq!(s.m.nodes[&1].children, [s.b, s.c, s.d, s.a]);
    assert!(!s.m.set_side(s.a, Side::Left));
    // Only main branches have a side of their own.
    assert!(!s.m.set_side(s.b1, Side::Right));
    assert!(!s.m.set_side(1, Side::Left));
}

#[test]
fn a_main_branch_dropped_across_the_centre_changes_side_and_stays_there() {
    let mut s = sample();
    let before = layout(&s.m);
    let (from, d) = (before[&s.a], before[&s.d]);
    // Just above D, which is below B.
    let (dx, dy) = (-400.0 - from.cx, d.cy - 1.0 - from.cy);
    assert!(s.m.move_node(s.a, dx, dy));
    assert_eq!(s.m.nodes[&s.a1].side, Side::Left);
    assert_eq!(s.m.nodes[&1].children, [s.b, s.c, s.a, s.d]);
    let r = layout(&s.m)[&s.a];
    assert!((r.cx + 400.0).abs() < 0.1, "{r:?}");
    assert!((r.cy - (d.cy - 1.0)).abs() < 0.1, "{r:?}");
}

#[test]
fn other_moves_by_hand_keep_the_side() {
    let mut s = sample();
    let a = layout(&s.m)[&s.a];
    // Not beyond the centre.
    assert!(s.m.move_node(s.a, 5.0 - a.cx, 0.0));
    assert_eq!(s.m.nodes[&s.a].side, Side::Right);
    // Not a main branch.
    assert!(s.m.move_node(s.a1, -2000.0, 0.0));
    assert_eq!(s.m.nodes[&s.a1].side, Side::Right);
    assert!(!s.m.move_node(99, 1.0, 1.0));
}

#[test]
fn clean_up_keeps_the_order_seen_on_the_canvas() {
    for kind in [MapLayout::Radial, MapLayout::Columns] {
        let mut s = sample();
        s.m.set_layout(kind);
        s.m.move_node(s.a, 0.0, 600.0); // below C
        s.m.move_node(s.a2, 0.0, -300.0); // above A1
        assert!(s.m.clean_up());
        // B and D, on the other side, are not touched.
        assert_eq!(s.m.nodes[&1].children, [s.c, s.b, s.a, s.d]);
        assert_eq!(s.m.nodes[&s.a].children, [s.a2, s.a1]);
        assert!(s.m.nodes.values().all(|n| (n.dx, n.dy) == (0.0, 0.0)));
        let r = layout(&s.m);
        assert!(r[&s.c].cy < r[&s.a].cy && r[&s.a2].cy < r[&s.a1].cy);
        assert!(!s.m.clean_up());
    }
}

#[test]
fn clean_up_keeps_the_order_of_small_moves_and_folded_branches() {
    let mut s = sample();
    s.m.move_node(s.a, 30.0, 5.0);
    s.m.move_node(s.a2, 0.0, -300.0);
    s.m.nodes.get_mut(&s.a).unwrap().collapsed = true;
    assert!(s.m.clean_up());
    assert_eq!(s.m.nodes[&1].children, [s.a, s.b, s.c, s.d]);
    assert_eq!(s.m.nodes[&s.a].children, [s.a1, s.a2]);
    assert_eq!(s.m.nodes[&s.a2].dy, 0.0);
}

#[test]
fn paste_copies_the_branch_with_its_own_links_and_pictures() {
    let mut s = sample();
    let pic = s.m.add_asset("image/png", "AAAA", 10, 10).unwrap();
    s.m.set_node_image(s.a1, pic, None);
    s.m.add_link(s.a1, s.a2).unwrap();
    s.m.add_link(s.a1, s.b).unwrap();
    s.m.move_node(s.a2, 12.0, 3.0);
    s.m.nodes.get_mut(&s.d).unwrap().collapsed = true;
    let branch = s.m.extract(s.a).unwrap();
    assert_eq!((branch.nodes.len(), branch.links.len()), (3, 1));

    let new = s.m.paste_branch(&branch, Some(s.d)).unwrap();
    let n = &s.m.nodes[&new];
    assert_eq!((n.parent, n.side), (Some(s.d), Side::Left));
    assert!(!s.m.nodes[&s.d].collapsed);
    assert_eq!(s.m.color_of(new), s.m.color_of(s.d));
    assert_eq!(texts(&s.m, &n.children), ["A1", "A2"]);
    let (k1, k2) = (n.children[0], n.children[1]);
    assert_eq!(s.m.nodes[&k2].dx, -12.0);
    assert_eq!(s.m.nodes[&k1].image.as_ref().unwrap().asset, pic);
    assert_eq!(s.m.assets.len(), 1);
    assert_eq!(s.m.links.len(), 3);
    assert!(s.m.links.iter().any(|l| l.from == k1 && l.to == k2));
    let ids: std::collections::BTreeSet<_> = s.m.links.iter().map(|l| l.id).collect();
    assert_eq!(ids.len(), 3);

    // It also fits in another map, with its picture.
    let mut other = MindMap::new("Other");
    let there = other.paste_branch(&branch, Some(1)).unwrap();
    assert_eq!(other.nodes[&1].children, [there]);
    assert!(other.nodes[&there].color.is_some());
    assert_eq!(other.assets.len(), 1);
}

#[test]
fn pasting_on_nothing_makes_a_central_idea() {
    let mut s = sample();
    let branch = s.m.extract(s.a).unwrap();
    let new = s.m.paste_branch(&branch, None).unwrap();
    assert_eq!(s.m.roots(), [1, new]);
    assert_eq!(s.m.nodes[&new].shape, Shape::Marker);
    let kids = s.m.nodes[&new].children.clone();
    assert_ne!(s.m.nodes[&kids[0]].side, s.m.nodes[&kids[1]].side);
    assert_ne!(s.m.color_of(kids[0]), s.m.color_of(kids[1]));

    // A copied central idea keeps the sides and colours of its branches.
    let whole = s.m.extract(1).unwrap();
    let twin = s.m.paste_branch(&whole, None).unwrap();
    let look = |id: u64| -> Vec<(Side, String)> {
        let kids = &s.m.nodes[&id].children;
        kids.iter()
            .map(|k| (s.m.nodes[k].side, s.m.color_of(*k)))
            .collect()
    };
    assert_eq!(look(twin), look(1));
    // Under a node, it all goes to the side of that node.
    let under = s.m.paste_branch(&whole, Some(s.b1)).unwrap();
    for k in &s.m.nodes[&under].children {
        assert_eq!(s.m.nodes[k].side, Side::Left);
        assert_eq!(s.m.color_of(*k), s.m.color_of(s.b));
    }
}

#[test]
fn duplicate_goes_right_after_with_the_same_look() {
    let mut s = sample();
    let new = s.m.duplicate(s.a).unwrap();
    assert_eq!(s.m.nodes[&1].children, [s.a, new, s.b, s.c, s.d]);
    assert_eq!(s.m.nodes[&new].side, Side::Right);
    assert_eq!(s.m.color_of(new), s.m.color_of(s.a));
    assert_eq!(s.m.nodes[&new].children.len(), 2);
    let root = s.m.duplicate(1).unwrap();
    assert_eq!(s.m.roots(), [1, root]);
    assert_eq!(s.m.color_of(root), s.m.color_of(1));
    assert!(s.m.duplicate(99).is_none());
}

#[test]
fn a_branch_that_is_not_a_tree_is_refused() {
    let s = sample();
    let good = s.m.extract(s.a).unwrap();
    let mut cycle = good.clone();
    cycle.nodes.get_mut(&s.a1).unwrap().children.push(s.a);
    let mut twice = good.clone();
    twice.nodes.get_mut(&s.a).unwrap().children.push(s.a1);
    let mut hole = good.clone();
    hole.nodes.remove(&s.a2);
    for bad in [cycle, twice, hole] {
        let mut doc = Document::new(MindMap::new("Root"));
        assert!(doc.edit(|m| m.paste_branch(&bad, Some(1))).is_none());
        assert_eq!(doc.map.nodes.len(), 1);
        assert!(!doc.is_modified());
    }
}

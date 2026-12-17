use mindmap_core::icons::{self, ICONS};
use mindmap_core::scene::{SceneNode, INK_DARK, INK_LIGHT};
use mindmap_core::*;

fn icon(name: &str, place: IconPlace, size: IconSize) -> Option<NodeIcon> {
    Some(NodeIcon {
        name: name.into(),
        place,
        size,
    })
}

fn drawn(m: &MindMap, id: NodeId) -> SceneNode {
    let s = build_scene(m);
    s.nodes.into_iter().find(|n| n.id == id).unwrap()
}

fn inside(a: &Rect, b: &Rect) -> bool {
    a.left() >= b.left() - 0.01
        && a.right() <= b.right() + 0.01
        && a.top() >= b.top() - 0.01
        && a.bottom() <= b.bottom() + 0.01
}

#[test]
fn every_icon_is_a_plain_drawing_with_a_name_of_its_own() {
    let mut names = vec![];
    for i in ICONS.iter().flat_map(|g| g.icons) {
        let body = i.body();
        assert!(body.starts_with('<') && body.ends_with("/>"), "{}", i.name);
        for tag in body.split('<').skip(1) {
            let name = tag.split(' ').next().unwrap();
            let plain = ["path", "circle", "rect", "line", "ellipse", "polyline"];
            assert!(plain.contains(&name), "{}: {name}", i.name);
        }
        assert!(!names.contains(&i.name), "{} is there twice", i.name);
        names.push(i.name);
    }
    assert!(names.len() >= 120);
    assert!(icons::find("star").is_some() && icons::find("Star!").is_none());
}

#[test]
fn a_fill_needs_a_frame_and_comes_back_with_it() {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "A").unwrap();
    assert!(!m.set_fill(a, Fill::Solid));
    m.nodes.get_mut(&a).unwrap().shape = Shape::Cloud;
    assert!(m.set_fill(a, Fill::Solid) && !m.set_fill(a, Fill::Solid));
    assert_eq!(drawn(&m, a).fill.unwrap().color, m.color_of(a));
    m.nodes.get_mut(&a).unwrap().shape = Shape::None;
    assert!(drawn(&m, a).fill.is_none());
    m.nodes.get_mut(&a).unwrap().shape = Shape::RoundedBox;
    assert!(drawn(&m, a).fill.is_some());
    // It is of that node only, and a central idea can have it.
    let b = m.add_child(a, "B").unwrap();
    assert_eq!(m.nodes[&b].fill, Fill::None);
    assert!(m.set_fill(1, Fill::Soft));
    assert!(drawn(&m, 1).fill.is_some());
}

#[test]
fn fills_follow_the_colour_and_keep_the_text_readable() {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "A").unwrap();
    let b = m.add_child(a, "B").unwrap();
    m.nodes.get_mut(&b).unwrap().shape = Shape::RoundedBox;
    let look = |m: &mut MindMap, color: &str, fill: Fill, dark: bool| {
        m.nodes.get_mut(&a).unwrap().color = Some(color.into());
        m.set_fill(b, fill);
        m.dark_mode = dark;
        let f = drawn(m, b).fill.unwrap();
        (f.color, f.text_color)
    };
    let (solid, ink) = look(&mut m, "#102040", Fill::Solid, false);
    assert_eq!((solid.as_str(), ink.as_str()), ("#102040", INK_LIGHT));
    assert_eq!(look(&mut m, "#f5c400", Fill::Solid, false).1, INK_DARK);
    // The tint is light on a light canvas and dark on a dark one.
    let (light, ink) = look(&mut m, "#ff0000", Fill::Soft, false);
    assert_eq!((light.as_str(), ink.as_str()), ("#ffc2c2", INK_DARK));
    let (dark, ink) = look(&mut m, "#ff0000", Fill::Soft, true);
    assert_ne!(dark, light);
    assert_eq!(ink, INK_LIGHT);
}

#[test]
fn an_icon_makes_room_and_never_touches_the_text() {
    let shapes = [Shape::None, Shape::RoundedBox, Shape::Cloud];
    let sizes = [IconSize::Small, IconSize::Medium, IconSize::Large];
    for shape in shapes {
        for size in sizes {
            for (text, font) in [("Word", 20.0), ("Two\nlines", 40.0), ("One\nor\ntwo", 12.0)] {
                for rich in [false, true] {
                    let mut m = MindMap::new("Root");
                    let a = m.add_child(1, text).unwrap();
                    let n = m.nodes.get_mut(&a).unwrap();
                    n.shape = shape;
                    n.font_size = font;
                    n.background = Some("#fff4bf".into());
                    if rich {
                        n.aligns = vec![rich::Align::Left];
                    }
                    let bare = drawn(&m, a).rect;
                    for place in [IconPlace::Left, IconPlace::Above] {
                        assert!(m.set_icon(a, icon("star", place, size)));
                        let n = drawn(&m, a);
                        let i = n.icon.unwrap().rect;
                        let t = n.background.unwrap().rect;
                        let case = format!("{shape:?} {size:?} {text:?} {place:?} {rich}");
                        assert!((i.w - font * size.scale()).abs() < 0.01);
                        assert!(inside(&i, &n.rect) && inside(&t, &n.rect), "{case}");
                        if place == IconPlace::Left {
                            assert!(i.right() <= t.left() + 0.01, "{case}");
                            assert!(n.rect.w > bare.w && n.text_x > n.rect.cx, "{case}");
                        } else {
                            assert!(i.bottom() <= t.top() + 0.01, "{case}");
                            assert!(n.rect.h > bare.h && n.text_x == n.rect.cx, "{case}");
                        }
                        if shape == Shape::None {
                            // Above the underline.
                            assert!(i.bottom() <= n.rect.bottom() - 7.9, "{case}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn an_icon_can_stand_alone_and_nodes_still_do_not_overlap() {
    let mut m = MindMap::new("Root");
    for k in 0..8 {
        let b = m.add_child(1, if k % 2 == 0 { "" } else { "Text" }).unwrap();
        let place = if k % 3 == 0 {
            IconPlace::Above
        } else {
            IconPlace::Left
        };
        m.set_icon(b, icon("sun", place, IconSize::Large));
        let c = m.add_child(b, "").unwrap();
        m.set_icon(c, icon("moon", place, IconSize::Small));
    }
    let s = build_scene(&m);
    for (k, a) in s.nodes.iter().enumerate() {
        if let Some(i) = &a.icon {
            assert!(inside(&i.rect, &a.rect));
        }
        for b in &s.nodes[..k] {
            let (p, q) = (&a.rect, &b.rect);
            assert!(
                p.left() >= q.right()
                    || q.left() >= p.right()
                    || p.top() >= q.bottom()
                    || q.top() >= p.bottom()
            );
        }
    }
    // Alone it needs no room for a text.
    let alone = s.nodes.iter().find(|n| n.text.is_empty()).unwrap();
    let side = alone.icon.as_ref().unwrap().rect.w;
    assert!((alone.rect.w - side - 14.0).abs() < 0.01);
}

#[test]
fn icons_take_the_colour_of_the_branch_or_of_the_text_on_a_fill() {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "A").unwrap();
    m.nodes.get_mut(&a).unwrap().shape = Shape::Bubble;
    m.set_icon(a, icon("leaf", IconPlace::Left, IconSize::Medium));
    assert_eq!(drawn(&m, a).icon.unwrap().color, m.color_of(a));
    m.set_fill(a, Fill::Solid);
    let n = drawn(&m, a);
    assert_eq!(n.icon.unwrap().color, n.fill.unwrap().text_color);
    assert!(m.add_child(a, "B").map(|b| m.nodes[&b].icon.is_none()).unwrap());
}

#[test]
fn a_picture_replaces_the_icon() {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "A").unwrap();
    assert!(m.set_icon(a, icon("star", IconPlace::Left, IconSize::Medium)));
    let pic = m.add_asset("image/png", "AAAA", 100, 80).unwrap();
    m.set_node_image(a, pic, None);
    assert!(m.nodes[&a].icon.is_none());
    assert!(!m.set_icon(a, icon("star", IconPlace::Left, IconSize::Medium)));
    assert!(drawn(&m, a).icon.is_none());
}

#[test]
fn copies_keep_fill_and_icon() {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "A").unwrap();
    m.nodes.get_mut(&a).unwrap().shape = Shape::Cloud;
    m.set_fill(a, Fill::Soft);
    m.set_icon(a, icon("brain", IconPlace::Above, IconSize::Small));
    let copy = m.duplicate(a).unwrap();
    let branch = m.extract(a).unwrap();
    let pasted = m.paste_branch(&branch, Some(copy)).unwrap();
    for id in [copy, pasted] {
        assert_eq!(m.nodes[&id].fill, Fill::Soft);
        assert_eq!(m.nodes[&id].icon, m.nodes[&a].icon);
    }
}

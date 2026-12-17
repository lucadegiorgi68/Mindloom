use mindmap_core::notes::{address, can_open, note, MAX_ADDRESS};
use mindmap_core::scene::{SceneNode, SignKind};
use mindmap_core::*;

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

fn apart(a: &Rect, b: &Rect) -> bool {
    a.left() >= b.right() - 0.01
        || b.left() >= a.right() - 0.01
        || a.top() >= b.bottom() - 0.01
        || b.top() >= a.bottom() - 0.01
}

#[test]
fn addresses_are_completed_or_refused() {
    for (typed, full) in [
        ("https://example.org/a?b=c#d", "https://example.org/a?b=c#d"),
        ("  HTTP://Example.org ", "HTTP://Example.org"),
        ("example.org", "https://example.org"),
        ("example.org:8080/x", "https://example.org:8080/x"),
        ("localhost:5173", "https://localhost:5173"),
        ("mailto:a@example.org", "mailto:a@example.org"),
        ("a@example.org", "mailto:a@example.org"),
    ] {
        assert_eq!(address(typed).as_deref(), Some(full), "{typed}");
        assert!(can_open(full));
    }
    let long = format!("https://example.org/{}", "x".repeat(MAX_ADDRESS));
    for typed in [
        "",
        "word",
        "javascript:alert(1)",
        "JavaScript:alert(1)//example.org",
        "file:///etc/passwd",
        "data:text/html,hi",
        "C:\\Windows\\notepad.exe",
        "\\\\server\\share",
        "//example.org",
        "https://",
        "https:///x",
        "https://example.org/a b",
        "https://example.org/\"x",
        "ftp://example.org",
        long.as_str(),
    ] {
        assert_eq!(address(typed), None, "{typed}");
        assert!(!can_open(typed), "{typed}");
    }
    // Stored as it must be opened, with its beginning.
    assert!(!can_open("example.org") && !can_open(" https://example.org"));
}

#[test]
fn a_blank_note_is_no_note() {
    assert_eq!(note(" \n\t "), None);
    assert_eq!(note(" a\r\nb\rc\n").as_deref(), Some(" a\nb\nc\n"));
}

#[test]
fn signs_follow_the_text_and_make_room() {
    let shapes = [Shape::None, Shape::RoundedBox, Shape::Marker];
    let icons = [None, Some(IconPlace::Left), Some(IconPlace::Above)];
    for shape in shapes {
        for place in icons {
            for (text, font) in [("", 20.0), ("Word", 12.0), ("Two\nlines", 40.0)] {
                for aligned in [false, true] {
                    let mut m = MindMap::new("Root");
                    let a = m.add_child(1, text).unwrap();
                    let n = m.nodes.get_mut(&a).unwrap();
                    n.shape = shape;
                    n.font_size = font;
                    n.background = Some("#fff4bf".into());
                    if aligned {
                        n.aligns = vec![rich::Align::Right];
                    }
                    n.icon = place.map(|place| NodeIcon {
                        name: "star".into(),
                        place,
                        size: IconSize::Large,
                    });
                    let bare = drawn(&m, a);
                    assert!(bare.signs.is_empty());
                    assert!(m.set_web(a, Some("https://example.org".into())));
                    let one = drawn(&m, a);
                    assert!(m.set_note(a, Some("A note".into())));
                    let both = drawn(&m, a);
                    let case = format!("{shape:?} {place:?} {text:?} {aligned}");
                    assert_eq!(one.signs.len(), 1);
                    assert_eq!(both.signs[0].kind, SignKind::Note);
                    assert_eq!(both.signs[1].kind, SignKind::Web);
                    assert!(both.rect.w >= one.rect.w && one.rect.w >= bare.rect.w);
                    assert_eq!(both.rect.h, bare.rect.h, "{case}");
                    for n in [&one, &both] {
                        for s in &n.signs {
                            assert!(inside(&s.rect, &n.rect), "{case}");
                            if let Some(i) = &n.icon {
                                assert!(apart(&s.rect, &i.rect), "{case}");
                            }
                            if let Some(b) = &n.background {
                                assert!(s.rect.left() >= b.rect.right() - 0.01, "{case}");
                                assert!((s.rect.cy - b.rect.cy).abs() < 0.01, "{case}");
                            }
                        }
                    }
                    assert!(apart(&both.signs[0].rect, &both.signs[1].rect));
                }
            }
        }
    }
}

#[test]
fn signs_sit_by_the_caption_or_under_the_picture() {
    for (text, width) in [("", 24.0), ("", 200.0), ("A long caption", 40.0), ("Hi", 300.0)] {
        for aligned in [false, true] {
            let mut m = MindMap::new("Root");
            let a = m.add_child(1, text).unwrap();
            let pic = m.add_asset("image/png", "AAAA", 100, 50).unwrap();
            m.set_node_image(a, pic, Some(width));
            if aligned {
                m.nodes.get_mut(&a).unwrap().aligns = vec![rich::Align::Left];
            }
            m.nodes.get_mut(&a).unwrap().background = Some("#fff4bf".into());
            m.set_note(a, Some("x".into()));
            m.set_web(a, Some("https://example.org".into()));
            let n = drawn(&m, a);
            let image = n.image.as_ref().unwrap().rect;
            assert!(inside(&image, &n.rect));
            for s in &n.signs {
                assert!(inside(&s.rect, &n.rect), "{text} {width} {aligned}");
                assert!(apart(&s.rect, &image), "{text} {width} {aligned}");
                if let Some(b) = &n.background {
                    assert!(inside(&b.rect, &n.rect) && apart(&s.rect, &b.rect));
                }
            }
        }
    }
}

#[test]
fn copies_keep_notes_and_addresses_and_new_nodes_have_none() {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "A").unwrap();
    assert!(m.set_note(a, Some("n".into())) && !m.set_note(a, Some("n".into())));
    assert!(m.set_web(a, Some("https://a.org".into())));
    assert!(!m.set_note(99, None));
    let b = m.duplicate(a).unwrap();
    assert_eq!(m.nodes[&b].note.as_deref(), Some("n"));
    assert_eq!(m.nodes[&b].web, m.nodes[&a].web);
    let c = m.add_child(a, "C").unwrap();
    assert!(m.nodes[&c].note.is_none() && m.nodes[&c].web.is_none());
}

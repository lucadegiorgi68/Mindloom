use mindmap_core::{build_scene, MindMap, Scene, Shadows, Shape};

/// A frame, a bare text, a text with a background, a picture on a node with and
/// without a frame, and a free picture.
fn map() -> (MindMap, [u64; 5]) {
    let mut m = MindMap::new("Root");
    let asset = m.add_asset("image/png", "AAAA", 200, 100).unwrap();
    let bare = m.add_child(1, "bare").unwrap();
    let text = m.add_child(1, "text").unwrap();
    m.nodes.get_mut(&text).unwrap().background = Some("#fff3b0".into());
    let framed = m.add_image_child(1, asset, None).unwrap();
    m.nodes.get_mut(&framed).unwrap().shape = Shape::RoundedBox;
    m.nodes.get_mut(&framed).unwrap().background = Some("#fff3b0".into());
    let pic = m.add_image_child(1, asset, None).unwrap();
    let free = m.add_free_image(asset, 600.0, 600.0, None).unwrap();
    (m, [bare, text, framed, pic, free])
}

/// Every shadow of a node: frame, picture, background of the text.
fn of(s: &Scene, id: u64) -> [bool; 3] {
    let n = s.nodes.iter().find(|n| n.id == id).unwrap();
    let image = n.image.as_ref().is_some_and(|i| i.shadow.is_some());
    let text = n.background.as_ref().is_some_and(|b| b.shadow.is_some());
    [n.shadow.is_some(), image, text]
}

#[test]
fn a_map_starts_without_shadows() {
    let (m, ids) = map();
    let s = build_scene(&m);
    assert_eq!(s.shadows.kind, Shadows::None);
    assert!(s.shadows.filters.is_empty());
    assert!(ids[..4].iter().all(|id| of(&s, *id) == [false; 3]));
}

#[test]
fn frames_pictures_and_text_backgrounds_cast_one_and_the_rest_does_not() {
    let (mut m, [bare, text, framed, pic, _]) = map();
    assert!(m.set_shadows(Shadows::Soft));
    assert!(!m.set_shadows(Shadows::Soft), "the same choice is no change");
    let s = build_scene(&m);
    assert_eq!(of(&s, 1), [true, false, false]);
    assert_eq!(of(&s, bare), [false; 3]);
    assert_eq!(of(&s, text), [false, false, true]);
    assert_eq!(of(&s, framed), [true, false, false], "only the frame");
    assert_eq!(of(&s, pic), [false, true, false]);
    let free = s.images[0].shadow.as_ref().unwrap();
    // Each shadow has one filter, with a name of its own.
    assert_eq!(s.shadows.filters.matches("<filter ").count(), 5);
    assert_eq!(s.shadows.filters.matches(&format!("id=\"{free}\"")).count(), 1);
}

#[test]
fn shadows_move_nothing() {
    let (mut m, _) = map();
    let places = |m: &MindMap| build_scene(m).nodes.iter().map(|n| n.rect).collect::<Vec<_>>();
    let before = places(&m);
    m.set_shadows(Shadows::Strong);
    assert_eq!(places(&m), before);
}

#[test]
fn the_colour_follows_the_ground_and_a_theme_keeps_the_choice() {
    let (mut m, _) = map();
    m.set_shadows(Shadows::Soft);
    let light = build_scene(&m).shadows.filters;
    assert!(light.contains("flood-color=\"#333333\" flood-opacity=\"0.32\""));
    m.set_theme("Midnight").unwrap();
    let dark = build_scene(&m).shadows;
    assert_eq!(dark.kind, Shadows::Soft);
    assert!(dark.filters.contains("flood-opacity=\"0.65\"") && !dark.filters.contains("#333333"));
}

use mindmap_core::canvas::is_hex;
use mindmap_core::theme::{CLASSIC, THEMES};
use mindmap_core::{MindMap, Pattern};
use std::collections::BTreeSet;

fn color(m: &MindMap, id: u64) -> &str {
    m.nodes[&id].color.as_deref().unwrap()
}

fn luminance(hex: &str) -> f32 {
    let part = |i: usize| {
        let c = u8::from_str_radix(&hex[i..i + 2], 16).unwrap() as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
}

#[test]
fn the_colours_of_a_theme_differ_and_stand_out_on_its_ground() {
    for t in &THEMES {
        let mut all = t.branches.to_vec();
        all.push(t.first);
        all.extend(t.central);
        assert!(all.iter().all(|c| is_hex(c)));
        assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), all.len(), "{}", t.name);
        let Some(ground) = t.canvas else { continue };
        for c in all {
            let (a, b) = (luminance(c), luminance(ground));
            let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            assert!(contrast >= 2.0, "{} on {}: {contrast}", c, t.name);
        }
    }
}

#[test]
fn a_theme_changes_its_own_colours_and_keeps_the_others() {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "a").unwrap();
    let b = m.add_child(1, "b").unwrap();
    let under = m.add_child(a, "under").unwrap();
    let second = m.add_central_idea("Second");
    m.nodes.get_mut(&b).unwrap().color = Some("#123456".into());
    m.add_link(a, b).unwrap();
    m.links[0].color = Some(THEMES[0].branches[3].into());
    let before = serde_json::to_string(&m).unwrap();

    let t = &THEMES[5];
    m.set_theme(t.name).unwrap();
    assert_eq!(color(&m, 1), t.first);
    assert_eq!(color(&m, a), t.branches[0]);
    assert_eq!(color(&m, second), t.central[0]);
    assert_eq!(color(&m, b), "#123456");
    assert_eq!(m.nodes[&under].color, None);
    assert_eq!(m.links[0].color.as_deref(), Some(t.branches[3]));
    assert_eq!((m.canvas.as_deref(), m.pattern, m.dark_mode), (t.canvas, t.pattern, true));
    assert!(m.set_theme(t.name).is_none(), "the same theme is no change");
    assert!(m.set_theme("Nowhere").is_none());

    // A light theme, then back: only the mode could differ, and it is light.
    m.set_theme("Paper").unwrap();
    assert!(!m.dark_mode);
    m.set_theme(CLASSIC).unwrap();
    assert_eq!(serde_json::to_string(&m).unwrap(), before);
}

#[test]
fn classic_keeps_light_or_dark_and_the_same_theme_gives_its_ground_back() {
    let mut m = MindMap::new("Root");
    m.set_theme("Dusk").unwrap();
    m.set_canvas(Some("#ffffff".into()), Pattern::Grid);
    m.set_theme("Dusk").unwrap();
    assert_eq!((m.canvas.as_deref(), m.pattern), (THEMES[4].canvas, Pattern::None));
    m.set_theme(CLASSIC).unwrap();
    assert!(m.canvas.is_none() && m.dark_mode);
}

#[test]
fn what_is_added_moved_or_pasted_takes_the_colours_of_the_theme() {
    let mut from = MindMap::new("Root");
    let a = from.add_child(1, "a").unwrap();
    let b = from.add_child(1, "b").unwrap();
    let under = from.add_child(a, "under").unwrap();
    from.nodes.get_mut(&under).unwrap().color = Some("#123456".into());
    let copy = from.extract(1).unwrap();

    let t = &THEMES[2];
    from.set_theme(t.name).unwrap();
    let c = from.add_child(1, "c").unwrap();
    assert_eq!(color(&from, c), t.branches[2]);
    let second = from.add_central_idea("Second");
    assert_eq!(color(&from, second), t.central[0]);
    assert!(from.reparent(b, second));
    assert_eq!(color(&from, b), t.branches[0]);

    // Copied with another theme.
    let new = from.paste_branch(&copy, None).unwrap();
    assert_eq!(color(&from, new), t.central[1]);
    let kids = from.nodes[&new].children.clone();
    assert_eq!((color(&from, kids[0]), color(&from, kids[1])), (t.branches[0], t.branches[1]));
    let deep = from.nodes[&kids[0]].children[0];
    assert_eq!(color(&from, deep), "#123456");
}

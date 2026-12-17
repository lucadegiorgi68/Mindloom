use mindmap_core::search::matches;
use mindmap_core::*;

#[test]
fn capitals_accents_and_blanks_do_not_count() {
    assert_eq!(matches("Città, CITTÀ e città", "citta"), vec![(0, 5), (7, 12), (15, 20)]);
    assert_eq!(matches("Ünïcode", "UNICODE"), vec![(0, 7)]);
    // An accent written as a mark after its letter.
    assert_eq!(matches("Cafe\u{301} au lait", "café"), vec![(0, 4)]);
    assert_eq!(matches("new\n  york", "new york"), vec![(0, 10)]);
    assert_eq!(matches("new york", "new  \t york"), vec![(0, 8)]);
    assert_eq!(matches("Rainbow", "bow"), vec![(4, 7)]);
    assert_eq!(matches("aaaa", "aa"), vec![(0, 2), (2, 4)]);
    for words in ["", "   ", "\n"] {
        assert!(matches("a b", words).is_empty());
    }
    assert!(matches("abc", "abcd").is_empty());
}

#[test]
fn results_follow_the_map_and_folded_branches_count() {
    let mut m = MindMap::new("Plan of the city");
    let a = m.add_child(1, "Roads").unwrap();
    let b = m.add_child(a, "City centre").unwrap();
    let c = m.add_child(1, "Parks").unwrap();
    let d = m.add_central_idea("Another city");
    m.nodes.get_mut(&a).unwrap().collapsed = true;
    m.set_note(c, Some("Near the CITY walls,\nand the city gate".into()));
    m.set_web(d, Some("https://city.example.org".into()));
    let found = m.search("city");
    let ids: Vec<_> = found.iter().map(|f| f.id).collect();
    assert_eq!(ids, [1, b, c, d]);
    let park = &found[2];
    assert!(!park.text && !park.web);
    assert_eq!(park.note, vec![(9, 13), (29, 33)]);
    assert!(found[3].text && found[3].web && found[3].note.is_empty());

    // Formulas are searched as they are written.
    let e = m.add_child(c, "Area \\(x^2\\)").unwrap();
    assert_eq!(m.search("x^2")[0].id, e);
    assert!(m.search("tree").is_empty());
}

#[test]
fn the_first_result_comes_from_the_selected_node_on() {
    let mut m = MindMap::new("Dog");
    let a = m.add_child(1, "Cat").unwrap();
    let b = m.add_child(a, "Dog house").unwrap();
    let c = m.add_child(1, "Dog food").unwrap();
    let found = m.search("dog");
    assert_eq!(m.first_from(&found, None), 0);
    assert_eq!(m.first_from(&found, Some(1)), 0);
    assert_eq!(found[m.first_from(&found, Some(a))].id, b);
    assert_eq!(found[m.first_from(&found, Some(c))].id, c);
    // After the last one, back to the first.
    let d = m.add_child(1, "Bird").unwrap();
    assert_eq!(m.first_from(&found, Some(d)), 0);
    assert_eq!(m.first_from(&found, Some(99)), 0);
}

#[test]
fn reaching_a_result_opens_only_the_folds_above_it() {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "A").unwrap();
    let b = m.add_child(a, "B").unwrap();
    let c = m.add_child(b, "C").unwrap();
    m.add_child(c, "D").unwrap();
    for id in [a, b, c] {
        m.nodes.get_mut(&id).unwrap().collapsed = true;
    }
    assert!(m.reveal(c));
    assert!(!m.nodes[&a].collapsed && !m.nodes[&b].collapsed);
    assert!(m.nodes[&c].collapsed, "the result itself stays folded");
    assert!(!m.reveal(c) && !m.reveal(1) && !m.reveal(99));
}

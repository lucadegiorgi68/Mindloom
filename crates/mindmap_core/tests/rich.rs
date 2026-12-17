use mindmap_core::content::Run;
use mindmap_core::rich::{self, Align, Line, ListKind, Marks, Part, Span, Style};
use mindmap_core::{build_scene, fonts, MindMap, Node, Shape};

const PLAIN: Marks = Marks {
    bold: false,
    italic: false,
    underline: false,
    strike: false,
};
const BOLD: Marks = Marks {
    bold: true,
    ..PLAIN
};
const ITALIC: Marks = Marks {
    italic: true,
    ..PLAIN
};

fn line(list: ListKind, parts: &[(&str, Marks)]) -> Line {
    Line {
        list,
        align: Align::Center,
        parts: parts
            .iter()
            .map(|(t, m)| Part {
                text: t.to_string(),
                style: (*m).into(),
            })
            .collect(),
    }
}

fn with_lines(lines: &[Line]) -> (MindMap, u64) {
    let mut m = MindMap::new("Root");
    let id = m.add_child(1, "").unwrap();
    assert!(m.set_rich_text(id, lines));
    (m, id)
}

fn runs(m: &MindMap, id: u64) -> Vec<(String, f32, f32, Marks)> {
    let scene = build_scene(m);
    let n = scene.nodes.iter().find(|n| n.id == id).unwrap();
    n.runs
        .iter()
        .map(|r| match r {
            Run::Text {
                x, y, text, marks, ..
            } => (text.clone(), *x, *y, *marks),
            Run::Formula { .. } => panic!("no formulas here"),
        })
        .collect()
}

#[test]
fn a_formatted_text_reads_back_as_it_was_written() {
    let lines = [
        line(
            ListKind::None,
            &[
                ("Perché ", PLAIN),
                ("sì", BOLD),
                (" e ", PLAIN),
                ("no", ITALIC),
            ],
        ),
        line(ListKind::Bullet, &[("uno", PLAIN)]),
        line(ListKind::Number, &[("due", BOLD)]),
    ];
    let (m, id) = with_lines(&lines);
    let n = &m.nodes[&id];
    assert_eq!(n.text, "Perché sì e no\nuno\ndue");
    assert_eq!(
        n.spans[0],
        Span {
            start: 7,
            end: 9,
            style: BOLD.into()
        },
        "positions count characters"
    );
    assert_eq!(rich::lines(n), lines);
}

#[test]
fn a_mark_on_the_whole_text_belongs_to_the_node() {
    let (m, id) = with_lines(&[line(
        ListKind::None,
        &[("tutto", BOLD), (" ", PLAIN), ("grasso", BOLD)],
    )]);
    let n = &m.nodes[&id];
    assert!(n.bold && n.spans.is_empty());
    // Taking it off one word leaves it on the others only.
    let (m, id) = with_lines(&[line(ListKind::None, &[("uno ", BOLD), ("due", PLAIN)])]);
    let n = &m.nodes[&id];
    assert!(!n.bold && n.spans.len() == 1);
}

#[test]
fn the_whole_text_can_be_formatted_at_once() {
    let both = Marks {
        italic: true,
        ..BOLD
    };
    let (mut m, id) = with_lines(&[
        line(ListKind::None, &[("a", both), ("b", PLAIN)]),
        line(ListKind::None, &[]),
        line(ListKind::None, &[("c", PLAIN)]),
    ]);
    let n = m.nodes.get_mut(&id).unwrap();
    rich::set_marks(n, Some(false), None, Some(true), None);
    assert!(!n.bold && n.underline);
    assert_eq!(n.spans.len(), 1, "italic stays on its word");
    assert_eq!(n.spans[0].style.marks, ITALIC);
    rich::set_list(n, ListKind::Bullet);
    assert_eq!(
        n.lists,
        [ListKind::Bullet, ListKind::None, ListKind::Bullet],
        "blank lines are not items"
    );
    rich::set_list(n, ListKind::None);
    assert!(n.lists.is_empty());
}

#[test]
fn plain_text_replaces_the_formatting() {
    let (mut m, id) = with_lines(&[line(ListKind::Bullet, &[("a", BOLD), ("b", PLAIN)])]);
    m.set_text(id, "ab");
    assert!(!m.nodes[&id].spans.is_empty(), "same text, nothing to do");
    m.set_text(id, "altro");
    assert!(m.nodes[&id].spans.is_empty() && m.nodes[&id].lists.is_empty());
}

#[test]
fn empty_lines_at_the_end_are_dropped_and_parts_never_break_a_line() {
    let (m, id) = with_lines(&[
        line(ListKind::None, &[("a\r\nb", PLAIN)]),
        line(ListKind::None, &[]),
        line(ListKind::Bullet, &[("c", PLAIN)]),
        line(ListKind::Bullet, &[]),
    ]);
    assert_eq!(m.nodes[&id].text, "a b\n\nc");
    assert_eq!(m.nodes[&id].lists.len(), 3);
}

#[test]
fn styles_of_a_line_follow_each_other_at_their_real_width() {
    let (m, id) = with_lines(&[line(ListKind::None, &[("uno ", BOLD), ("due", PLAIN)])]);
    let r = runs(&m, id);
    assert_eq!((r[0].3, r[1].3), (BOLD, PLAIN));
    let bold = fonts::text_width("uno ", "Open Sans", true, 20.0);
    assert!((r[1].1 - r[0].1 - bold).abs() < 0.01);
    assert_eq!(r[0].2, r[1].2, "one baseline");
}

#[test]
fn items_share_their_left_edge_and_numbers_start_again() {
    let number = |t: &str| line(ListKind::Number, &[(t, PLAIN)]);
    let (m, id) = with_lines(&[
        number("breve"),
        number("molto più lungo"),
        line(ListKind::None, &[("pausa", PLAIN)]),
        number("da capo"),
    ]);
    let r = runs(&m, id);
    let texts: Vec<&str> = r.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(
        texts,
        [
            "1.",
            "breve",
            "2.",
            "molto più lungo",
            "pausa",
            "1.",
            "da capo"
        ]
    );
    assert!((r[1].1 - r[3].1).abs() < 0.01);
    assert!(r[0].1 < r[1].1 && r[0].2 < r[2].2);
    let rect = build_scene(&m)
        .nodes
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .rect;
    assert!(r.iter().all(|r| r.1 >= rect.left()));
}

#[test]
fn the_background_holds_the_text_and_stays_above_the_underline() {
    let texts = [
        vec![line(ListKind::None, &[("una riga", PLAIN)])],
        vec![
            line(ListKind::None, &[("titolo", BOLD)]),
            line(ListKind::Bullet, &[("voce", PLAIN)]),
        ],
    ];
    for lines in &texts {
        for shape in [Shape::None, Shape::RoundedBox, Shape::Marker] {
            let (mut m, id) = with_lines(lines);
            let find = |m: &MindMap| {
                let s = build_scene(m);
                s.nodes.into_iter().find(|n| n.id == id).unwrap()
            };
            m.nodes.get_mut(&id).unwrap().shape = shape;
            let before = find(&m);
            assert!(before.background.is_none(), "none by default");
            m.nodes.get_mut(&id).unwrap().background = Some("#fff4bf".into());
            let n = find(&m);
            assert_eq!(n.rect.w, before.rect.w, "the node does not move");
            let b = n.background.unwrap().rect;
            assert!(b.left() >= n.rect.left() && b.right() <= n.rect.right());
            assert!(b.bottom() <= n.rect.bottom() - 4.0 + 0.01);
            for r in &n.runs {
                let Run::Text { x, y, .. } = r else { continue };
                assert!(*x > b.left() && *y > b.top() && *y < b.bottom());
            }
            assert!(n.text_baseline > b.top() && n.text_baseline < b.bottom() + 8.0);
        }
    }
}

#[test]
fn text_on_a_background_takes_the_colour_that_reads_better() {
    let mut m = MindMap::new("Root");
    m.dark_mode = true;
    for (ground, ink) in [("#fff4bf", "#333333"), ("#102040", "#eceff4")] {
        m.nodes.get_mut(&1).unwrap().background = Some(ground.into());
        let scene = build_scene(&m);
        assert_eq!(scene.nodes[0].background.as_ref().unwrap().text_color, ink);
    }
    m.set_text(1, "");
    assert!(build_scene(&m).nodes[0].background.is_none(), "no text");
}

#[test]
fn senseless_spans_in_a_file_are_harmless() {
    let (mut m, id) = with_lines(&[line(ListKind::None, &[("abc", PLAIN)])]);
    let n: &mut Node = m.nodes.get_mut(&id).unwrap();
    for (start, end) in [(2, 99), (9, 12), (3, 1)] {
        n.spans.push(Span {
            start,
            end,
            style: BOLD.into(),
        });
    }
    n.lists = vec![ListKind::Bullet; 9];
    let r = runs(&m, id);
    assert_eq!(r.iter().map(|r| r.0.as_str()).collect::<String>(), "•abc");
}

// ---------- Font and size of single words, alignment of lines ----------

fn look(font: Option<&str>, size: Option<f32>) -> Style {
    Style {
        marks: PLAIN,
        font: font.map(str::to_string),
        size,
    }
}

fn styled(align: Align, parts: &[(&str, Style)]) -> Line {
    Line {
        list: ListKind::None,
        align,
        parts: parts
            .iter()
            .map(|(t, s)| Part {
                text: t.to_string(),
                style: s.clone(),
            })
            .collect(),
    }
}

/// Text, left edge, baseline, font and size of each run of a node.
fn looks(m: &MindMap, id: u64) -> Vec<(String, f32, f32, String, f32)> {
    let scene = build_scene(m);
    let n = scene.nodes.into_iter().find(|n| n.id == id).unwrap();
    n.runs
        .into_iter()
        .map(|r| match r {
            Run::Text {
                x,
                y,
                text,
                font,
                size,
                ..
            } => (text, x, y, font, size),
            Run::Formula { x, y, scale, key } => (key, x, y, String::new(), scale),
        })
        .collect()
}

#[test]
fn words_can_have_their_own_font_and_size() {
    let lines = [styled(
        Align::Center,
        &[
            ("uno ", look(None, None)),
            ("due", look(Some("Lora"), Some(40.0))),
        ],
    )];
    let (m, id) = with_lines(&lines);
    assert_eq!(
        rich::lines(&m.nodes[&id]),
        lines,
        "it reads back as written"
    );
    let r = looks(&m, id);
    assert_eq!((r[0].3.as_str(), r[0].4), ("Open Sans", 20.0));
    assert_eq!((r[1].3.as_str(), r[1].4), ("Lora", 40.0));
    assert_eq!(r[0].2, r[1].2, "one baseline");
    let width = fonts::text_width("uno ", "Open Sans", false, 20.0);
    assert!((r[1].1 - r[0].1 - width).abs() < 0.01);

    // The node grows with the larger word.
    let (plain, pid) = with_lines(&[styled(Align::Center, &[("uno due", look(None, None))])]);
    let height = |m: &MindMap, id: u64| {
        let s = build_scene(m);
        s.nodes.iter().find(|n| n.id == id).unwrap().rect.h
    };
    assert!(height(&m, id) > height(&plain, pid) + 15.0);
}

#[test]
fn a_font_or_size_on_the_whole_text_belongs_to_the_node() {
    let all = look(Some("Caveat"), Some(32.0));
    let (m, id) = with_lines(&[
        styled(Align::Center, &[("tutto", all.clone())]),
        styled(Align::Center, &[("uguale", all)]),
    ]);
    let n = &m.nodes[&id];
    assert_eq!((n.font.as_str(), n.font_size), ("Caveat", 32.0));
    assert!(n.spans.is_empty());
}

#[test]
fn changing_the_whole_text_keeps_larger_words_larger() {
    let (mut m, id) = with_lines(&[styled(
        Align::Center,
        &[
            ("a", look(None, None)),
            ("b", look(Some("Lora"), Some(30.0))),
        ],
    )]);
    let n = m.nodes.get_mut(&id).unwrap();
    rich::set_size(n, 24.0);
    assert_eq!((n.font_size, n.spans[0].style.size), (24.0, Some(34.0)));
    rich::set_font(n, "Montserrat");
    assert_eq!(n.spans[0].style.font, None, "one font for all");
    rich::set_size(n, 500.0);
    assert_eq!(n.font_size, rich::MAX_SIZE);
    assert!(n.spans.is_empty(), "both at the limit: nothing left to say");
}

#[test]
fn each_line_is_aligned_on_its_own() {
    let plain = || look(None, None);
    let (m, id) = with_lines(&[
        styled(Align::Center, &[("una riga molto lunga", plain())]),
        styled(Align::Left, &[("uno", plain())]),
        styled(Align::Center, &[("due", plain())]),
        styled(Align::Right, &[("tre", plain())]),
    ]);
    let r = looks(&m, id);
    let end = |i: usize| r[i].1 + fonts::text_width(&r[i].0, "Open Sans", false, 20.0);
    assert!((r[1].1 - r[0].1).abs() < 0.01);
    assert!((r[2].1 + end(2) - r[0].1 - end(0)).abs() < 0.01);
    assert!((end(3) - end(0)).abs() < 0.01);

    let mut m = m;
    let n = m.nodes.get_mut(&id).unwrap();
    rich::set_align(n, Align::Left);
    assert_eq!(n.aligns, [Align::Left; 4]);
    rich::set_align(n, Align::Center);
    assert!(n.aligns.is_empty());
    m.nodes.get_mut(&id).unwrap().aligns = vec![Align::Right];
    m.set_text(id, "altro");
    assert!(m.nodes[&id].aligns.is_empty());
}

#[test]
fn an_aligned_list_moves_as_a_block() {
    let item = |t: &str| Line {
        list: ListKind::Bullet,
        ..styled(Align::Right, &[(t, look(None, None))])
    };
    let (m, id) = with_lines(&[
        styled(Align::Center, &[("una riga molto lunga", look(None, None))]),
        item("breve"),
        item("un po' meno"),
    ]);
    let r = looks(&m, id);
    let end = |i: usize| r[i].1 + fonts::text_width(&r[i].0, "Open Sans", false, 20.0);
    assert!((r[2].1 - r[4].1).abs() < 0.01, "one left edge");
    assert!((end(4) - end(0)).abs() < 0.01);
}

#[test]
fn a_formula_takes_the_size_of_its_text() {
    let write = |size| {
        let (mut m, id) = with_lines(&[styled(
            Align::Center,
            &[("a ", look(None, None)), ("\\(x\\)", look(None, size))],
        )]);
        let svg = "<svg viewBox=\"0 -500 600 600\"><path d=\"M0 0\"/></svg>";
        for f in m.missing_formulas() {
            m.add_formula(&f, svg);
        }
        looks(&m, id)[1].4
    };
    assert!((write(Some(40.0)) / write(None) - 2.0).abs() < 0.001);
}

#[test]
fn senseless_fonts_and_sizes_in_a_file_are_harmless() {
    let (mut m, id) = with_lines(&[line(ListKind::None, &[("abc", PLAIN)])]);
    m.nodes.get_mut(&id).unwrap().spans = vec![Span {
        start: 1,
        end: 2,
        style: look(Some("\"/><script>"), Some(-1e9)),
    }];
    let r = looks(&m, id);
    assert!(r.iter().all(|r| r.3 == "Open Sans"));
    assert_eq!(r[1].4, rich::MIN_SIZE);
}

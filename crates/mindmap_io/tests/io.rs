use mindmap_core::MindMap;
use mindmap_io::*;

fn sample() -> MindMap {
    let mut m = MindMap::new("Atom & <Co>");
    let a = m.add_child(1, "Nucleus").unwrap();
    m.add_child(a, "Protons").unwrap();
    m.add_child(1, "Electrons").unwrap();
    m
}

#[test]
fn json_roundtrip() {
    let m = sample();
    let back = from_json(&to_json(&m)).unwrap();
    assert_eq!(back.nodes.len(), m.nodes.len());
    assert_eq!(back.nodes[&1].text, "Atom & <Co>");
}

#[test]
fn json_rejects_foreign_and_newer_files() {
    assert!(from_json("{\"hello\":1}").is_err());
    let newer = to_json(&sample()).replace("\"version\": 1", "\"version\": 99");
    assert!(from_json(&newer).unwrap_err().contains("newer"));
}

#[test]
fn svg_escapes_text_and_contains_every_label() {
    let svg = to_svg(&sample());
    assert!(svg.contains("Atom &amp; &lt;Co&gt;"));
    for t in ["Nucleus", "Protons", "Electrons"] {
        assert!(svg.contains(t));
    }
    assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
}

#[test]
fn markdown_outline() {
    let md = to_markdown(&sample());
    assert!(md.starts_with("# Atom & <Co>"));
    assert!(md.contains("* Nucleus\n  * Protons\n* Electrons"));
}

#[test]
fn opml_roundtrip_preserves_structure() {
    let m = sample();
    let back = from_opml(&to_opml(&m)).unwrap();
    assert_eq!(to_markdown(&back), to_markdown(&m));
}

#[test]
fn opml_rejects_garbage() {
    assert!(from_opml("hello").is_err());
}

#[test]
fn svg_embeds_only_the_fonts_the_map_uses() {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "Hello").unwrap();
    m.nodes.get_mut(&a).unwrap().font = "Caveat".into();
    let svg = to_svg(&m);
    assert!(svg.contains("font-family:'Caveat'"));
    assert!(svg.contains("font-family:'Open Sans'"));
    assert!(!svg.contains("font-family:'Pacifico'"));
    assert!(svg.contains("data:font/woff2;base64,"));
    assert!(svg.contains("font-family=\"'Caveat', 'Segoe Print', cursive\""));
}

#[test]
fn svg_embeds_bold_weight_only_when_used() {
    let mut m = MindMap::new("Root");
    assert!(!to_svg(&m).contains("font-weight:700"));
    m.nodes.get_mut(&1).unwrap().bold = true;
    assert!(to_svg(&m).contains("font-weight:700"));
}

#[test]
fn svg_draws_links_with_dashes_and_arrowheads() {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "A").unwrap();
    let b = m.add_child(1, "B").unwrap();
    let lid = m.add_link(a, b).unwrap();
    let solid = to_svg(&m);
    assert!(solid.contains("<polygon"), "end arrow by default");
    assert!(!solid.contains("stroke-dasharray=\"9.0 7.2\""));
    let l = m.links.iter_mut().find(|l| l.id == lid).unwrap();
    l.style = mindmap_core::LinkStyle::Dashed;
    l.arrow = mindmap_core::LinkArrow::None;
    l.color = Some("#ff0000".into());
    let dashed = to_svg(&m);
    assert!(dashed.contains("stroke-dasharray=\"9.0 7.2\""));
    assert!(dashed.contains("stroke=\"#ff0000\""));
    assert!(!dashed.contains("<polygon"));
}

#[test]
fn json_roundtrip_keeps_links() {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "A").unwrap();
    m.add_link(a, 1).unwrap();
    assert_eq!(from_json(&to_json(&m)).unwrap().links.len(), 1);
}

#[test]
fn second_central_idea_is_exported_everywhere() {
    let mut m = sample();
    let c = m.add_central_idea("Second centre");
    m.add_child(c, "Leaf").unwrap();
    let md = to_markdown(&m);
    assert!(md.contains("# Second centre"));
    assert!(md.contains("* Leaf"));
    let opml = to_opml(&m);
    assert!(opml.contains("Second centre") && opml.contains("Leaf"));
    assert!(to_svg(&m).contains("Second centre"));
    // JSON keeps it.
    let back = from_json(&to_json(&m)).unwrap();
    assert_eq!(back.roots(), m.roots());
}

#[test]
fn opml_roundtrip_keeps_extra_central_ideas_and_plain_outlines_stay_branches() {
    let mut m = sample();
    let c = m.add_central_idea("Second & <centre>");
    let k = m.add_child(c, "Leaf").unwrap();
    m.add_child(k, "Deep").unwrap();
    m.add_central_idea("Third");
    let back = from_opml(&to_opml(&m)).unwrap();
    assert_eq!(back.roots().len(), 3);
    assert_eq!(to_markdown(&back), to_markdown(&m));
    // Unmarked extra top level outlines (ordinary outliner files) still
    // become branches of the first central idea.
    let plain =
        "<opml version=\"2.0\"><body><outline text=\"One\"/><outline text=\"Two\"/></body></opml>";
    let m2 = from_opml(plain).unwrap();
    assert_eq!(m2.roots().len(), 1);
    assert_eq!(m2.nodes[&m2.root].children.len(), 1);
}

#[test]
fn svg_embeds_pictures_and_json_prunes_unused_ones() {
    let mut m = sample();
    let used = m.add_asset("image/png", "AAAA", 100, 50).unwrap();
    let unused = m.add_asset("image/png", "ZZZZ", 100, 50).unwrap();
    m.add_image_child(1, used, Some(120.0)).unwrap();
    m.add_free_image(used, 400.0, 0.0, Some(80.0)).unwrap();
    let svg = to_svg(&m);
    assert_eq!(
        svg.matches("<image ").count(),
        2,
        "one per node picture and free picture"
    );
    assert!(svg.contains("href=\"data:image/png;base64,AAAA\""));
    assert!(!svg.contains("ZZZZ"));
    let back = from_json(&to_json(&m)).unwrap();
    assert!(back.assets.contains_key(&used));
    assert!(
        !back.assets.contains_key(&unused),
        "unused pictures are not saved"
    );
    assert_eq!(back.free_images.len(), 1);
    assert!(m.assets.contains_key(&unused), "the open map is untouched");
}

#[test]
fn markdown_names_picture_only_nodes() {
    let mut m = sample();
    let a = m.add_asset("image/png", "AAAA", 10, 10).unwrap();
    m.add_image_child(1, a, None).unwrap();
    assert!(to_markdown(&m).contains("* (image)"));
}

// ---------- Formulas ----------

const DRAWING: &str = "<svg viewBox=\"0 -700 1500 900\"><g fill=\"currentColor\" stroke=\"currentColor\" stroke-width=\"0\"><path d=\"M1 2Z\"/></g></svg>";

fn with_formulas() -> MindMap {
    let mut m = MindMap::new("Chimica");
    m.add_child(1, r"Acqua: \(\ce{2H2 + O2 -> 2H2O}\)").unwrap();
    m.add_child(1, r"\(a < b\)").unwrap();
    for f in m.missing_formulas() {
        assert!(m.add_formula(&f, DRAWING));
    }
    m
}

#[test]
fn svg_draws_formulas_in_the_colour_of_the_text() {
    let mut m = with_formulas();
    let svg = to_svg(&m);
    assert_eq!(svg.matches("d=\"M1 2Z\"").count(), 2);
    assert!(svg.contains("stroke=\"#333333\" stroke-width=\"0\""));
    assert!(svg.contains(">Acqua: </text>"));
    assert!(!svg.contains("currentColor") && !svg.contains("\\ce"));
    m.dark_mode = true;
    assert!(to_svg(&m).contains("stroke=\"#eceff4\" stroke-width=\"0\""));
}

#[test]
fn markdown_writes_formulas_between_dollars() {
    let mut m = with_formulas();
    m.add_child(1, r"\(x\) costa 5$").unwrap();
    m.add_child(1, "da 5$ a 10$").unwrap();
    let md = to_markdown(&m);
    assert!(md.contains(r"* Acqua: $\ce{2H2 + O2 -> 2H2O}$"), "{md}");
    assert!(md.contains(r"* $x$ costa 5\$"), "{md}");
    assert!(md.contains("* da 5$ a 10$"), "plain labels do not change");
}

#[test]
fn opml_keeps_the_source_of_formulas() {
    let back = from_opml(&to_opml(&with_formulas())).unwrap();
    let texts: Vec<&str> = back.nodes.values().map(|n| n.text.as_str()).collect();
    assert!(texts.contains(&r"Acqua: \(\ce{2H2 + O2 -> 2H2O}\)"));
    assert!(texts.contains(&r"\(a < b\)"));
    assert_eq!(back.missing_formulas().len(), 2);
}

#[test]
fn files_keep_renderings_in_use_and_drop_the_others() {
    let mut m = with_formulas();
    let id = m.nodes[&1].children[1];
    m.set_text(id, "niente");
    let back = from_json(&to_json(&m)).unwrap();
    assert_eq!(back.formulas.len(), 1);
    assert!(back.missing_formulas().is_empty());
}

#[test]
fn a_hostile_rendering_in_a_file_is_dropped() {
    let json = to_json(&with_formulas());
    let bad = json.replace("<path d=\\\"M1 2Z\\\"/>", "<script>alert(1)</script>");
    assert_ne!(json, bad);
    let m = from_json(&bad).unwrap();
    assert!(m.formulas.is_empty());
    assert_eq!(m.missing_formulas().len(), 2, "to be rendered again");
    assert!(!to_svg(&m).contains("<script"));
}

// ---------- Formatting and background ----------

fn lines(json: &str) -> Vec<mindmap_core::rich::Line> {
    serde_json::from_str(json).unwrap()
}

fn formatted() -> (MindMap, u64) {
    let mut m = MindMap::new("Root");
    let id = m.add_child(1, "").unwrap();
    m.set_rich_text(
        id,
        &lines(
            r#"[{"parts":[{"text":"Un "},{"text":"testo ","bold":true},{"text":"vario","bold":true,"italic":true}]},
                {"list":"Bullet","parts":[{"text":"via","strike":true},{"text":" questo"}]},
                {"list":"Number","parts":[{"text":"primo"}]},
                {"list":"Number","parts":[{"text":"secondo","underline":true}]},
                {"parts":[{"text":"fine"}]}]"#,
        ),
    );
    m.add_child(id, "Figlio").unwrap();
    (m, id)
}

#[test]
fn markdown_writes_marks_and_nests_lists() {
    let md = to_markdown(&formatted().0);
    let want = "# Root\n\n* Un **testo *vario***\n  * ~~via~~ questo\n  1. primo\n  2. <u>secondo</u>\n\n  fine\n  * Figlio\n";
    assert_eq!(md, want);
}

#[test]
fn markdown_of_a_label_that_starts_with_a_list_has_a_head() {
    let mut m = MindMap::new("Root");
    let id = m.add_child(1, "").unwrap();
    let items = r#"[{"list":"Number","parts":[{"text":"uno"}]},{"list":"Number","parts":[{"text":"due"}]}]"#;
    m.set_rich_text(id, &lines(items));
    assert_eq!(to_markdown(&m), "# Root\n\n* uno\n  2. due\n");
}

#[test]
fn svg_draws_marks_lists_and_backgrounds() {
    let (mut m, id) = formatted();
    m.nodes.get_mut(&id).unwrap().background = Some("#fff4bf".into());
    m.dark_mode = true;
    let svg = to_svg(&m);
    assert!(svg.contains("fill=\"#fff4bf\""));
    assert!(svg.contains("fill=\"#333333\" font-weight=\"700\" font-style=\"italic\">vario<"));
    assert!(svg.contains("text-decoration=\"line-through\" xml:space=\"preserve\">via<"));
    assert!(svg.contains(">•</text>") && svg.contains(">2.</text>"));
    assert!(svg.contains("font-weight:700") && svg.contains("font-weight:400"));
}

#[test]
fn files_keep_formatting_and_older_ones_still_open() {
    let (mut m, id) = formatted();
    m.nodes.get_mut(&id).unwrap().background = Some("#fff4bf".into());
    let json = to_json(&m);
    let back = from_json(&json).unwrap();
    assert_eq!(back.nodes[&id].spans, m.nodes[&id].spans);
    assert_eq!(back.nodes[&id].lists, m.nodes[&id].lists);
    assert_eq!(back.nodes[&id].background.as_deref(), Some("#fff4bf"));

    let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
    for n in old["map"]["nodes"].as_object_mut().unwrap().values_mut() {
        for key in ["underline", "strike", "spans", "lists", "background"] {
            assert!(n.as_object_mut().unwrap().remove(key).is_some());
        }
    }
    let back = from_json(&old.to_string()).unwrap();
    assert_eq!(back.nodes[&id].text, m.nodes[&id].text);
    assert!(back.nodes[&id].spans.is_empty() && back.nodes[&id].background.is_none());
}

#[test]
fn fonts_sizes_and_alignment_are_saved_and_drawn() {
    let mut m = MindMap::new("Root");
    let id = m.add_child(1, "").unwrap();
    let text = r#"[{"parts":[{"text":"Un "},{"text":"titolo","font":"Lora","size":36}]},
                   {"align":"Right","parts":[{"text":"sotto"}]}]"#;
    m.set_rich_text(id, &lines(text));
    let svg = to_svg(&m);
    assert!(svg.contains("font-family=\"&apos;Lora&apos;") || svg.contains("font-family=\"'Lora'"));
    assert!(svg.contains("font-size=\"36\"") && svg.contains("font-size=\"20\""));
    assert!(svg.contains("@font-face{font-family:'Lora'"), "embedded");
    assert!(!svg.contains("@font-face{font-family:'Pacifico'"));
    assert_eq!(to_markdown(&m), "# Root\n\n* Un titolo sotto\n");

    let json = to_json(&m);
    let back = from_json(&json).unwrap();
    assert_eq!(back.nodes[&id].spans, m.nodes[&id].spans);
    assert_eq!(back.nodes[&id].aligns, m.nodes[&id].aligns);
    assert_eq!(to_svg(&back), svg);

    // Files written before there was an alignment.
    let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
    for n in old["map"]["nodes"].as_object_mut().unwrap().values_mut() {
        assert!(n.as_object_mut().unwrap().remove("aligns").is_some());
    }
    let back = from_json(&old.to_string()).unwrap();
    assert!(back.nodes[&id].aligns.is_empty());
}

#[test]
fn the_background_of_an_aligned_caption_stays_in_its_node() {
    let mut m = MindMap::new("Root");
    let id = m.add_child(1, "").unwrap();
    let asset = m.add_asset("image/png", "AAAA", 400, 100).unwrap();
    let n = m.nodes.get_mut(&id).unwrap();
    n.image = Some(mindmap_core::NodeImage {
        asset,
        width: 400.0,
    });
    n.background = Some("#fff4bf".into());
    m.set_rich_text(
        id,
        &lines(r#"[{"align":"Left","parts":[{"text":"nota"}]}]"#),
    );
    let scene = mindmap_core::build_scene(&m);
    let n = scene.nodes.iter().find(|n| n.id == id).unwrap();
    let (b, image) = (
        n.background.as_ref().unwrap().rect,
        n.image.as_ref().unwrap().rect,
    );
    assert!(b.left() >= n.rect.left() && b.right() <= n.rect.right());
    let mindmap_core::content::Run::Text { x, .. } = &n.runs[0] else {
        panic!("a text");
    };
    assert!(
        (x - image.left()).abs() < 1.0,
        "it starts where the picture does"
    );
}

fn decorated(name: &str) -> MindMap {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "").unwrap();
    let n = m.nodes.get_mut(&a).unwrap();
    n.shape = mindmap_core::Shape::RoundedBox;
    n.fill = mindmap_core::Fill::Solid;
    n.icon = Some(mindmap_core::NodeIcon {
        name: name.into(),
        ..Default::default()
    });
    m
}

#[test]
fn fills_and_icons_are_saved_and_exported() {
    let m = decorated("star");
    let back = from_json(&to_json(&m)).unwrap();
    assert_eq!(back.nodes[&2].icon, m.nodes[&2].icon);
    let svg = to_svg(&back);
    let color = m.color_of(2);
    assert!(svg.contains(&format!("rx=\"14\" fill=\"{color}\"")));
    assert!(svg.contains(&mindmap_core::icons::find("star").unwrap().body()));
    assert!(to_markdown(&m).contains("* (star)"));
    assert!(!to_opml(&m).contains("star"));
    // The file names the icon, it does not hold its drawing.
    assert!(!to_json(&m).contains("<path"));
}

#[test]
fn older_files_have_no_fills_and_icons() {
    let mut v: serde_json::Value = serde_json::from_str(&to_json(&decorated("star"))).unwrap();
    for n in v["map"]["nodes"].as_object_mut().unwrap().values_mut() {
        n.as_object_mut().unwrap().remove("fill");
        n.as_object_mut().unwrap().remove("icon");
    }
    let old = from_json(&v.to_string()).unwrap();
    assert_eq!(old.nodes[&2].fill, mindmap_core::Fill::None);
    assert!(old.nodes[&2].icon.is_none());
}

#[test]
fn an_unknown_icon_is_a_dashed_square_and_keeps_its_name() {
    let m = from_json(&to_json(&decorated("<b>\nnew"))).unwrap();
    assert_eq!(m.nodes[&2].icon.as_ref().unwrap().name, "<b>\nnew");
    let svg = to_svg(&m);
    assert!(svg.contains("stroke-dasharray=\"3 4\"") && !svg.contains("<b>"));
    assert!(to_markdown(&m).contains("* (<b> new)\n"));
}

fn annotated(note: &str, web: &str) -> MindMap {
    let mut m = MindMap::new("Root");
    let a = m.add_child(1, "A").unwrap();
    m.add_child(a, "B").unwrap();
    for id in [1, a] {
        m.set_note(id, Some(note.into()));
        m.set_web(id, Some(web.into()));
    }
    m
}

#[test]
fn notes_and_addresses_are_saved_and_older_files_have_none() {
    let m = annotated("One\n\ntwo", "https://example.org");
    let back = from_json(&to_json(&m)).unwrap();
    assert_eq!(back.nodes[&2].note, m.nodes[&2].note);
    assert_eq!(back.nodes[&2].web, m.nodes[&2].web);
    let mut v: serde_json::Value = serde_json::from_str(&to_json(&m)).unwrap();
    for n in v["map"]["nodes"].as_object_mut().unwrap().values_mut() {
        n.as_object_mut().unwrap().remove("note");
        n.as_object_mut().unwrap().remove("web");
    }
    let old = from_json(&v.to_string()).unwrap();
    assert!(old.nodes[&2].note.is_none() && old.nodes[&2].web.is_none());
}

#[test]
fn opml_keeps_notes_and_addresses() {
    let m = annotated("a > b, \"c\" & <d>\n\tlast &#10;", "https://e.org/?a=1&b=2");
    let back = from_opml(&to_opml(&m)).unwrap();
    assert_eq!(back.nodes.len(), 3);
    for id in [1, 2] {
        assert_eq!(back.nodes[&id].note, m.nodes[&id].note);
        assert_eq!(back.nodes[&id].web, m.nodes[&id].web);
    }
    // As other programs write it, with a bare `>`.
    let other = "<opml version=\"2.0\"><body><outline _note=\"x > y&#xA;z\" \
                 text=\"One\"><outline text=\"It's\" type=\"link\" url=\"http://e.org\"/>\
                 </outline></body></opml>";
    let m = from_opml(other).unwrap();
    assert_eq!(m.nodes[&1].text, "One");
    assert_eq!(m.nodes[&1].note.as_deref(), Some("x > y\nz"));
    assert_eq!(m.nodes[&2].text, "It's");
    assert_eq!(m.nodes[&2].web.as_deref(), Some("http://e.org"));
}

#[test]
fn markdown_links_the_text_and_quotes_the_note() {
    let md = to_markdown(&annotated("One\n\ntwo", "https://e.org/a_(b)"));
    assert!(md.starts_with("# [Root](<https://e.org/a_(b)>)\n\n> One\n>\n> two\n\n* "));
    assert!(md.contains("* [A](<https://e.org/a_(b)>)\n  > One\n  >\n  > two\n  * B\n"));
    assert!(!to_outline(&annotated("One", "https://e.org")).contains("One"));
}

#[test]
fn svg_links_only_addresses_that_can_be_opened() {
    let svg = to_svg(&annotated("a <b>", "https://e.org/?a&b"));
    assert!(svg.contains("<a href=\"https://e.org/?a&amp;b\""));
    assert!(svg.contains("<title>a &lt;b&gt;</title>"));
    let odd = annotated("x", "javascript:alert(1)");
    assert!(!to_svg(&odd).contains("<a "));
    assert!(!to_markdown(&odd).contains("javascript"));
}

#[test]
fn the_width_of_a_text_is_saved_and_drawn_in_the_svg() {
    let mut m = MindMap::new("Root");
    let text = "the quick brown fox jumps over the lazy dog";
    let id = m.add_child(1, text).unwrap();
    // Files without a chosen width stay as they were.
    assert!(!to_json(&m).contains("\"wrap\""));
    assert!(to_svg(&m).contains(text));
    let most = mindmap_core::build_scene(&m)
        .nodes
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .wrap
        .clone()
        .unwrap()
        .most;
    assert!(m.set_text_width(id, Some(most / 2.0)));
    let back = from_json(&to_json(&m)).unwrap();
    assert_eq!(back.nodes[&id].wrap, m.nodes[&id].wrap);
    // The SVG has the lines as they are on the canvas.
    let svg = to_svg(&back);
    assert!(!svg.contains(text));
    assert!(svg.contains("the quick"));
}

#[test]
fn the_canvas_is_saved_and_exported_and_checked_when_read() {
    use mindmap_core::Pattern;
    let mut m = MindMap::new("Root");
    let plain = to_svg(&m);
    assert!(plain.contains("fill=\"#ffffff\"") && !plain.contains("<pattern"));
    // A file from before has neither of the two.
    let json = to_json(&m);
    assert!(!json.contains("\"canvas\""));
    let older = json.replace("\"pattern\": \"None\",", "");
    assert_ne!(older, json);
    assert_eq!(to_svg(&from_json(&older).unwrap()), plain);

    assert!(m.set_canvas(Some("#1b2740".into()), Pattern::Dots));
    let json = to_json(&m);
    let back = from_json(&json).unwrap();
    assert_eq!((back.canvas.as_deref(), back.pattern), (Some("#1b2740"), Pattern::Dots));
    let svg = to_svg(&back);
    assert!(svg.contains("fill=\"#1b2740\"") && svg.contains("url(#canvas)"));
    assert!(svg.contains("fill=\"#eceff4\""), "the text turns light");

    let damaged = json.replace("#1b2740", "url(x)");
    assert_eq!(from_json(&damaged).unwrap().canvas, None);
}

#[test]
fn the_theme_is_saved_by_name_and_older_files_are_classic() {
    use mindmap_core::theme::{CLASSIC, THEMES};
    let mut m = sample();
    assert!(!to_json(&m).contains("\"theme\""), "as in older files");
    assert_eq!(from_json(&to_json(&m)).unwrap().theme, CLASSIC);

    m.set_theme("Harbour").unwrap();
    let json = to_json(&m);
    let back = from_json(&json).unwrap();
    assert_eq!(back.theme, "Harbour");
    let svg = to_svg(&back);
    assert!(svg.contains(THEMES[2].canvas.unwrap()) && svg.contains(THEMES[2].branches[0]));

    // One from a newer version: the colours stay, and so does the name.
    let mut newer = from_json(&json.replace("Harbour", "Nebula")).unwrap();
    assert_eq!(to_svg(&newer), svg);
    assert!(to_json(&newer).contains("\"Nebula\""));
    let id = newer.add_central_idea("More");
    assert_eq!(newer.nodes[&id].color.as_deref(), Some(THEMES[0].central[0]));
}

#[test]
fn the_shadows_are_saved_and_exported() {
    use mindmap_core::Shadows;
    let mut m = sample();
    let plain = to_svg(&m);
    assert!(!plain.contains("<filter") && !plain.contains("filter="));
    // A file from before lacks the choice.
    let json = to_json(&m);
    let older = json.replace("\"shadows\": \"None\",", "");
    assert_ne!(older, json);
    assert_eq!(to_svg(&from_json(&older).unwrap()), plain);

    m.set_shadows(Shadows::Soft);
    let back = from_json(&to_json(&m)).unwrap();
    assert_eq!(back.shadows, Shadows::Soft);
    let svg = to_svg(&back);
    // The frame of the central idea is drawn twice: its shadow, then itself.
    assert_eq!(svg.matches("<filter id=\"shade-n1\"").count(), 1);
    assert_eq!(svg.matches("filter=\"url(#shade-n1)\"").count(), 1);
    let shadow = svg.find("url(#shade-n1)").unwrap();
    assert!(shadow < svg.find("stroke-width=\"8\"").unwrap());
    assert_eq!(to_markdown(&back), to_markdown(&sample()));
    assert_eq!(to_opml(&back), to_opml(&sample()));
}

#[test]
fn labels_of_branches_are_in_the_file_and_in_every_export() {
    let mut m = sample();
    m.set_label(2, Some("has <a> \"core\"".into()));
    m.nodes.get_mut(&2).unwrap().font = "Lora".into();
    let file = to_json(&m);
    assert_eq!(from_json(&file).unwrap().nodes[&2].label, m.nodes[&2].label);
    // A file without labels does not even name them.
    assert!(!to_json(&sample()).contains("\"label\""));

    let svg = to_svg(&m);
    assert!(svg.contains("<path id=\"label-2\" d=\"M"));
    assert!(svg.contains("<textPath href=\"#label-2\" startOffset=\"50%\">has &lt;a&gt; &quot;core&quot;</textPath>"));
    assert!(svg.contains("font-family:'Lora';font-weight:400"));

    assert!(to_markdown(&m).contains("\n* *(has <a> \"core\")* Nucleus\n"));
    assert!(!to_outline(&m).contains("core"));
    let back = from_opml(&to_opml(&m)).unwrap();
    assert_eq!(back.nodes[&2].label, m.nodes[&2].label);
    assert!(back.nodes[&1].label.is_none() && back.nodes[&3].label.is_none());
}

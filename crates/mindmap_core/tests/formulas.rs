use mindmap_core::content::{self, Formula, Run, Segment};
use mindmap_core::*;

/// A drawing `w` wide, `up` above and `down` below the baseline.
fn svg(w: u32, up: u32, down: u32) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"2ex\" role=\"img\" viewBox=\"0 -{up} {w} {}\" \
         style=\"vertical-align: -1ex;\"><g stroke=\"currentColor\" fill=\"currentColor\" stroke-width=\"0\" \
         transform=\"scale(1,-1)\"><g data-mml-node=\"math\"><path data-c=\"78\" d=\"M52 289Q59 331 106 386Z\"/></g></g></svg>",
        up + down
    )
}

fn text(t: &str) -> Segment {
    Segment::Text(t.into())
}
fn formula(tex: &str, display: bool) -> Formula {
    Formula {
        tex: tex.into(),
        display,
    }
}

#[test]
fn a_label_splits_in_text_and_formulas() {
    assert_eq!(
        content::parse(r"Area \(\pi r^2\) del cerchio"),
        vec![vec![
            text("Area "),
            Segment::Formula(formula(r"\pi r^2", false)),
            text(" del cerchio")
        ]]
    );
    // Alone on its line, blanks aside, it takes the large style.
    assert_eq!(
        content::parse("Energia\n \\( E = mc^2 \\) "),
        vec![
            vec![text("Energia")],
            vec![Segment::Formula(formula("E = mc^2", true))]
        ]
    );
    assert_eq!(content::formulas(r"\(a\)\(b\)").len(), 2);
}

#[test]
fn text_that_is_not_a_formula_stays_as_it_is() {
    for t in [
        "da 5$ a 10$",
        r"aperta \(x + 1",
        r"vuota \(  \) qui",
        "su due \\(x",
        r"f(x) e \) da sola",
        r"C:\\(dir\\)",
        r"fine \",
        "citt\u{e0} \u{1f600}",
    ] {
        assert!(content::formulas(t).is_empty(), "{t}");
        assert_eq!(content::parse(t), vec![vec![text(t)]]);
    }
    assert!(content::formulas("\\(x\ny\\)").is_empty(), "one line only");
}

#[test]
fn a_latex_line_break_does_not_close_the_formula() {
    let t = r"\(\begin{matrix}(a\\(b)\\)\end{matrix}\)";
    assert_eq!(
        content::formulas(t),
        vec![formula(r"\begin{matrix}(a\\(b)\\)\end{matrix}", true)]
    );
}

#[test]
fn rendering_is_measured_and_rebuilt_without_notes() {
    let r = FormulaRender::from_svg(&svg(2000, 700, 300)).unwrap();
    assert_eq!((r.width, r.ascent, r.depth), (2000.0, 700.0, 300.0));
    assert_eq!(
        &*r.body,
        "<g stroke=\"currentColor\" fill=\"currentColor\" stroke-width=\"0\" transform=\"scale(1,-1)\">\
         <g><path d=\"M52 289Q59 331 106 386Z\"/></g></g>"
    );
    assert_eq!(
        r.clone().checked(),
        Some(r),
        "checking twice changes nothing"
    );
}

#[test]
fn stretchy_parts_and_fallback_letters_are_accepted() {
    let s = "<svg viewBox=\"0 -750 900 950\"><svg width=\"10\" height=\"7\" x=\"3\" y=\"-3\" viewBox=\"1 -3 10 7\">\
             <path d=\"M0 0\"/></svg><line x1=\"1\" y1=\"2\" x2=\"3\" y2=\"4\" stroke-width=\"67\"/>\
             <text font-size=\"884px\" font-family=\"serif\">\u{e0} &lt;&amp;</text></svg>";
    let r = FormulaRender::from_svg(s).unwrap();
    assert!(r.body.contains("&lt;&amp;</text>"));
}

#[test]
fn anything_but_a_plain_drawing_is_refused() {
    let wrap = |inner: &str| format!("<svg viewBox=\"0 -1 2 2\">{inner}</svg>");
    assert!(FormulaRender::from_svg(&wrap("<g/>")).is_some());
    for bad in [
        "<script>alert(1)</script>",
        "<foreignObject><p>x</p></foreignObject>",
        "<a href=\"javascript:alert(1)\"><g/></a>",
        "<image href=\"http://example.com/x.png\"/>",
        "<style>*{}</style>",
        "<!-- x --><g/>",
        "<g fill=\"url(#a)\"/>",
        "<g fill=\"URL(http://example.com)\"/>",
        "<g fill='red'/>",
        "<g><path></g></path>",
        "<g>",
        "</g>",
        "loose text",
        "<text>&nbsp;</text>",
        "<text>a > b</text>",
        "<g fill=\"a>b\"/>",
        "<G/>",
        "<",
    ] {
        assert!(FormulaRender::from_svg(&wrap(bad)).is_none(), "{bad}");
    }
    // Event handlers are dropped with every other unknown attribute.
    let r = FormulaRender::from_svg(&wrap("<g onclick=\"alert(1)\" id=\"x\"/>")).unwrap();
    assert_eq!(&*r.body, "<g/>");
    for bad in [
        "",
        "\u{e0}>",
        "<svg></svg>",
        "<svg viewBox=\"0 0 NaN 1\"></svg>",
        "<svg viewBox=\"0 0 0 1\"></svg>",
        "<svg viewBox=\"0 0 1e30 1\"></svg>",
        "<svg viewBox=\"0 0 1\"></svg>",
        "<svg viewBox=\"0 0 1 1\"/>",
        "<p>x</p>",
    ] {
        assert!(FormulaRender::from_svg(bad).is_none(), "{bad}");
    }
    let deep = wrap(&("<g>".repeat(5000) + &"</g>".repeat(5000)));
    assert!(FormulaRender::from_svg(&deep).is_none());
}

fn with_label(label: &str) -> (MindMap, u64) {
    let mut m = MindMap::new("Root");
    let id = m.add_child(1, label).unwrap();
    (m, id)
}

#[test]
fn layout_uses_the_measures_of_the_rendering() {
    let (mut m, id) = with_label(r"\(x\)");
    let f = formula("x", true);
    assert_eq!(m.missing_formulas(), vec![f.clone()]);
    assert!(m.add_formula(&f, &svg(1000, 700, 300)));
    assert!(m.missing_formulas().is_empty());
    let small = layout::layout(&m)[&id];
    assert!(m.add_formula(&f, &svg(20000, 3000, 2000)));
    let big = layout::layout(&m)[&id];
    // At size 20 the drawing is 440 wide and 110 tall.
    assert!(big.w > 440.0 && big.w < 480.0, "{}", big.w);
    assert!(big.h > 110.0 && big.h < 140.0, "{}", big.h);
    assert!(big.h > small.h);
}

#[test]
fn runs_follow_each_other_inside_the_node() {
    let label = r"Area \(\pi r^2\) del cerchio";
    for shape in [
        Shape::None,
        Shape::RoundedBox,
        Shape::Cloud,
        Shape::Bubble,
        Shape::Marker,
    ] {
        let (mut m, id) = with_label(label);
        m.nodes.get_mut(&id).unwrap().shape = shape;
        m.add_formula(&formula(r"\pi r^2", false), &svg(1500, 900, 200));
        let scene = build_scene(&m);
        let n = scene.nodes.iter().find(|n| n.id == id).unwrap();
        let [Run::Text {
            x: x0,
            y: y0,
            text: first,
            ..
        }, Run::Formula {
            x: x1,
            y: y1,
            scale,
            key,
        }, Run::Text {
            x: x2, text: last, ..
        }] = &n.runs[..]
        else {
            panic!("three runs, got {:?}", n.runs);
        };
        assert_eq!((first.as_str(), last.as_str()), ("Area ", "del cerchio"));
        assert!(m.formulas.contains_key(key));
        assert_eq!(y0, y1, "one baseline");
        let w = |t: &str| fonts::text_width(t, "Open Sans", false, 20.0);
        assert!((x1 - x0 - w("Area ")).abs() < 0.01);
        // The blank before "del" is kept as distance.
        assert!((x2 - x1 - 1500.0 * scale - w(" ")).abs() < 0.01);
        assert!(*x0 >= n.rect.left() && x2 + w(last) <= n.rect.right());
        assert!(y1 - 900.0 * scale >= n.rect.top() && y1 + 200.0 * scale <= n.rect.bottom());
    }
}

#[test]
fn plain_labels_have_no_runs_and_unrendered_formulas_show_their_source() {
    let (m, id) = with_label(r"vedi \(x^2\)");
    let scene = build_scene(&m);
    assert!(scene.nodes[0].runs.is_empty());
    let n = scene.nodes.iter().find(|n| n.id == id).unwrap();
    assert!(matches!(&n.runs[1], Run::Text { text, .. } if text == r"\(x^2\)"));
}

#[test]
fn a_caption_with_a_formula_sits_under_the_picture() {
    let (mut m, id) = with_label(r"\(x\)");
    m.add_formula(&formula("x", true), &svg(1000, 3000, 2000));
    let asset = m.add_asset("image/png", "AAAA", 200, 100).unwrap();
    m.set_node_image(id, asset, Some(200.0));
    let scene = build_scene(&m);
    let n = scene.nodes.iter().find(|n| n.id == id).unwrap();
    let img = n.image.as_ref().unwrap().rect;
    let Run::Formula { y, scale, .. } = &n.runs[0] else {
        panic!("a formula");
    };
    assert!(y - 3000.0 * scale >= img.bottom());
    assert!(y + 2000.0 * scale <= n.rect.bottom());
}

#[test]
fn equal_formulas_are_stored_once_and_unused_ones_pruned() {
    let (mut m, id) = with_label(r"a \(x\)");
    m.add_child(1, r"b \(x\)");
    assert_eq!(m.missing_formulas().len(), 1);
    m.add_formula(&formula("x", false), &svg(1000, 700, 0));
    // The large style is another drawing.
    m.add_child(1, r"\(x\)");
    assert_eq!(m.missing_formulas(), vec![formula("x", true)]);
    m.delete(id);
    m.prune_formulas();
    assert_eq!(m.formulas.len(), 1);
    let b = *m.nodes[&1].children.first().unwrap();
    m.set_text(b, "b");
    m.prune_formulas();
    assert!(m.formulas.is_empty());
}

#[test]
fn maps_saved_before_formulas_existed_still_load() {
    let mut v = serde_json::to_value(MindMap::new("Root")).unwrap();
    v.as_object_mut().unwrap().remove("formulas").unwrap();
    let m: MindMap = serde_json::from_value(v).unwrap();
    assert!(m.formulas.is_empty());
}

/// Real output of the formula renderer, as the UI sends it.
#[test]
fn real_renderings_pass_the_check() {
    let samples: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("fixtures/mathjax.json")).unwrap();
    assert!(samples.len() > 8);
    for s in samples {
        let tex = s["tex"].as_str().unwrap();
        let svg = s["svg"].as_str().unwrap();
        let r = FormulaRender::from_svg(svg).unwrap_or_else(|| panic!("refused: {tex}"));
        assert!(r.width > 100.0 && r.ascent > 0.0, "{tex}");
        // Every outline survives, and so do the stretched parts.
        for tag in ["<path", "<svg", "<line", "<rect", "<text"] {
            let root = usize::from(tag == "<svg");
            assert_eq!(
                r.body.matches(tag).count() + root,
                svg.matches(tag).count(),
                "{tag} in {tex}"
            );
        }
        assert!(!r.body.contains("data-") && !r.body.contains("style"));
    }
}

use mindmap_api::Session;
use serde_json::{json, Value};

fn add(s: &mut Session, parent: u64, text: &str) -> u64 {
    s.invoke("add_child", &json!({"parent": parent, "text": text}))
        .unwrap()["new_id"]
        .as_u64()
        .unwrap()
}

fn count(st: &Value) -> usize {
    st["nodes"].as_array().unwrap().len()
}

#[test]
fn neighbour_starts_at_the_centre_and_changes_nothing() {
    let mut s = Session::new("Root");
    let a = add(&mut s, 1, "A");
    let r = s
        .invoke("neighbour", &json!({"id": null, "direction": "Up"}))
        .unwrap();
    assert_eq!(r["id"], 1);
    let revision = s.doc.revision();
    let r = s
        .invoke("neighbour", &json!({"id": 1, "direction": "Right"}))
        .unwrap();
    assert_eq!(r["id"], a);
    let r = s
        .invoke("neighbour", &json!({"id": a, "direction": "Right"}))
        .unwrap();
    assert!(r["id"].is_null());
    assert_eq!(s.doc.revision(), revision);
    assert!(s
        .invoke("neighbour", &json!({"id": 1, "direction": "Sideways"}))
        .is_err());
}

#[test]
fn order_and_side_are_one_undo_step_and_none_when_nothing_moves() {
    let mut s = Session::new("Root");
    let a = add(&mut s, 1, "A");
    let a1 = add(&mut s, a, "A1");
    let a2 = add(&mut s, a, "A2");
    let revision = s.doc.revision();
    s.invoke("reorder", &json!({"id": a1, "direction": "Up"}))
        .unwrap();
    s.invoke("set_side", &json!({"id": a, "side": "Right"}))
        .unwrap();
    s.invoke("set_side", &json!({"id": a1, "side": "Left"}))
        .unwrap();
    assert_eq!(s.doc.revision(), revision);
    s.invoke("reorder", &json!({"id": a1, "direction": "Down"}))
        .unwrap();
    assert_eq!(s.doc.map.nodes[&a].children, [a2, a1]);
    s.invoke("undo", &json!({})).unwrap();
    assert_eq!(s.doc.revision(), revision);
    assert!(s
        .invoke("reorder", &json!({"id": a, "direction": "Left"}))
        .is_err());
    assert!(s
        .invoke("reorder", &json!({"id": 99, "direction": "Up"}))
        .is_err());
    assert!(s
        .invoke("set_side", &json!({"id": a, "side": "Top"}))
        .is_err());
}

#[test]
fn copy_paste_between_maps_is_one_undo_step() {
    let mut s = Session::new("Root");
    let a = add(&mut s, 1, "A");
    add(&mut s, a, "two\nlines");
    let revision = s.doc.revision();
    let copy = s.invoke("copy_branch", &json!({"id": a})).unwrap();
    assert_eq!(copy["text"], "A\n\ttwo lines\n");
    assert_eq!(s.doc.revision(), revision);

    let mut t = Session::new("Other");
    let st = t
        .invoke("paste_branch", &json!({"json": copy["json"], "parent": 1}))
        .unwrap();
    assert_eq!(count(&st), 3);
    let new = st["new_id"].as_u64().unwrap();
    assert_eq!(t.doc.map.nodes[&new].text, "A");
    let st = t.invoke("undo", &json!({})).unwrap();
    assert_eq!(count(&st), 1);
    let st = t
        .invoke(
            "paste_branch",
            &json!({"json": copy["json"], "parent": null}),
        )
        .unwrap();
    assert_eq!(st["roots"].as_array().unwrap().len(), 2);
    assert!(t
        .invoke("paste_branch", &json!({"json": copy["json"], "parent": 99}))
        .is_err());
}

#[test]
fn the_first_central_idea_is_copied_but_not_cut() {
    let mut s = Session::new("Root");
    let a = add(&mut s, 1, "A");
    assert!(s.invoke("copy_branch", &json!({"id": 1})).is_ok());
    assert!(s
        .invoke("copy_branch", &json!({"id": 1, "cut": true}))
        .is_err());
    assert!(s
        .invoke("copy_branch", &json!({"id": a, "cut": true}))
        .is_ok());
    assert!(s.invoke("copy_branch", &json!({"id": 99})).is_err());
}

#[test]
fn duplicate_selects_the_copy() {
    let mut s = Session::new("Root");
    let a = add(&mut s, 1, "A");
    let st = s.invoke("duplicate", &json!({"id": a})).unwrap();
    assert_eq!(count(&st), 3);
    assert_ne!(st["new_id"], a);
    assert!(s.invoke("duplicate", &json!({"id": 99})).is_err());
}

#[test]
fn unsafe_or_broken_clipboard_content_changes_nothing() {
    let mut s = Session::new("Root");
    let a = add(&mut s, 1, "A");
    let copy = s.invoke("copy_branch", &json!({"id": a})).unwrap();
    let good: Value = serde_json::from_str(copy["json"].as_str().unwrap()).unwrap();
    let node = a.to_string();
    let mut bad = vec!["garbage".to_string(), "{}".to_string()];
    for (key, value) in [
        ("color", json!("red\" onload=\"x")),
        ("background", json!("#12")),
        ("dx", json!(1e300)),
        ("children", json!([a])),
    ] {
        let mut v = good.clone();
        v["map"]["nodes"][&node][key] = value;
        bad.push(v.to_string());
    }
    let mut v = good.clone();
    v["map"]["assets"] = json!({"1": {"mime": "image/png", "data": "\"><script>", "w": 1, "h": 1}});
    bad.push(v.to_string());

    let revision = s.doc.revision();
    for json in bad {
        assert!(
            s.invoke("paste_branch", &json!({"json": json, "parent": 1}))
                .is_err(),
            "{json}"
        );
    }
    assert_eq!(s.doc.revision(), revision);
    assert_eq!(s.doc.map.nodes.len(), 2);
}

#[test]
fn formulas_travel_with_a_branch_only_as_plain_drawings() {
    let mut s = Session::new("Root");
    let a = add(&mut s, 1, "\\(x\\)");
    let key = s.doc.map.missing_formulas()[0].key();
    s.invoke(
        "store_formulas",
        &json!({"formulas": [{"tex": "x", "display": s.doc.map.missing_formulas()[0].display,
            "svg": "<svg viewBox=\"0 -700 1500 900\"><path d=\"M1 2Z\"/></svg>"}]}),
    )
    .unwrap();
    assert!(s.doc.map.formulas.contains_key(&key));
    let copy = s.invoke("copy_branch", &json!({"id": a})).unwrap();
    let json = copy["json"].as_str().unwrap();

    let mut t = Session::new("Other");
    t.invoke("paste_branch", &json!({"json": json, "parent": 1}))
        .unwrap();
    assert!(t.doc.map.formulas.contains_key(&key));

    let mut v: Value = serde_json::from_str(json).unwrap();
    v["map"]["formulas"][&key]["body"] = json!("<script>alert(1)</script>");
    let mut u = Session::new("Other");
    u.invoke(
        "paste_branch",
        &json!({"json": v.to_string(), "parent": 1}),
    )
    .unwrap();
    assert!(u.doc.map.formulas.is_empty());
    assert_eq!(u.doc.map.missing_formulas().len(), 1);
}

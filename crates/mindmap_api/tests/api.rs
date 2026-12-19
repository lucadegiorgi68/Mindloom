use mindmap_api::Session;
use serde_json::json;

#[test]
fn full_editing_flow_with_undo() {
    let mut s = Session::new("Root");
    let r = s
        .invoke("add_child", &json!({"parent": 1, "text": "A"}))
        .unwrap();
    let a = r["new_id"].as_u64().unwrap();
    s.invoke("add_sibling", &json!({"id": a, "text": "B"}))
        .unwrap();
    assert_eq!(
        s.invoke("state", &json!({})).unwrap()["scene"]["nodes"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    s.invoke("set_text", &json!({"id": a, "text": "Alpha"}))
        .unwrap();
    s.invoke("undo", &json!({})).unwrap();
    let st = s.invoke("state", &json!({})).unwrap();
    assert!(st["scene"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["text"] == "A"));
    assert_eq!(st["can_redo"], true);
}

#[test]
fn errors_are_reported_not_panics() {
    let mut s = Session::new("Root");
    assert!(s.invoke("delete", &json!({"id": 1})).is_err());
    assert!(s.invoke("add_sibling", &json!({"id": 1})).is_err());
    assert!(s
        .invoke("set_color", &json!({"id": 1, "color": "red"}))
        .is_err());
    assert!(s
        .invoke("set_shape", &json!({"id": 1, "shape": "Nope"}))
        .is_err());
    assert!(s.invoke("export", &json!({"format": "exe"})).is_err());
    assert!(s.invoke("bogus", &json!({})).is_err());
    assert!(s.invoke("add_child", &json!({})).is_err());
}

#[test]
fn save_and_load_roundtrip() {
    let mut s = Session::new("Root");
    s.invoke("add_child", &json!({"parent": 1, "text": "A"}))
        .unwrap();
    let saved = s.invoke("save_json", &json!({})).unwrap()["data"]
        .as_str()
        .unwrap()
        .to_string();
    let mut t = Session::new("Other");
    let st = t.invoke("load_json", &json!({"json": saved})).unwrap();
    assert_eq!(st["title"], "Root");
    assert_eq!(st["can_undo"], false);
    assert!(t.invoke("load_json", &json!({"json": "garbage"})).is_err());
}

#[test]
fn clean_up_resets_manual_moves() {
    let mut s = Session::new("Root");
    let a = s
        .invoke("add_child", &json!({"parent": 1, "text": "A"}))
        .unwrap()["new_id"]
        .as_u64()
        .unwrap();
    let before = s.invoke("state", &json!({})).unwrap()["scene"]["nodes"][1]["rect"]["cy"]
        .as_f64()
        .unwrap();
    s.invoke("move_node", &json!({"id": a, "dx": 40, "dy": 90}))
        .unwrap();
    s.invoke("clean_up", &json!({})).unwrap();
    let after = s.invoke("state", &json!({})).unwrap()["scene"]["nodes"][1]["rect"]["cy"]
        .as_f64()
        .unwrap();
    assert_eq!(before, after);
}

#[test]
fn clean_up_with_a_new_order_is_one_undo_step() {
    let mut s = Session::new("Root");
    let mut add = |text: &str| {
        s.invoke("add_child", &json!({"parent": 1, "text": text}))
            .unwrap()["new_id"]
            .as_u64()
            .unwrap()
    };
    // A and C are on the right side, B on the left.
    let (a, _, _) = (add("A"), add("B"), add("C"));
    s.invoke("move_node", &json!({"id": a, "dx": 0, "dy": 600}))
        .unwrap();
    let order = |s: &mut Session| {
        let out = s.invoke("export", &json!({"format": "markdown"})).unwrap();
        let md = out["data"].as_str().unwrap();
        md.find("A").unwrap() < md.find("C").unwrap()
    };
    assert!(order(&mut s));
    s.invoke("clean_up", &json!({})).unwrap();
    assert!(!order(&mut s));
    s.invoke("undo", &json!({})).unwrap();
    assert!(order(&mut s));
    let st = s.invoke("state", &json!({})).unwrap();
    let node = |id: u64| {
        let nodes = st["scene"]["nodes"].as_array().unwrap();
        nodes.iter().find(|n| n["id"] == id).unwrap()["rect"]["cy"]
            .as_f64()
            .unwrap()
    };
    assert!(node(a) > node(a + 2), "the move by hand is back");
}

#[test]
fn font_changes_are_validated_and_listed() {
    let mut s = Session::new("Root");
    let st = s.invoke("state", &json!({})).unwrap();
    assert_eq!(st["fonts"].as_array().unwrap().len(), 7);
    assert_eq!(st["fonts"][0]["name"], "Open Sans");
    let st = s
        .invoke("set_format", &json!({"id": 1, "font": "Caveat"}))
        .unwrap();
    assert_eq!(st["scene"]["nodes"][0]["font"], "Caveat");
    assert_eq!(st["nodes"][0]["font"], "Caveat");
    assert!(s
        .invoke("set_format", &json!({"id": 1, "font": "Wingdings"}))
        .is_err());
    // A rejected change must not touch the document or the history.
    assert_eq!(
        s.invoke("state", &json!({})).unwrap()["scene"]["nodes"][0]["font"],
        "Caveat"
    );
    s.invoke("undo", &json!({})).unwrap();
    assert_eq!(
        s.invoke("state", &json!({})).unwrap()["scene"]["nodes"][0]["font"],
        "Open Sans"
    );
}

#[test]
fn link_commands_create_edit_delete_and_undo() {
    let mut s = Session::new("Root");
    let a = s
        .invoke("add_child", &json!({"parent": 1, "text": "A"}))
        .unwrap()["new_id"]
        .as_u64()
        .unwrap();
    let b = s
        .invoke("add_child", &json!({"parent": 1, "text": "B"}))
        .unwrap()["new_id"]
        .as_u64()
        .unwrap();
    let st = s.invoke("add_link", &json!({"from": a, "to": b})).unwrap();
    let lid = st["new_link"].as_u64().unwrap();
    assert_eq!(st["scene"]["links"].as_array().unwrap().len(), 1);
    assert_eq!(st["scene"]["links"][0]["arrow"], "End");
    let st = s
        .invoke(
            "set_link",
            &json!({"id": lid, "style": "Dashed", "arrow": "Both", "color": "#00aa55"}),
        )
        .unwrap();
    let l = &st["scene"]["links"][0];
    assert_eq!(
        (l["style"].clone(), l["arrow"].clone(), l["color"].clone()),
        (json!("Dashed"), json!("Both"), json!("#00aa55"))
    );
    assert_eq!(l["arrow_start"].as_array().unwrap().len(), 4);
    // Partial updates leave the other fields alone.
    let st = s
        .invoke("set_link", &json!({"id": lid, "arrow": "None"}))
        .unwrap();
    assert_eq!(st["scene"]["links"][0]["style"], "Dashed");
    s.invoke("undo", &json!({})).unwrap();
    assert_eq!(
        s.invoke("state", &json!({})).unwrap()["scene"]["links"][0]["arrow"],
        "Both"
    );
    let st = s.invoke("delete_link", &json!({"id": lid})).unwrap();
    assert!(st["scene"]["links"].as_array().unwrap().is_empty());
    s.invoke("undo", &json!({})).unwrap();
    assert_eq!(
        s.invoke("state", &json!({})).unwrap()["scene"]["links"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn bad_link_commands_are_errors_and_leave_no_history() {
    let mut s = Session::new("Root");
    let a = s
        .invoke("add_child", &json!({"parent": 1, "text": "A"}))
        .unwrap()["new_id"]
        .as_u64()
        .unwrap();
    assert!(s.invoke("add_link", &json!({"from": a, "to": a})).is_err());
    assert!(s.invoke("add_link", &json!({"from": a, "to": 99})).is_err());
    assert!(s.invoke("add_link", &json!({"from": a})).is_err());
    let lid = s.invoke("add_link", &json!({"from": a, "to": 1})).unwrap()["new_link"]
        .as_u64()
        .unwrap();
    assert!(s.invoke("add_link", &json!({"from": a, "to": 1})).is_err());
    assert!(s
        .invoke("set_link", &json!({"id": lid, "style": "Wavy"}))
        .is_err());
    assert!(s
        .invoke("set_link", &json!({"id": lid, "arrow": "Sideways"}))
        .is_err());
    assert!(s
        .invoke("set_link", &json!({"id": lid, "color": "blue"}))
        .is_err());
    assert!(s
        .invoke("set_link", &json!({"id": 4242, "style": "Solid"}))
        .is_err());
    assert!(s.invoke("delete_link", &json!({"id": 4242})).is_err());
    // Still just the one link, still undoable back to zero in one step.
    s.invoke("undo", &json!({})).unwrap();
    assert!(s.invoke("state", &json!({})).unwrap()["scene"]["links"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn set_link_bends_and_reconnects() {
    let mut s = Session::new("Root");
    let a = s
        .invoke("add_child", &json!({"parent": 1, "text": "A"}))
        .unwrap()["new_id"]
        .as_u64()
        .unwrap_or(2);
    let b = s
        .invoke("add_child", &json!({"parent": 1, "text": "B"}))
        .unwrap()["new_id"]
        .as_u64()
        .unwrap_or(3);
    let c = s
        .invoke("add_child", &json!({"parent": 1, "text": "C"}))
        .unwrap()["new_id"]
        .as_u64()
        .unwrap_or(4);
    let l = s.invoke("add_link", &json!({"from": a, "to": b})).unwrap()["new_link"]
        .as_u64()
        .unwrap();
    let st = s
        .invoke("set_link", &json!({"id": l, "bend": -0.6}))
        .unwrap();
    assert!((st["scene"]["links"][0]["bend"].as_f64().unwrap() + 0.6).abs() < 1e-6);
    let st = s
        .invoke("set_link", &json!({"id": l, "from": a, "to": c}))
        .unwrap();
    assert_eq!(st["scene"]["links"][0]["to"].as_u64().unwrap(), c);
    assert!(s
        .invoke("set_link", &json!({"id": l, "from": a, "to": a}))
        .is_err());
    assert!(
        s.invoke("set_link", &json!({"id": l, "from": a})).is_err(),
        "both ends are required"
    );
    s.invoke("undo", &json!({})).unwrap();
    let st = s.invoke("state", &json!({})).unwrap();
    assert_eq!(st["scene"]["links"][0]["to"].as_u64().unwrap(), b);
}

#[test]
fn add_central_idea_command_with_undo_and_delete() {
    let mut s = Session::new("Root");
    let r = s.invoke("add_central_idea", &json!({})).unwrap();
    let c = r["new_id"].as_u64().unwrap();
    assert_eq!(r["roots"], json!([1, c]));
    let n = r["scene"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == c)
        .unwrap()
        .clone();
    assert_eq!(n["text"], "Central idea");
    assert_eq!(n["central"], true);
    // Children can hang off it.
    let k = s
        .invoke("add_child", &json!({"parent": c, "text": "A"}))
        .unwrap();
    assert_eq!(k["scene"]["nodes"].as_array().unwrap().len(), 3);
    // The title still comes from the first central idea.
    assert_eq!(k["title"], "Root");
    // The first one is protected, the second one is not.
    assert!(s.invoke("delete", &json!({"id": 1})).is_err());
    let d = s.invoke("delete", &json!({"id": c})).unwrap();
    assert_eq!(d["roots"], json!([1]));
    let u = s.invoke("undo", &json!({})).unwrap();
    assert_eq!(u["roots"], json!([1, c]));
    // It survives a save and open round trip.
    let saved = s.invoke("save_json", &json!({})).unwrap();
    let mut t = Session::new("Other");
    let l = t
        .invoke("load_json", &json!({"json": saved["data"]}))
        .unwrap();
    assert_eq!(l["roots"], json!([1, c]));
}

// ---------- Images ----------

fn png(mode: &str, extra: serde_json::Value) -> serde_json::Value {
    let mut v = json!({
        "mode": mode, "mime": "image/png", "data": "iVBORw0KGgo=",
        "pixel_width": 200, "pixel_height": 100,
    });
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    v
}

#[test]
fn image_as_a_node_then_resize_then_undo() {
    let mut s = Session::new("Root");
    let st = s
        .invoke(
            "add_image",
            &png("node", json!({"parent": 1, "width": 160})),
        )
        .unwrap();
    let id = st["new_id"].as_u64().unwrap();
    let node = st["scene"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == id)
        .unwrap()
        .clone();
    assert_eq!(node["image"]["rect"]["w"], 160.0);
    assert_eq!(node["image"]["rect"]["h"], 80.0);

    let st = s
        .invoke(
            "set_image_width",
            &json!({"kind": "node", "id": id, "width": 320}),
        )
        .unwrap();
    let meta = st["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == id)
        .unwrap()
        .clone();
    assert_eq!(meta["image_width"], 320.0);

    s.invoke("undo", &json!({})).unwrap();
    let st = s.invoke("state", &json!({})).unwrap();
    let meta = st["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == id)
        .unwrap()
        .clone();
    assert_eq!(meta["image_width"], 160.0, "a resize is one undo step");
}

#[test]
fn free_image_moves_resizes_and_deletes() {
    let mut s = Session::new("Root");
    let st = s
        .invoke("add_image", &png("free", json!({"x": 400, "y": 50})))
        .unwrap();
    let f = st["new_free"].as_u64().unwrap();
    assert_eq!(st["scene"]["images"][0]["rect"]["cx"], 400.0);
    let st = s
        .invoke("move_free_image", &json!({"id": f, "dx": 5, "dy": -5}))
        .unwrap();
    assert_eq!(st["scene"]["images"][0]["rect"]["cx"], 405.0);
    let st = s
        .invoke(
            "set_image_width",
            &json!({"kind": "free", "id": f, "width": 100, "x": 0, "y": 0}),
        )
        .unwrap();
    assert_eq!(st["scene"]["images"][0]["rect"]["w"], 100.0);
    assert_eq!(st["scene"]["images"][0]["rect"]["cx"], 0.0);
    let st = s.invoke("delete_free_image", &json!({"id": f})).unwrap();
    assert!(st["scene"]["images"].as_array().unwrap().is_empty());
    let st = s.invoke("undo", &json!({})).unwrap();
    assert_eq!(
        st["scene"]["images"].as_array().unwrap().len(),
        1,
        "undo brings it back"
    );
}

#[test]
fn attach_replace_and_remove_a_node_picture() {
    let mut s = Session::new("Root");
    let a = s
        .invoke("add_child", &json!({"parent": 1, "text": "A"}))
        .unwrap()["new_id"]
        .as_u64()
        .unwrap();
    s.invoke("add_image", &png("attach", json!({"id": a})))
        .unwrap();
    let st = s.invoke("state", &json!({})).unwrap();
    let n = st["scene"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == a)
        .unwrap()
        .clone();
    assert!(n["image"].is_object());
    assert_eq!(n["text"], "A");
    let st = s.invoke("remove_node_image", &json!({"id": a})).unwrap();
    let n = st["scene"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == a)
        .unwrap()
        .clone();
    assert!(n["image"].is_null());
    assert!(s.invoke("remove_node_image", &json!({"id": a})).is_err());
}

#[test]
fn bad_images_are_refused_and_change_nothing() {
    let mut s = Session::new("Root");
    let before = s.invoke("state", &json!({})).unwrap();
    assert!(s
        .invoke("add_image", &png("free", json!({"mime": "text/html"})))
        .is_err());
    assert!(s
        .invoke("add_image", &png("free", json!({"data": "not base64!"})))
        .is_err());
    assert!(s
        .invoke("add_image", &png("free", json!({"pixel_width": 0})))
        .is_err());
    assert!(s.invoke("add_image", &png("sideways", json!({}))).is_err());
    assert!(s
        .invoke("add_image", &png("attach", json!({"id": 999})))
        .is_err());
    assert!(s
        .invoke(
            "set_image_width",
            &json!({"kind": "bogus", "id": 1, "width": 10})
        )
        .is_err());
    let after = s.invoke("state", &json!({})).unwrap();
    assert_eq!(before["can_undo"], after["can_undo"]);
    assert!(after["scene"]["images"].as_array().unwrap().is_empty());
}

#[test]
fn asset_bytes_come_from_get_asset_not_from_the_scene() {
    let mut s = Session::new("Root");
    let st = s.invoke("add_image", &png("free", json!({}))).unwrap();
    assert!(
        !st.to_string().contains("iVBORw0KGgo="),
        "scene stays light"
    );
    let asset = st["scene"]["images"][0]["asset"].as_u64().unwrap();
    let a = s.invoke("get_asset", &json!({"id": asset})).unwrap();
    assert_eq!(a["mime"], "image/png");
    assert_eq!(a["data"], "iVBORw0KGgo=");
    assert!(s.invoke("get_asset", &json!({"id": 999})).is_err());
}

#[test]
fn pictures_survive_save_and_open() {
    let mut s = Session::new("Root");
    s.invoke("add_image", &png("node", json!({"parent": 1})))
        .unwrap();
    s.invoke("add_image", &png("free", json!({"x": 10, "y": 20})))
        .unwrap();
    let saved = s.invoke("save_json", &json!({})).unwrap()["data"]
        .as_str()
        .unwrap()
        .to_string();
    let mut t = Session::new("Other");
    let st = t.invoke("load_json", &json!({"json": saved})).unwrap();
    assert_eq!(st["scene"]["images"].as_array().unwrap().len(), 1);
    assert!(st["scene"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["image"].is_object()));
    let asset = st["scene"]["images"][0]["asset"].as_u64().unwrap();
    assert_eq!(
        t.invoke("get_asset", &json!({"id": asset})).unwrap()["data"],
        "iVBORw0KGgo="
    );
}

#[test]
fn picture_fingerprint_changes_when_an_id_is_reused_after_undo() {
    let mut s = Session::new("Root");
    let one = s.invoke("add_image", &png("free", json!({}))).unwrap();
    let key1 = one["scene"]["images"][0]["key"].as_u64().unwrap();
    s.invoke("undo", &json!({})).unwrap();
    let two = s
        .invoke(
            "add_image",
            &png("free", json!({"data": "R0lGODlhAQABAAAAACw="})),
        )
        .unwrap();
    let img = &two["scene"]["images"][0];
    assert_eq!(
        img["asset"], one["scene"]["images"][0]["asset"],
        "id is reused"
    );
    assert_ne!(
        img["key"].as_u64().unwrap(),
        key1,
        "but the fingerprint tells them apart"
    );
}

// ---------- Formulas ----------

const DRAWING: &str = "<svg viewBox=\"0 -700 1500 900\"><path d=\"M1 2Z\"/></svg>";

#[test]
fn text_and_formulas_are_one_undo_step() {
    let mut s = Session::new("Root");
    let st = s
        .invoke(
            "set_text",
            &json!({"id": 1, "text": r"Area \(\pi r^2\)",
                "formulas": [{"tex": r"\pi r^2", "display": false, "svg": DRAWING}]}),
        )
        .unwrap();
    assert_eq!(st["missing_formulas"], json!([]));
    assert_eq!(st["scene"]["nodes"][0]["runs"][1]["kind"], "formula");
    let key = st["scene"]["nodes"][0]["runs"][1]["key"].clone();
    let got = s
        .invoke("get_formulas", &json!({"keys": [key, "i:unknown"]}))
        .unwrap();
    let got = got["formulas"].as_object().unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[key.as_str().unwrap()], "<path d=\"M1 2Z\"/>");
    let st = s.invoke("undo", &json!({})).unwrap();
    assert_eq!(st["title"], "Root");
    assert_eq!(st["can_undo"], false);
    let st = s.invoke("redo", &json!({})).unwrap();
    assert_eq!(
        st["missing_formulas"],
        json!([]),
        "the rendering comes back too"
    );
}

#[test]
fn storing_missing_formulas_is_not_an_edit() {
    let mut s = Session::new("Root");
    s.invoke("set_text", &json!({"id": 1, "text": r"\(x\)"}))
        .unwrap();
    s.invoke("add_child", &json!({"parent": 1, "text": "A"}))
        .unwrap();
    let st = s.invoke("undo", &json!({})).unwrap();
    assert_eq!(
        st["missing_formulas"],
        json!([{"key": "d:x", "tex": "x", "display": true}])
    );
    let st = s
        .invoke(
            "store_formulas",
            &json!({"formulas": [
                {"tex": "x", "display": true, "svg": DRAWING},
                {"tex": "not in the map", "display": true, "svg": DRAWING}]}),
        )
        .unwrap();
    assert_eq!(st["missing_formulas"], json!([]));
    assert_eq!(st["can_redo"], true);
    assert_eq!(s.doc.map.formulas.len(), 1);
    let st = s.invoke("undo", &json!({})).unwrap();
    assert_eq!(
        (&st["title"], &st["can_undo"]),
        (&json!("Root"), &json!(false))
    );
}

#[test]
fn hostile_renderings_are_refused_but_the_text_is_kept() {
    let mut s = Session::new("Root");
    let st = s
        .invoke(
            "set_text",
            &json!({"id": 1, "text": r"\(x\)", "formulas": [{"tex": "x", "display": true,
                "svg": "<svg viewBox=\"0 0 1 1\"><script>alert(1)</script></svg>"}]}),
        )
        .unwrap();
    assert_eq!(st["title"], r"\(x\)");
    assert_eq!(st["missing_formulas"].as_array().unwrap().len(), 1);
}

#[test]
fn parse_text_describes_a_label_without_touching_the_map() {
    let mut s = Session::new("Root");
    let r = s
        .invoke(
            "parse_text",
            &json!({"text": "Reazione\nvedi \\(\\ce{H2O}\\)"}),
        )
        .unwrap();
    assert_eq!(
        r["lines"],
        json!([
            [{"text": "Reazione"}],
            [{"text": "vedi "}, {"key": "i:\\ce{H2O}", "tex": "\\ce{H2O}", "display": false}]
        ])
    );
    assert!(!s.doc.can_undo());
}

// ---------- Formatting and background ----------

#[test]
fn a_formatted_text_is_one_undo_step_and_comes_back_for_editing() {
    let mut s = Session::new("Root");
    let lines = json!([
        { "list": "Bullet", "parts": [{ "text": "ab", "bold": true }, { "text": "c" }] }
    ]);
    let st = s
        .invoke("set_text", &json!({ "id": 1, "lines": lines }))
        .unwrap();
    let n = &st["nodes"][0];
    assert_eq!(n["lines"][0]["list"], "Bullet");
    assert_eq!(n["lines"][0]["parts"][0]["text"], "ab");
    assert_eq!(n["lines"][0]["parts"][0]["bold"], true);
    assert_eq!(n["lines"][0]["parts"][1]["bold"], false);
    assert_eq!(st["title"], "abc");
    let st = s.invoke("undo", &json!({})).unwrap();
    assert_eq!(
        (&st["title"], &st["can_undo"]),
        (&json!("Root"), &json!(false))
    );
    assert!(s
        .invoke("set_text", &json!({ "id": 1, "lines": "no" }))
        .is_err());
}

#[test]
fn the_format_command_sets_strokes_and_lists() {
    let mut s = Session::new("Root");
    let st = s
        .invoke(
            "set_format",
            &json!({ "id": 1, "underline": true, "strike": true, "list": "Number" }),
        )
        .unwrap();
    let n = &st["nodes"][0];
    assert_eq!(
        (&n["underline"], &n["strike"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(n["lines"][0]["list"], "Number");
    assert!(s
        .invoke("set_format", &json!({ "id": 1, "list": "Stars" }))
        .is_err());
}

#[test]
fn background_is_set_cleared_and_checked() {
    let mut s = Session::new("Root");
    let st = s
        .invoke("set_background", &json!({ "id": 1, "color": "#fff4bf" }))
        .unwrap();
    assert_eq!(st["nodes"][0]["background"], "#fff4bf");
    assert_eq!(st["scene"]["nodes"][0]["background"]["color"], "#fff4bf");
    let st = s
        .invoke("set_background", &json!({ "id": 1, "color": null }))
        .unwrap();
    assert!(st["nodes"][0]["background"].is_null());
    let st = s.invoke("undo", &json!({})).unwrap();
    assert_eq!(st["nodes"][0]["background"], "#fff4bf");
    for bad in ["red", "#12345", "\"/><script>"] {
        assert!(s
            .invoke("set_background", &json!({ "id": 1, "color": bad }))
            .is_err());
    }
}

#[test]
fn words_lines_and_whole_texts_take_fonts_sizes_and_alignment() {
    let mut s = Session::new("Root");
    let lines = json!([{ "align": "Left", "parts": [
        { "text": "a" }, { "text": "b", "font": "Lora", "size": 40 }] }]);
    let st = s
        .invoke("set_text", &json!({ "id": 1, "lines": lines }))
        .unwrap();
    let line = &st["nodes"][0]["lines"][0];
    assert_eq!(line["align"], "Left");
    assert_eq!(line["parts"][1]["font"], "Lora");
    assert_eq!(line["parts"][1]["size"], 40.0);
    assert!(line["parts"][0].get("font").is_none());

    let st = s
        .invoke(
            "set_format",
            &json!({ "id": 1, "align": "Right", "font_size": 32, "font": "Caveat" }),
        )
        .unwrap();
    let n = &st["nodes"][0];
    assert_eq!(
        (&n["font"], &n["font_size"]),
        (&json!("Caveat"), &json!(32.0))
    );
    assert_eq!(n["lines"][0]["align"], "Right");
    assert_eq!(n["lines"][0]["parts"][1]["size"], 42.0);
    let st = s.invoke("undo", &json!({})).unwrap();
    assert_eq!(st["nodes"][0]["lines"][0]["align"], "Left", "one step");
    assert!(s
        .invoke("set_format", &json!({ "id": 1, "align": "Diagonal" }))
        .is_err());
}

fn modified(s: &mut Session) -> bool {
    s.invoke("state", &json!({})).unwrap()["modified"] == true
}

fn save(s: &mut Session) -> String {
    let r = s.invoke("save_json", &json!({})).unwrap();
    s.invoke("mark_saved", &json!({"revision": r["revision"]}))
        .unwrap();
    r["data"].as_str().unwrap().to_string()
}

#[test]
fn unsaved_changes_follow_edits_undo_and_redo() {
    let mut s = Session::new("Root");
    assert!(!modified(&mut s));
    s.invoke("add_child", &json!({"parent": 1, "text": "A"}))
        .unwrap();
    assert!(modified(&mut s));
    s.invoke("undo", &json!({})).unwrap();
    assert!(!modified(&mut s));
    s.invoke("redo", &json!({})).unwrap();
    assert!(modified(&mut s));

    save(&mut s);
    assert!(!modified(&mut s));
    s.invoke("undo", &json!({})).unwrap();
    assert!(modified(&mut s));
    // A different edit from the same point is not the saved state.
    s.invoke("add_child", &json!({"parent": 1, "text": "B"}))
        .unwrap();
    assert!(modified(&mut s));
}

#[test]
fn a_map_is_saved_only_once_its_data_was_written() {
    let mut s = Session::new("Root");
    s.invoke("add_child", &json!({"parent": 1, "text": "A"}))
        .unwrap();
    let r = s.invoke("save_json", &json!({})).unwrap();
    assert!(modified(&mut s));
    // An edit made while the file was being written is still to save.
    s.invoke("add_child", &json!({"parent": 1, "text": "B"}))
        .unwrap();
    s.invoke("mark_saved", &json!({"revision": r["revision"]}))
        .unwrap();
    assert!(modified(&mut s));
    s.invoke("undo", &json!({})).unwrap();
    assert!(!modified(&mut s));
}

#[test]
fn opened_and_new_maps_are_saved_imported_ones_are_not() {
    let mut s = Session::new("Root");
    s.invoke("add_child", &json!({"parent": 1, "text": "A"}))
        .unwrap();
    let data = save(&mut s);
    let opml = s.invoke("export", &json!({"format": "opml"})).unwrap();

    s.invoke("import_opml", &json!({"xml": opml["data"]}))
        .unwrap();
    assert!(modified(&mut s));
    // A file that cannot be read changes nothing.
    assert!(s.invoke("load_json", &json!({"json": "{"})).is_err());
    assert!(modified(&mut s));
    s.invoke("load_json", &json!({"json": data})).unwrap();
    assert!(!modified(&mut s));

    s.invoke("set_dark", &json!({"on": true})).unwrap();
    assert!(modified(&mut s));
    s.invoke("new", &json!({})).unwrap();
    assert!(!modified(&mut s));
}

#[test]
fn storing_formulas_is_not_an_unsaved_change() {
    let mut s = Session::new("Root");
    s.invoke("store_formulas", &json!({"formulas": []}))
        .unwrap();
    assert!(!modified(&mut s));
}

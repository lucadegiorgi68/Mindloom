use mindmap_api::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, cmd: &str, args: Value) -> Value {
    s.invoke(cmd, &args).unwrap()
}

#[test]
fn fill_and_icon_are_one_undo_step_each() {
    let mut s = Session::new("Root");
    let a = run(&mut s, "add_child", json!({"parent": 1, "text": "A"}))["new_id"].clone();
    run(&mut s, "set_shape", json!({"id": a, "shape": "Cloud"}));
    let start = s.doc.revision();
    let steps = [
        ("set_fill", json!({"id": a, "fill": "Soft"})),
        ("set_icon", json!({"id": a, "name": "star"})),
        ("set_icon", json!({"id": a, "place": "Above"})),
        ("set_icon", json!({"id": a, "size": "Large"})),
        ("set_icon", json!({"id": a, "name": "sun"})),
    ];
    for (cmd, args) in &steps {
        let before = s.doc.revision();
        run(&mut s, cmd, args.clone());
        let after = s.doc.revision();
        assert_ne!(before, after);
        // The same again changes nothing.
        run(&mut s, cmd, args.clone());
        assert_eq!(s.doc.revision(), after);
    }
    let st = run(&mut s, "state", json!({}));
    let node = &st["nodes"][1];
    assert_eq!(node["fill"], "Soft");
    // Another icon keeps the place and the size.
    assert_eq!(
        node["icon"],
        json!({"name": "sun", "place": "Above", "size": "Large"})
    );
    run(&mut s, "set_icon", json!({"id": a, "name": null}));
    assert!(run(&mut s, "state", json!({}))["nodes"][1]["icon"].is_null());
    for _ in 0..=steps.len() {
        run(&mut s, "undo", json!({}));
    }
    assert_eq!(s.doc.revision(), start);
}

#[test]
fn wrong_fills_and_icons_are_refused() {
    let mut s = Session::new("Root");
    run(&mut s, "add_child", json!({"parent": 1, "text": "A"}));
    let revision = s.doc.revision();
    for (cmd, args) in [
        ("set_fill", json!({"id": 2, "fill": "Soft"})),
        ("set_fill", json!({"id": 1, "fill": "Striped"})),
        ("set_fill", json!({"id": 9, "fill": "Soft"})),
        ("set_icon", json!({"id": 2, "name": "<script>"})),
        ("set_icon", json!({"id": 2, "name": 3})),
        ("set_icon", json!({"id": 2, "size": "Large"})),
        ("set_icon", json!({"id": 2, "name": "star", "size": "Huge"})),
        ("set_icon", json!({"id": 9, "name": "star"})),
    ] {
        assert!(s.invoke(cmd, &args).is_err(), "{cmd} {args}");
    }
    assert_eq!(s.doc.revision(), revision);
    let picture = json!({"mode": "attach", "id": 2, "mime": "image/png", "data": "AAAA",
        "pixel_width": 10, "pixel_height": 10});
    run(&mut s, "add_image", picture);
    assert!(s
        .invoke("set_icon", &json!({"id": 2, "name": "star"}))
        .is_err());
}

#[test]
fn the_catalogue_has_groups_names_and_drawings() {
    let mut s = Session::new("Root");
    let c = run(&mut s, "icons", json!({}));
    for g in c["groups"].as_array().unwrap() {
        assert!(!g["name"].as_str().unwrap().is_empty());
        for i in g["icons"].as_array().unwrap() {
            assert!(i["name"].is_string());
            assert!(i["body"].as_str().unwrap().starts_with('<'));
        }
    }
}

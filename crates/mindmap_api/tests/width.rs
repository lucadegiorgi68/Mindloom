use mindmap_api::Session;
use serde_json::{json, Value};

const TEXT: &str = "the quick brown fox jumps over the lazy dog";

fn run(s: &mut Session, cmd: &str, args: Value) -> Value {
    s.invoke(cmd, &args).unwrap()
}

fn wrap_of(scene: &Value, id: &Value) -> Value {
    let nodes = scene["nodes"].as_array().unwrap();
    nodes.iter().find(|n| &n["id"] == id).unwrap()["wrap"].clone()
}

#[test]
fn choosing_a_width_is_one_step_and_the_preview_none() {
    let mut s = Session::new("Root");
    let a = run(&mut s, "add_child", json!({"parent": 1, "text": TEXT}))["new_id"].clone();
    let st = run(&mut s, "state", json!({}));
    let most = wrap_of(&st["scene"], &a)["most"].as_f64().unwrap();
    let start = s.doc.revision();
    let p = run(&mut s, "preview_text_width", json!({"id": a, "width": most / 2.0}));
    assert!(p.get("scene").is_none(), "a preview is not a new state");
    assert!(wrap_of(&p["preview"], &a)["limit"].is_number());
    assert_eq!(s.doc.revision(), start);
    let st = run(&mut s, "state", json!({}));
    assert!(wrap_of(&st["scene"], &a)["limit"].is_null());

    let st = run(&mut s, "set_text_width", json!({"id": a, "width": most / 2.0}));
    let chosen = s.doc.revision();
    assert_ne!(chosen, start);
    assert!(wrap_of(&st["scene"], &a)["limit"].is_number());
    run(&mut s, "set_text_width", json!({"id": a, "width": most / 2.0}));
    assert_eq!(s.doc.revision(), chosen, "the same width is no change");

    let st = run(&mut s, "undo", json!({}));
    assert!(wrap_of(&st["scene"], &a)["limit"].is_null());
    run(&mut s, "redo", json!({}));
    let st = run(&mut s, "set_text_width", json!({"id": a, "width": null}));
    assert!(wrap_of(&st["scene"], &a)["limit"].is_null());

    assert!(s.invoke("set_text_width", &json!({"id": a, "width": "wide"})).is_err());
    assert!(s.invoke("set_text_width", &json!({"id": 999, "width": 40})).is_err());
}

#[test]
fn a_copied_branch_keeps_its_width() {
    let mut s = Session::new("Root");
    let a = run(&mut s, "add_child", json!({"parent": 1, "text": TEXT}))["new_id"].clone();
    let st = run(&mut s, "state", json!({}));
    let most = wrap_of(&st["scene"], &a)["most"].as_f64().unwrap();
    run(&mut s, "set_text_width", json!({"id": a, "width": most / 2.0}));
    let st = run(&mut s, "duplicate", json!({"id": a}));
    let copy = st["new_id"].clone();
    assert_ne!(copy, a);
    assert_eq!(
        wrap_of(&st["scene"], &copy)["limit"],
        wrap_of(&st["scene"], &a)["limit"]
    );
}

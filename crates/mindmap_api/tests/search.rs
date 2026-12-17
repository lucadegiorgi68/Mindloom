use mindmap_api::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, cmd: &str, args: Value) -> Value {
    s.invoke(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e}"))
}

fn add(s: &mut Session, parent: u64, text: &str) -> u64 {
    run(s, "add_child", json!({"parent": parent, "text": text}))["new_id"]
        .as_u64()
        .unwrap()
}

#[test]
fn searching_changes_nothing_and_starts_from_the_selected_node() {
    let mut s = Session::new("Lake");
    let a = add(&mut s, 1, "Mountain lake");
    let b = add(&mut s, 1, "Sea");
    run(&mut s, "set_note", json!({"id": b, "text": "Not a lake"}));
    let start = s.doc.revision();
    let r = run(&mut s, "search", json!({"words": "LAKE", "from": a}));
    assert_eq!(r["start"], 1);
    let found = r["found"].as_array().unwrap();
    assert_eq!(found.len(), 3);
    assert_eq!(found[2]["id"], b);
    assert_eq!(found[2]["text"], false);
    assert_eq!(found[2]["note"], json!([[6, 10]]));
    let none = run(&mut s, "search", json!({"words": " "}));
    assert_eq!(none["found"], json!([]));
    assert_eq!(none["start"], 0);
    assert!(s.invoke("search", &json!({})).is_err());
    assert!(s.invoke("search", &json!({"words": "x".repeat(1_001)})).is_err());
    assert_eq!(s.doc.revision(), start);
}

#[test]
fn opening_the_way_to_a_result_is_one_undo_step() {
    let mut s = Session::new("Root");
    let a = add(&mut s, 1, "A");
    let b = add(&mut s, a, "B");
    add(&mut s, b, "C");
    run(&mut s, "toggle_collapse", json!({"id": b}));
    run(&mut s, "toggle_collapse", json!({"id": a}));
    let before = s.doc.revision();
    // Already in sight: no step.
    run(&mut s, "reveal", json!({"id": a}));
    assert_eq!(s.doc.revision(), before);
    run(&mut s, "reveal", json!({"id": b}));
    assert!(!s.doc.map.nodes[&a].collapsed && s.doc.map.nodes[&b].collapsed);
    run(&mut s, "undo", json!({}));
    assert!(s.doc.map.nodes[&a].collapsed);
    assert_eq!(s.doc.revision(), before);
    assert!(s.invoke("reveal", &json!({"id": 99})).is_err());
}

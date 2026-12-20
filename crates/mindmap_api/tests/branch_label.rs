use mindmap_api::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, cmd: &str, args: Value) -> Value {
    s.invoke(cmd, &args).unwrap()
}

#[test]
fn a_label_is_one_undo_step_and_the_same_one_is_none() {
    let mut s = Session::new("Root");
    run(&mut s, "add_child", json!({"parent": 1, "text": "A"}));
    let start = s.doc.revision();
    let st = run(&mut s, "set_label", json!({"id": 2, "text": " for \n example "}));
    assert_eq!(st["scene"]["branches"][0]["label"]["text"], "for example");
    assert_eq!(st["nodes"][1]["label"], "for example");
    let given = s.doc.revision();
    assert_ne!(start, given);
    run(&mut s, "set_label", json!({"id": 2, "text": "for example"}));
    assert_eq!(s.doc.revision(), given);
    run(&mut s, "set_label", json!({"id": 2, "text": "  "}));
    assert!(s.doc.map.nodes[&2].label.is_none());
    run(&mut s, "undo", json!({}));
    assert_eq!(s.doc.map.nodes[&2].label.as_deref(), Some("for example"));
    run(&mut s, "undo", json!({}));
    assert_eq!(s.doc.revision(), start);
}

#[test]
fn wrong_labels_change_nothing() {
    let mut s = Session::new("Root");
    run(&mut s, "add_child", json!({"parent": 1, "text": "A"}));
    let start = s.doc.revision();
    for args in [
        json!({"id": 1, "text": "x"}),
        json!({"id": 9, "text": "x"}),
        json!({"id": 2}),
        json!({"id": 2, "text": "x".repeat(61)}),
    ] {
        assert!(s.invoke("set_label", &args).is_err(), "{args}");
    }
    assert_eq!(s.doc.revision(), start);
}

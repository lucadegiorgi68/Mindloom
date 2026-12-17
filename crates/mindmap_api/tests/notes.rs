use mindmap_api::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, cmd: &str, args: Value) -> Value {
    s.invoke(cmd, &args).unwrap()
}

#[test]
fn notes_and_addresses_are_one_undo_step_each() {
    let mut s = Session::new("Root");
    let start = s.doc.revision();
    let steps = [
        ("set_note", json!({"id": 1, "text": "First\r\nsecond"})),
        ("set_web", json!({"id": 1, "address": " example.org "})),
        ("set_note", json!({"id": 1, "text": "  "})),
        ("set_web", json!({"id": 1, "address": null})),
    ];
    for (cmd, args) in &steps {
        let before = s.doc.revision();
        run(&mut s, cmd, args.clone());
        let after = s.doc.revision();
        assert_ne!(before, after);
        run(&mut s, cmd, args.clone());
        assert_eq!(s.doc.revision(), after);
    }
    assert!(s.doc.map.nodes[&1].note.is_none() && s.doc.map.nodes[&1].web.is_none());
    run(&mut s, "undo", json!({}));
    run(&mut s, "undo", json!({}));
    assert_eq!(s.doc.map.nodes[&1].note.as_deref(), Some("First\nsecond"));
    let found = run(&mut s, "web_address", json!({"id": 1}));
    assert_eq!(found["address"], "https://example.org");
    run(&mut s, "undo", json!({}));
    run(&mut s, "undo", json!({}));
    assert_eq!(s.doc.revision(), start);
}

#[test]
fn wrong_notes_and_addresses_change_nothing() {
    let mut s = Session::new("Root");
    let start = s.doc.revision();
    for (cmd, args) in [
        ("set_note", json!({"id": 9, "text": "x"})),
        ("set_note", json!({"id": 1})),
        ("set_note", json!({"id": 1, "text": "x".repeat(20_001)})),
        ("set_web", json!({"id": 1})),
        ("set_web", json!({"id": 1, "address": "javascript:alert(1)"})),
        ("set_web", json!({"id": 9, "address": "example.org"})),
        ("web_address", json!({"id": 1})),
        ("web_address", json!({"id": 9})),
    ] {
        assert!(s.invoke(cmd, &args).is_err(), "{cmd}");
    }
    assert_eq!(s.doc.revision(), start);
}

#[test]
fn an_address_of_another_kind_from_a_file_is_kept_but_never_opened() {
    let mut s = Session::new("Root");
    run(&mut s, "set_web", json!({"id": 1, "address": "example.org"}));
    let saved = run(&mut s, "save_json", json!({}))["data"]
        .as_str()
        .unwrap()
        .replace("https://example.org", "file:///etc/passwd");
    run(&mut s, "load_json", json!({"json": saved}));
    assert!(s.invoke("web_address", &json!({"id": 1})).is_err());
    let again = run(&mut s, "save_json", json!({}))["data"].to_string();
    assert!(again.contains("file:///etc/passwd"));
}

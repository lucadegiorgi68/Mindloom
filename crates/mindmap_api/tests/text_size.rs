use mindmap_api::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, cmd: &str, args: Value) -> Value {
    s.invoke(cmd, &args).unwrap()
}

#[test]
fn one_command_gives_the_map_one_size_in_one_step() {
    let mut s = Session::new("Root");
    run(&mut s, "add_child", json!({"parent": 1, "text": "a"}));
    let start = s.doc.revision();
    let st = run(&mut s, "set_text_size", json!({"size": 30}));
    assert_eq!(st["text_size"], json!({"size": 30.0, "least": 8.0, "most": 80.0}));
    assert_eq!(st["nodes"][0]["font_size"], 30.0);
    assert_eq!(st["nodes"][1]["font_size"], 30.0);
    let changed = s.doc.revision();
    run(&mut s, "set_text_size", json!({"size": 30}));
    assert_eq!(s.doc.revision(), changed, "the same size is no change");
    let st = run(&mut s, "undo", json!({}));
    assert_eq!(s.doc.revision(), start);
    assert_eq!(st["text_size"]["size"], 20.0);
    assert_eq!(st["nodes"][0]["font_size"], 30.0);
    assert!(s.invoke("set_text_size", &json!({})).is_err());
}

#[test]
fn one_text_changes_alone_until_the_map_is_resized() {
    let mut s = Session::new("Root");
    run(&mut s, "add_child", json!({"parent": 1, "text": "a"}));
    run(&mut s, "add_child", json!({"parent": 1, "text": "b"}));
    let st = run(&mut s, "set_format", json!({"id": 2, "font_size": 30}));
    assert_eq!(st["text_size"]["size"], 20.0);
    assert_eq!(st["nodes"][2]["font_size"], 20.0);
    let st = run(&mut s, "set_text_size", json!({"size": 40}));
    assert_eq!(st["nodes"][1]["font_size"], 40.0);
    assert_eq!(st["nodes"][2]["font_size"], 40.0);
}

#[test]
fn the_size_is_saved_and_older_files_open_as_they_were() {
    let mut s = Session::new("Root");
    run(&mut s, "set_text_size", json!({"size": 30}));
    let data = run(&mut s, "save_json", json!({}))["data"].clone();
    let mut other = Session::new("Other");
    let st = run(&mut other, "load_json", json!({"json": data}));
    assert_eq!(st["text_size"]["size"], 30.0);

    let with = |size: Option<Value>| {
        let mut file: Value = serde_json::from_str(data.as_str().unwrap()).unwrap();
        let map = file["map"].as_object_mut().unwrap();
        map.remove("text_size").unwrap();
        if let Some(v) = size {
            map.insert("text_size".into(), v);
        }
        file.to_string()
    };
    for broken in [None, Some(json!(0)), Some(json!(-5)), Some(json!(1e30))] {
        let st = run(&mut other, "load_json", json!({"json": with(broken)}));
        assert_eq!(st["text_size"]["size"], 20.0);
        assert_eq!(st["nodes"][0]["font_size"], 30.0, "the texts are left alone");
    }
}

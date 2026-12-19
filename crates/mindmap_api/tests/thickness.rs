use mindmap_api::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, cmd: &str, args: Value) -> Value {
    s.invoke(cmd, &args).unwrap()
}

#[test]
fn one_choice_is_one_step_and_a_preview_is_none() {
    let mut s = Session::new("Root");
    run(&mut s, "add_child", json!({"parent": 1, "text": "a"}));
    let start = s.doc.revision();
    let shown = run(&mut s, "preview_thickness", json!({"percent": 150}));
    assert_eq!(shown["preview"]["branches"][0]["width"], 24.0);
    assert_eq!(s.doc.revision(), start);
    let st = run(&mut s, "state", json!({}));
    assert_eq!(st["thickness"], json!({"percent": 100.0, "least": 50.0, "most": 200.0}));

    let st = run(&mut s, "set_thickness", json!({"percent": 150}));
    assert_eq!(st["scene"], shown["preview"]);
    let changed = s.doc.revision();
    run(&mut s, "set_thickness", json!({"percent": 150}));
    assert_eq!(s.doc.revision(), changed, "the same thickness is no change");
    let st = run(&mut s, "undo", json!({}));
    assert_eq!(s.doc.revision(), start);
    assert_eq!(st["thickness"]["percent"], 100.0);
    assert!(s.invoke("set_thickness", &json!({})).is_err());
}

#[test]
fn a_theme_leaves_the_thickness_alone() {
    let mut s = Session::new("Root");
    run(&mut s, "set_thickness", json!({"percent": 70}));
    let st = run(&mut s, "set_theme", json!({"name": "Dusk"}));
    assert_eq!(st["thickness"]["percent"], 70.0);
}

#[test]
fn the_thickness_is_saved_and_older_files_open_as_they_were() {
    let mut s = Session::new("Root");
    run(&mut s, "set_thickness", json!({"percent": 150}));
    let data = run(&mut s, "save_json", json!({}))["data"].clone();
    let mut other = Session::new("Other");
    let st = run(&mut other, "load_json", json!({"json": data}));
    assert_eq!(st["thickness"]["percent"], 150.0);

    for broken in [None, Some(json!(0)), Some(json!(-5)), Some(json!(1e30))] {
        let mut file: Value = serde_json::from_str(data.as_str().unwrap()).unwrap();
        let map = file["map"].as_object_mut().unwrap();
        map.remove("thickness").unwrap();
        if let Some(v) = broken {
            map.insert("thickness".into(), v);
        }
        let st = run(&mut other, "load_json", json!({"json": file.to_string()}));
        assert_eq!(st["thickness"]["percent"], 100.0);
    }
}

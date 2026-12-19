use mindmap_api::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, cmd: &str, args: Value) -> Value {
    s.invoke(cmd, &args).unwrap()
}

#[test]
fn colour_and_pattern_are_one_step_each() {
    let mut s = Session::new("Root");
    let start = s.doc.revision();
    run(&mut s, "set_canvas", json!({"color": "#fbf4e6"}));
    let st = run(&mut s, "set_canvas", json!({"pattern": "Grid"}));
    let canvas = &st["scene"]["canvas"];
    assert_eq!((&canvas["color"], &canvas["pattern"]), (&json!("#fbf4e6"), &json!("Grid")));
    let changed = s.doc.revision();
    run(&mut s, "set_canvas", json!({"pattern": "Grid"}));
    assert_eq!(s.doc.revision(), changed, "the same choice is no change");
    let st = run(&mut s, "set_canvas", json!({"color": null}));
    assert_eq!(st["scene"]["canvas"]["chosen"], false);
    assert_eq!(st["scene"]["canvas"]["pattern"], "Grid");
    for _ in 0..3 {
        run(&mut s, "undo", json!({}));
    }
    assert_eq!(s.doc.revision(), start);
    for bad in [json!({"color": "red"}), json!({"color": 3}), json!({"pattern": "Stars"})] {
        assert!(s.invoke("set_canvas", &bad).is_err());
    }
}

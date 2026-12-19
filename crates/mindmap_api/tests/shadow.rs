use mindmap_api::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, cmd: &str, args: Value) -> Value {
    s.invoke(cmd, &args).unwrap()
}

#[test]
fn one_choice_is_one_step() {
    let mut s = Session::new("Root");
    let start = s.doc.revision();
    let st = run(&mut s, "set_shadows", json!({"shadows": "Strong"}));
    assert_eq!(st["scene"]["shadows"]["kind"], "Strong");
    let changed = s.doc.revision();
    run(&mut s, "set_shadows", json!({"shadows": "Strong"}));
    assert_eq!(s.doc.revision(), changed, "the same choice is no change");
    let st = run(&mut s, "undo", json!({}));
    assert_eq!(s.doc.revision(), start);
    assert_eq!(st["scene"]["shadows"]["kind"], "None");
    for bad in [json!({}), json!({"shadows": "Huge"}), json!({"shadows": 3})] {
        assert!(s.invoke("set_shadows", &bad).is_err());
    }
}

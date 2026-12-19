use mindmap_api::Session;
use serde_json::json;

#[test]
fn a_theme_is_one_step_and_brings_its_colours() {
    let mut s = Session::new("Root");
    let start = s.doc.revision();
    let themes = s.invoke("themes", &json!({})).unwrap();
    assert_eq!(themes.as_array().unwrap().len(), 6);
    for t in themes.as_array().unwrap().iter().rev() {
        let st = s.invoke("set_theme", &json!({"name": t["name"]})).unwrap();
        assert_eq!(st["theme"], json!({"name": t["name"], "colors": t["colors"]}));
        if t["canvas"].is_string() {
            assert_eq!(st["scene"]["canvas"]["color"], t["canvas"]);
        }
        let chosen = s.doc.revision();
        s.invoke("set_theme", &json!({"name": t["name"]})).unwrap();
        assert_eq!(s.doc.revision(), chosen, "the same theme is no change");
    }
    for _ in 0..6 {
        s.invoke("undo", &json!({})).unwrap();
    }
    assert_eq!(s.doc.revision(), start);
    for bad in [json!({}), json!({"name": "Nowhere"})] {
        assert!(s.invoke("set_theme", &bad).is_err());
    }
    assert_eq!(s.doc.revision(), start);
}

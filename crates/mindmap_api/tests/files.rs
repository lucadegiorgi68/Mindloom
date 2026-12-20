//! Files, recovery copies and recent files, on real temporary folders.
use mindmap_api::Session;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder of its own for each test, removed at the end.
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("mindloom-test-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
    fn session(&self) -> Session {
        Session::with_files("Root", self.0.join("data"))
    }
    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(s: &mut Session, cmd: &str, a: Value) -> Value {
    s.invoke(cmd, &a).unwrap_or_else(|e| panic!("{cmd}: {e}"))
}
fn add(s: &mut Session, text: &str) -> u64 {
    run(s, "add_child", json!({"parent": 1, "text": text}))["new_id"]
        .as_u64()
        .unwrap()
}
fn has(s: &mut Session, text: &str) -> bool {
    let st = run(s, "state", json!({}));
    let nodes = st["scene"]["nodes"].as_array().unwrap();
    nodes.iter().any(|n| n["text"] == text)
}
fn copies(s: &mut Session) -> Vec<Value> {
    run(s, "list_recovery", json!({}))["copies"]
        .as_array()
        .unwrap()
        .clone()
}
fn recent(s: &mut Session) -> Vec<String> {
    let r = run(s, "recent_files", json!({}));
    let files = r["files"].as_array().unwrap();
    let name = |f: &Value| f["name"].as_str().unwrap().to_string();
    files.iter().map(name).collect()
}
fn names_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

#[test]
fn save_remembers_the_current_file() {
    let t = Temp::new();
    let mut s = t.session();
    assert!(s.invoke("save_file", &json!({})).is_err());
    add(&mut s, "A");
    let st = run(&mut s, "save_file", json!({"path": t.file("one.mindloom")}));
    assert_eq!(st["modified"], false);
    assert_eq!(st["file"]["name"], "one.mindloom");
    add(&mut s, "B");
    run(&mut s, "save_file", json!({}));

    // "Save as" moves on to the new file and leaves the first one alone.
    add(&mut s, "C");
    let st = run(&mut s, "save_file", json!({"path": t.file("two.mindloom")}));
    assert_eq!(st["file"]["name"], "two.mindloom");
    let mut other = t.session();
    let st = run(&mut other, "open_file", json!({"path": t.file("one.mindloom")}));
    assert_eq!(st["modified"], false);
    assert!(has(&mut other, "B") && !has(&mut other, "C"));

    assert!(run(&mut s, "new", json!({}))["file"].is_null());
    // Nothing is left over from writing.
    assert_eq!(names_in(&t.0), ["data", "one.mindloom", "two.mindloom"]);
}

#[test]
fn a_failed_save_or_open_changes_nothing() {
    let t = Temp::new();
    let mut s = t.session();
    add(&mut s, "A");
    let bad = t.file("missing").join("x.mindloom");
    assert!(s.invoke("save_file", &json!({"path": bad})).is_err());
    fs::write(t.file("bad.mindloom"), "{").unwrap();
    assert!(s
        .invoke("open_file", &json!({"path": t.file("bad.mindloom")}))
        .is_err());
    let st = run(&mut s, "state", json!({}));
    assert_eq!(st["modified"], true);
    assert!(st["file"].is_null());
    assert!(has(&mut s, "A"));
}

#[test]
fn a_read_only_file_is_not_replaced() {
    let t = Temp::new();
    let path = t.file("locked.mindloom");
    fs::write(&path, "old").unwrap();
    let before = fs::metadata(&path).unwrap().permissions();
    let mut locked = before.clone();
    locked.set_readonly(true);
    fs::set_permissions(&path, locked).unwrap();
    let mut s = t.session();
    assert!(s.invoke("save_file", &json!({"path": path})).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "old");
    fs::set_permissions(&path, before).unwrap();
}

#[test]
fn a_file_changed_elsewhere_is_not_overwritten_silently() {
    let t = Temp::new();
    let path = t.file("map.mindloom");
    let mut s = t.session();
    run(&mut s, "save_file", json!({"path": path}));
    add(&mut s, "Mine");
    fs::write(&path, "changed").unwrap();
    assert_eq!(run(&mut s, "save_file", json!({}))["conflict"], true);
    assert_eq!(fs::read_to_string(&path).unwrap(), "changed");
    assert_eq!(run(&mut s, "state", json!({}))["modified"], true);

    run(&mut s, "save_file", json!({"overwrite": true}));
    assert!(fs::read_to_string(&path).unwrap().contains("Mine"));
    // A deleted file is simply written again.
    fs::remove_file(&path).unwrap();
    run(&mut s, "save_file", json!({}));
    assert!(path.exists());
}

#[test]
fn a_crash_leaves_a_copy_to_recover() {
    let t = Temp::new();
    let path = t.file("map.mindloom");
    let mut s = t.session();
    run(&mut s, "save_file", json!({"path": path}));
    add(&mut s, "Precious");
    run(&mut s, "update_recovery", json!({}));
    let saved = fs::read_to_string(&path).unwrap();
    assert!(!saved.contains("Precious"));

    // While that run lives, its copy is nobody else's business.
    let mut other = t.session();
    assert!(copies(&mut other).is_empty());
    drop(s);
    let found = copies(&mut other);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["name"], "map.mindloom");
    assert!(found[0]["time"].as_u64().unwrap() > 0);
    // Offered to one run only.
    let mut third = t.session();
    assert!(copies(&mut third).is_empty());

    let st = run(&mut other, "recover", json!({"copy": found[0]["id"]}));
    assert_eq!(st["modified"], true);
    assert_eq!(st["file"]["name"], "map.mindloom");
    assert!(has(&mut other, "Precious"));
    assert!(copies(&mut other).is_empty());

    // A second crash right after loses nothing.
    drop(other);
    let found = copies(&mut third);
    assert_eq!(found.len(), 1);
    run(&mut third, "recover", json!({"copy": found[0]["id"]}));
    run(&mut third, "save_file", json!({}));
    assert!(fs::read_to_string(&path).unwrap().contains("Precious"));
    drop(third);
    assert!(copies(&mut t.session()).is_empty());
}

#[test]
fn a_recovered_map_notices_that_its_file_changed() {
    let t = Temp::new();
    let path = t.file("map.mindloom");
    let mut s = t.session();
    run(&mut s, "save_file", json!({"path": path}));
    add(&mut s, "A");
    run(&mut s, "update_recovery", json!({}));
    drop(s);
    fs::write(&path, "newer").unwrap();
    let mut s = t.session();
    let found = copies(&mut s);
    run(&mut s, "recover", json!({"copy": found[0]["id"]}));
    assert_eq!(run(&mut s, "save_file", json!({}))["conflict"], true);
}

#[test]
fn the_copy_goes_away_when_there_is_nothing_to_recover() {
    let t = Temp::new();
    type Step = fn(&mut Session);
    let ends: [Step; 4] = [
        |s| {
            run(s, "undo", json!({}));
            run(s, "update_recovery", json!({}));
        },
        |s| {
            run(s, "new", json!({}));
        },
        |s| {
            run(s, "drop_recovery", json!({}));
        },
        |s| {
            // Discarded, after being found by a new run.
            let mut next = Session::new("unused");
            std::mem::swap(s, &mut next);
        },
    ];
    for (i, end) in ends.iter().enumerate() {
        let mut s = t.session();
        add(&mut s, "A");
        run(&mut s, "update_recovery", json!({}));
        end(&mut s);
        drop(s);
        let mut next = t.session();
        let found = copies(&mut next);
        assert_eq!(found.len(), usize::from(i == 3), "case {i}");
        for c in found {
            run(&mut next, "discard_recovery", json!({"copy": c["id"]}));
        }
        assert!(copies(&mut next).is_empty());
        drop(next);
        assert!(copies(&mut t.session()).is_empty());
    }
}

#[test]
fn the_copy_includes_the_text_being_typed() {
    let t = Temp::new();
    let mut s = t.session();
    let lines = json!([{"parts": [{"text": "Half a thou"}]}]);
    run(&mut s, "update_recovery", json!({"id": 1, "lines": lines}));
    // The map itself is not touched.
    assert_eq!(run(&mut s, "state", json!({}))["modified"], false);
    assert!(has(&mut s, "Root"));
    drop(s);
    let mut next = t.session();
    let found = copies(&mut next);
    run(&mut next, "recover", json!({"copy": found[0]["id"]}));
    assert!(has(&mut next, "Half a thou"));
}

#[test]
fn recent_files_are_newest_first_and_at_most_ten() {
    let t = Temp::new();
    let mut s = t.session();
    for i in 0..12 {
        let path = t.file(&format!("{i}.mindloom"));
        run(&mut s, "save_file", json!({"path": path}));
    }
    run(&mut s, "open_file", json!({"path": t.file("5.mindloom")}));
    let list = recent(&mut s);
    assert_eq!(list.len(), 10);
    assert_eq!(list[..3], ["5.mindloom", "11.mindloom", "10.mindloom"]);

    // A file that is gone is reported and leaves the list.
    fs::remove_file(t.file("11.mindloom")).unwrap();
    let gone = s.invoke("open_file", &json!({"path": t.file("11.mindloom")}));
    assert!(gone.unwrap_err().contains("no longer exists"));
    // The list is shared by every run.
    let mut other = t.session();
    assert!(!recent(&mut other).contains(&"11.mindloom".to_string()));
    run(&mut other, "clear_recent", json!({}));
    assert!(recent(&mut s).is_empty());
}

#[test]
fn a_session_without_files_refuses_file_commands() {
    let mut s = Session::new("Root");
    assert_eq!(run(&mut s, "state", json!({}))["has_files"], false);
    for cmd in ["open_file", "save_file", "recover", "recent_files"] {
        assert!(s.invoke(cmd, &json!({"path": "x", "copy": "x"})).is_err());
    }
    // Only copies that were listed can be touched.
    let t = Temp::new();
    let mut s = t.session();
    assert!(s
        .invoke("discard_recovery", &json!({"copy": "../x"}))
        .is_err());
}

#[test]
fn the_copy_includes_the_note_being_typed() {
    let t = Temp::new();
    let mut s = t.session();
    let typed = json!({"note": {"id": 1, "text": "Half a thought"}});
    run(&mut s, "update_recovery", typed);
    assert!(s.doc.map.nodes[&1].note.is_none());
    drop(s);
    let mut s = t.session();
    let found = copies(&mut s);
    run(&mut s, "recover", json!({"copy": found[0]["id"]}));
    assert_eq!(s.doc.map.nodes[&1].note.as_deref(), Some("Half a thought"));
}

#[test]
fn the_copy_includes_the_label_being_typed() {
    let t = Temp::new();
    let mut s = t.session();
    run(&mut s, "add_child", json!({"parent": 1, "text": "A"}));
    run(&mut s, "update_recovery", json!({"label": {"id": 2, "text": " half  a label"}}));
    assert!(s.doc.map.nodes[&2].label.is_none());
    drop(s);
    let mut s = t.session();
    let found = copies(&mut s);
    run(&mut s, "recover", json!({"copy": found[0]["id"]}));
    assert_eq!(s.doc.map.nodes[&2].label.as_deref(), Some("half a label"));
}

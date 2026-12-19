//! The page and its script are written apart: these tests keep them in step.
use std::collections::BTreeSet;

const PAGE: &str = include_str!("../../../ui/index.html");
const SCRIPT: &str = include_str!("../../../ui/app.js");

/// What stands between each `start` and the next `end`.
fn all<'a>(text: &'a str, start: &str, end: char) -> Vec<&'a str> {
    text.split(start)
        .skip(1)
        .filter_map(|rest| rest.split(end).next())
        .collect()
}

#[test]
fn every_control_the_script_names_is_in_the_page_once() {
    let ids = all(PAGE, " id=\"", '"');
    let known: BTreeSet<_> = ids.iter().copied().collect();
    assert_eq!(known.len(), ids.len(), "an id is used twice");
    for id in all(SCRIPT, "$('", '\'') {
        assert!(known.contains(id), "the page has no {id}");
    }
}

#[test]
fn every_menu_has_its_button_and_every_button_its_menu() {
    let opened = all(PAGE, "data-popup=\"", '"');
    let boxes: Vec<_> = PAGE
        .lines()
        .filter(|l| l.contains("class=\"popup"))
        .map(|l| all(l, " id=\"", '"')[0])
        .collect();
    assert!(!boxes.is_empty());
    assert_eq!(opened.len(), boxes.len());
    for name in boxes {
        assert!(opened.contains(&name), "nothing opens {name}");
    }
}

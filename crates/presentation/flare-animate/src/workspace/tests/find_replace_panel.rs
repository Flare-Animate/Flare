//! The Find and Replace panel: a colour is found on the shapes of the scene, Replace All makes the
//! change as one undo step once the text worker answers, and a search that matches nothing, or a
//! replacement for a document that has since changed, changes nothing.

use super::*;
use crate::workspace::find_panel::FindPanel;

/// The first shape's fill as the panel's `#rrggbb` text.
fn fill_hex(ws: &Workspace) -> String {
    match drawings(ws).first() {
        Some(Content::Shape(shape)) => {
            let c = shape.fill();
            format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
        }
        _ => panic!("a shape expected"),
    }
}

/// The panel's fields set to find `from` (a colour) and replace it with `to`.
fn colour_fields(ws: &mut Workspace, from: &str, to: &str) {
    ws.find = FindPanel::default();
    ws.find.kind = 2;
    ws.find.query = from.to_owned();
    ws.find.with = to.to_owned();
}

#[test]
fn replace_all_recolours_the_matching_shapes_as_one_undo_step() {
    let mut ws = workspace();
    rect(&mut ws);
    let before = fill_hex(&ws);
    let steps = ws.active().undo_labels().count();
    colour_fields(&mut ws, &before, "00FF00");
    ws.find_search();
    let (hits, _) = ws.find.hits.clone().expect("a search was made");
    assert!(!hits.is_empty(), "the rectangle's colour is found");
    ws.find_replace(true);
    ws.drain_background();
    assert_eq!(fill_hex(&ws), "00FF00");
    assert_eq!(ws.active().undo_labels().count(), steps + 1);
    ws.undo();
    assert_eq!(fill_hex(&ws), before);
}

#[test]
fn a_search_that_matches_nothing_says_so_and_changes_nothing() {
    let mut ws = workspace();
    rect(&mut ws);
    let before = ws.document().clone();
    colour_fields(&mut ws, "ABCDEF", "00FF00");
    ws.find_search();
    assert!(
        ws.find
            .hits
            .as_ref()
            .is_some_and(|(hits, _)| hits.is_empty())
    );
    ws.find_replace(true);
    ws.drain_background();
    assert_eq!(ws.document(), &before);
}

#[test]
fn a_bad_colour_or_an_empty_text_is_refused_with_a_message() {
    let mut ws = workspace();
    rect(&mut ws);
    colour_fields(&mut ws, "not-a-colour", "00FF00");
    ws.find_search();
    assert!(
        ws.find.hits.is_none(),
        "no search is made for a colour that is not one"
    );
    ws.find = FindPanel::default();
    ws.find.kind = 0;
    ws.find_search();
    assert!(ws.status.is_some(), "the empty search says why");
}

#[test]
fn replace_this_needs_a_picked_match() {
    let mut ws = workspace();
    rect(&mut ws);
    let before = fill_hex(&ws);
    colour_fields(&mut ws, &before, "00FF00");
    ws.find_search();
    ws.find_replace(false);
    ws.drain_background();
    assert_eq!(fill_hex(&ws), before, "nothing was picked");
    ws.find.picked = Some(0);
    ws.find_replace(false);
    ws.drain_background();
    assert_eq!(fill_hex(&ws), "00FF00");
}

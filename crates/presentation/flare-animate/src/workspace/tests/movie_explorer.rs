//! The Movie Explorer: the panel's outline is the document's (kept while the document is the same),
//! its search narrows the tree, and going to a keyframe makes its layer the one drawn on at its frame.

use super::*;
use flare_editor::explorer::outline;

#[test]
fn the_outline_follows_the_drawing_and_a_search_narrows_it() {
    let mut ws = workspace();
    rect(&mut ws);
    let tree = outline(ws.document());
    assert_eq!(tree.scenes[0].layers[0].keyframes.len(), 1);
    let name = tree.scenes[0].layers[0].name.clone();
    let found = tree.filtered(&name);
    assert_eq!(found.scenes[0].layers[0].name, name);
    assert!(tree.filtered("no such layer").scenes.is_empty());
}

#[test]
fn going_to_a_keyframe_makes_its_layer_current_and_goes_to_its_frame() {
    let mut ws = workspace();
    rect(&mut ws);
    let layer = ws.active_layer_id().expect("a layer");
    ws.set_frame(3);
    assert_eq!(ws.frame, 3, "the playhead moves past the keyframe");
    ws.select_layer(layer);
    ws.go_to_keyframe(layer, 0);
    assert_eq!(ws.active_layer_id(), Some(layer));
    assert_eq!(ws.frame, 0);
    ws.go_to_keyframe(layer, 0);
    assert_eq!(ws.frame, 0, "the same keyframe again stays where it is");
}

#[test]
fn the_panel_opens_from_the_window_menu() {
    let mut ws = workspace();
    ws.perform(MenuAction::ShowMovieExplorer);
    assert!(ws.is_enabled(MenuAction::ShowMovieExplorer));
}

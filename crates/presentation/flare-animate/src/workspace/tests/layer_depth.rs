//! The Layer Depth panel: a depth set on the frame shown, a key toggled, a layer attached, and the
//! panel drawn with keyed and unkeyed layers. Each edit is one undo step.

use super::*;

fn first_layer(ws: &Workspace) -> &Layer {
    &ws.document().scenes()[0].timeline().layers()[0]
}

#[test]
fn a_depth_is_set_then_keyed_on_the_frame_shown_each_one_undo_step() {
    let mut ws = workspace();
    let layer = first_layer(&ws).id();
    ws.set_layer_depth_at_playhead(layer, 300.0);
    assert_eq!(first_layer(&ws).depth(), 300.0);
    ws.undo();
    assert_eq!(first_layer(&ws).depth(), 0.0, "the depth undoes alone");

    ws.frame = 6;
    ws.toggle_layer_depth_key(layer);
    assert_eq!(
        first_layer(&ws).depth_keys().len(),
        2,
        "frame 0 keeps the old depth, and frame 6"
    );
    assert_eq!(first_layer(&ws).depth_keys()[1].frame(), 6);
    ws.set_layer_depth_at_playhead(layer, 800.0);
    assert_eq!(
        first_layer(&ws).depth_at(6),
        800.0,
        "a keyed layer keys the frame shown"
    );
    ws.toggle_layer_depth_key(layer);
    assert_eq!(
        first_layer(&ws).depth_keys().len(),
        1,
        "the key on the frame goes"
    );
    ws.undo();
    ws.undo();
    ws.undo();
    assert!(
        first_layer(&ws).depth_keys().is_empty(),
        "three steps, three undos: back to no keys"
    );
}

#[test]
fn a_layer_is_attached_to_the_camera_and_detached_again() {
    let mut ws = workspace();
    let layer = first_layer(&ws).id();
    ws.set_layer_attached(layer, true);
    assert!(first_layer(&ws).is_attached());
    ws.set_layer_attached(layer, false);
    assert!(!first_layer(&ws).is_attached());
}

#[test]
fn the_panel_is_drawn_with_keyed_and_unkeyed_layers_without_a_fault() {
    let mut ws = workspace();
    let layer = first_layer(&ws).id();
    ws.toggle_layer_depth_key(layer);
    ws.set_layer_depth_at_playhead(layer, -120.0);
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        ws.layer_depth_panel(ui);
    });
    out.textures_delta.clear();
    assert_eq!(
        first_layer(&ws).depth_at(0),
        -120.0,
        "drawing changes nothing"
    );
}

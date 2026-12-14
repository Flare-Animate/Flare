//! Layer parenting from the Layer tab: a layer follows the instance on another layer.

use super::*;

#[test]
fn a_layer_made_to_follow_an_instance_moves_when_the_instance_is_dragged() {
    let (mut ws, _) = with_symbol();
    let arm = ws.active_layer_id().expect("the arm's layer");
    ws.add_layer();
    let hand = ws.active_layer_id().expect("the new layer");
    assert_ne!(arm, hand);
    let steps = ws.active().undo_labels().count();
    ws.set_layer_parent(hand, Some(arm));
    assert_eq!(ws.active().undo_labels().count(), steps + 1, "one step");
    assert_eq!(
        ws.parent_name(hand).as_deref(),
        ws.layer(arm).map(|l| l.name())
    );
    let link = |ws: &Workspace| {
        let scene = ws.scene_id().expect("scene");
        let timeline = ws
            .document()
            .scenes()
            .iter()
            .find(|s| s.id() == scene)
            .expect("scene")
            .timeline();
        flare_eval::link_matrix(timeline, hand, ws.frame)
    };
    assert_eq!(link(&ws), glamx::DAffine2::IDENTITY, "nothing moves yet");

    // The arm is dragged 100 right and 50 down: the hand comes along.
    ws.set_tool(Tool::Select);
    ws.begin_drag(Pos2::new(50.0, 30.0));
    ws.update_drag(Pos2::new(150.0, 80.0));
    ws.end_drag();
    let moved = link(&ws).translation;
    assert!(
        (moved.x - 100.0).abs() < 1e-6 && (moved.y - 50.0).abs() < 1e-6,
        "{moved:?}"
    );

    // The arm cannot follow the hand that follows it; nothing changes.
    let before = ws.document().clone();
    ws.set_layer_parent(arm, Some(hand));
    assert_eq!(ws.document(), &before);
    ws.set_layer_parent(hand, None);
    assert_eq!(ws.parent_name(hand), None);
}

//! Asset Warp in the workspace: a click pins the shape on the layer drawn on, a drag moves the
//! pin with the element bending as it is held (what is let go is what was shown), one undo step
//! each, Delete takes the chosen pin away, and a click where nothing can be warped does nothing.

use super::*;

fn pins_of(ws: &Workspace) -> Vec<(Pos2, Pos2)> {
    match drawings(ws).first() {
        Some(Content::Shape(shape)) => shape
            .warp()
            .map(|w| {
                w.pins()
                    .iter()
                    .map(|p| {
                        (
                            Pos2::new(p.rest().as_vec().x as f32, p.rest().as_vec().y as f32),
                            Pos2::new(p.at().as_vec().x as f32, p.at().as_vec().y as f32),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default(),
        _ => panic!("a shape expected"),
    }
}

fn click(ws: &mut Workspace, at: Pos2) {
    ws.begin_drag(at);
    ws.end_drag();
}

#[test]
fn a_click_pins_the_shape_and_is_one_undo_step() {
    let mut ws = workspace();
    rect(&mut ws); // from (10, 10) to (110, 60)
    let steps = ws.active().undo_labels().count();
    ws.set_tool(Tool::AssetWarp);
    click(&mut ws, Pos2::new(40.0, 30.0));
    assert_eq!(
        pins_of(&ws),
        vec![(Pos2::new(40.0, 30.0), Pos2::new(40.0, 30.0))]
    );
    assert_eq!(ws.active().undo_labels().count(), steps + 1);
    ws.undo();
    assert!(pins_of(&ws).is_empty());
}

#[test]
fn a_drag_on_a_pin_bends_the_shape_and_what_is_let_go_is_what_was_shown() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.set_tool(Tool::AssetWarp);
    click(&mut ws, Pos2::new(60.0, 35.0));
    ws.begin_drag(Pos2::new(60.0, 35.0));
    ws.update_drag(Pos2::new(60.0, -5.0));
    let (_, shown) = ws.previewed_document().expect("a preview while held");
    let shown_at = match shown.scenes()[0].timeline().layers()[0]
        .span_at(0)
        .and_then(|s| s.elements().next().cloned())
    {
        Some(Content::Shape(shape)) => shape.warp().expect("bent").pins()[0].at().as_vec().y,
        _ => panic!("a shape expected"),
    };
    assert!(
        (shown_at + 5.0).abs() < 1e-9,
        "the preview moves the pin: {shown_at}"
    );
    assert_eq!(pins_of(&ws)[0].1.y, 35.0, "nothing committed while held");
    ws.end_drag();
    let committed = pins_of(&ws)[0];
    assert_eq!(committed.1, Pos2::new(60.0, -5.0));
    assert_eq!(
        committed.0,
        Pos2::new(60.0, 35.0),
        "the rest stays where it was placed"
    );
}

#[test]
fn a_press_away_from_pins_places_one_and_drags_it_in_one_step() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.set_tool(Tool::AssetWarp);
    let steps = ws.active().undo_labels().count();
    ws.begin_drag(Pos2::new(30.0, 20.0));
    ws.update_drag(Pos2::new(70.0, 40.0));
    ws.end_drag();
    assert_eq!(
        pins_of(&ws),
        vec![(Pos2::new(30.0, 20.0), Pos2::new(70.0, 40.0))]
    );
    assert_eq!(ws.active().undo_labels().count(), steps + 1);
}

#[test]
fn delete_takes_the_chosen_pin_away_and_otherwise_deletes_the_shape() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.set_tool(Tool::AssetWarp);
    click(&mut ws, Pos2::new(40.0, 30.0));
    assert!(ws.asset_warp_remove_selected());
    assert!(pins_of(&ws).is_empty(), "the straight shape remains");
    assert_eq!(drawing_count(&ws), 1, "Delete took the pin, not the shape");
    assert!(
        !ws.asset_warp_remove_selected(),
        "no pin is chosen any more"
    );
}

#[test]
fn a_click_with_nothing_to_warp_changes_nothing() {
    let mut ws = workspace();
    ws.set_tool(Tool::AssetWarp);
    let before = ws.document().clone();
    let steps = ws.active().undo_labels().count();
    click(&mut ws, Pos2::new(40.0, 30.0));
    assert_eq!(ws.document(), &before);
    assert_eq!(ws.active().undo_labels().count(), steps);
}

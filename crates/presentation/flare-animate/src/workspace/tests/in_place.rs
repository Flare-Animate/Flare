//! A double-click on an instance edits its symbol in place: the artwork stays where it was on
//! the stage, and the rest of the frame shows faded underneath.

use super::layer_names::click;
use super::*;
use egui::PointerButton;

/// A symbol made of a rectangle at (10, 10)-(110, 60), its instance then moved 100 right and
/// 50 down, so the symbol's origin is not the stage's.
fn laid_out_with_symbol() -> (Workspace, egui::Context, f64) {
    let (mut ws, _) = with_symbol();
    ws.set_tool(Tool::Select);
    ws.begin_drag(Pos2::new(50.0, 30.0));
    ws.update_drag(Pos2::new(150.0, 80.0));
    ws.end_drag();
    let ctx = egui::Context::default();
    for time in [0.0, 0.01, 0.02] {
        run(&mut ws, &ctx, time);
    }
    (ws, ctx, 1.0)
}

/// Where a stage point shows on screen, outside any symbol.
fn on_screen(ws: &Workspace, p: Pos2) -> Pos2 {
    ws.stage_view
        .to_screen(ws.stage_panel, ws.stage_extent(), p)
}

fn double_click(ws: &mut Workspace, ctx: &egui::Context, time: &mut f64, at: Pos2) {
    click(ws, ctx, time, at, PointerButton::Primary);
    click(ws, ctx, time, at, PointerButton::Primary);
    *time += 0.05;
    run(ws, ctx, *time);
}

#[test]
fn a_double_click_keeps_the_symbols_artwork_where_the_instance_shows_it() {
    let (mut ws, ctx, mut time) = laid_out_with_symbol();
    ws.set_tool(Tool::Select);
    // Inside the rectangle that became the symbol, away from its corner.
    let inside = Pos2::new(150.0, 80.0);
    let at = on_screen(&ws, inside);
    double_click(&mut ws, &ctx, &mut time, at);
    assert!(ws.in_symbol(), "the double-click opened the symbol");
    let place = ws.in_place().expect("opened in place");
    let (offset, scale) = (place.offset, place.scale);
    assert!(
        (offset - Vec2::new(100.0, 50.0)).length() < 0.5,
        "the symbol's origin is where the instance is, not the stage's corner: {offset:?}"
    );
    // The pointer, still over the same spot of the screen, is over the same spot of the
    // artwork: in the symbol's own units, put back on the stage, it is where it was.
    let pointer = ws.pointer_stage.expect("over the stage");
    let back = offset + pointer.to_vec2() * scale;
    assert!(
        (back - inside.to_vec2()).length() < 0.5,
        "{back:?} is {inside:?}"
    );
    // And the artwork is there to pick with a click.
    time += 1.0;
    click(&mut ws, &ctx, &mut time, at, PointerButton::Primary);
    assert!(
        ws.selected.is_some(),
        "the rectangle in the symbol is under the click"
    );
}

#[test]
fn the_rest_of_the_frame_shows_faded_under_a_symbol_edited_in_place() {
    let (mut ws, ctx, mut time) = laid_out_with_symbol();
    ws.set_tool(Tool::Select);
    let at = on_screen(&ws, Pos2::new(150.0, 80.0));
    double_click(&mut ws, &ctx, &mut time, at);
    assert!(ws.in_place().is_some());
    let edited = ws.active().snapshot();
    let own = edited.scenes()[0].timeline().layers().len();
    let shown = ws.stage_document(std::sync::Arc::clone(&edited));
    let layers = shown.scenes()[0].timeline().layers();
    assert_eq!(
        layers.len(),
        own + 1,
        "one more layer, under the symbol's own"
    );
    let faded = layers.last().expect("layer");
    let under = faded.span_at(0).expect("span");
    let Some(Content::Instance(frame)) = under.element(0) else {
        panic!("the parent's frame is placed as an instance");
    };
    // The layer is faded, not each thing in it, so the frame fades as one sheet.
    assert_eq!(frame.color_effect(), flare_document::ColorEffect::None);
    assert_eq!(
        faded.view_opacity(),
        crate::workspace::in_place::BACKDROP_OPACITY
    );
    // The same document is given back while nothing changes, so the stage's pictures are reused.
    let again = ws.stage_document(edited);
    assert!(std::sync::Arc::ptr_eq(&shown, &again));
    // What is edited is only the symbol: leaving puts its layers back, without the faded one.
    assert!(ws.exit_symbol());
    assert!(ws.in_place().is_none());
}

#[test]
fn opened_from_the_library_a_symbol_is_edited_on_its_own_and_leaving_gives_back_the_frame() {
    let (mut ws, symbol) = with_symbol();
    ws.set_frame(2);
    assert!(ws.enter_symbol(symbol));
    assert!(ws.in_place().is_none(), "on its own, not in place");
    assert_eq!(ws.frame, 0, "the symbol opens at its first frame");
    assert!(ws.exit_symbol());
    assert_eq!(ws.frame, 2, "the parent's playhead is where it was");
}

#[test]
fn a_placement_is_the_instances_origin_and_size_upright() {
    use crate::workspace::in_place::placement;
    let moved =
        DAffine2::from_scale_angle_translation(DVec2::new(2.0, 2.0), 0.5, DVec2::new(100.0, 40.0));
    let (offset, scale, shape) = placement(moved).expect("placed");
    assert_eq!(offset, Vec2::new(100.0, 40.0));
    assert!((scale - 2.0).abs() < 1e-5);
    assert!((shape.angle() - 0.5).abs() < 1e-5, "the turn is kept apart");
    assert!(
        placement(DAffine2::from_scale(DVec2::ZERO)).is_none(),
        "no size"
    );
}

#[test]
fn a_mirrored_and_turned_instance_is_edited_as_it_shows() {
    let (mut ws, ctx, mut time) = laid_out_with_symbol();
    ws.transform_selection(DAffine2::from_scale(DVec2::new(-1.0, 1.0)));
    ws.transform_selection(DAffine2::from_angle(std::f64::consts::FRAC_PI_2));
    run(&mut ws, &ctx, time);
    // The middle of the rectangle stays put through a flip and a quarter turn about it.
    let middle = Pos2::new(160.0, 85.0);
    let at = on_screen(&ws, middle);
    double_click(&mut ws, &ctx, &mut time, at);
    let place = ws.in_place().expect("opened in place");
    assert!(
        !place.shape.is_identity(),
        "the mirror and the turn are kept"
    );
    let pointer = ws.pointer_stage.expect("over the stage");
    let expected = place.point_of_stage(middle);
    assert!(
        (pointer - expected).length() < 0.5,
        "the pointer reads through the instance's shape: {pointer:?} is {expected:?}"
    );
    // A point off the middle, along the stage's diagonal, lands where the mirror and turn send it.
    let off = place.point_of_stage(middle + Vec2::new(20.0, 10.0));
    let along = off - expected;
    assert!(
        (along - Vec2::new(-10.0, -20.0)).length() < 0.5,
        "mirrored and turned back: {along:?}"
    );
    time += 1.0;
    click(&mut ws, &ctx, &mut time, at, PointerButton::Primary);
    assert!(ws.selected.is_some(), "the artwork is under the click");
}

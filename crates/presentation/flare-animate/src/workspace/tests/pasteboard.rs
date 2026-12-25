//! Artwork off the stage lies on the pasteboard around it, as in Animate: drawn there, shown
//! there and picked from there. Only the published picture is cut to the stage.

use super::*;

/// The stage the editor draws, after the passes that lay it out.
fn texture_region(ws: &mut Workspace, ctx: &egui::Context, time: f64) -> Rect {
    run(ws, ctx, time);
    run(ws, ctx, time + 0.01);
    ws.texture.as_ref().expect("texture").view.region
}

#[test]
fn the_view_draws_the_pasteboard_around_the_stage_until_it_is_hidden() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    let stage = Rect::from_min_size(Pos2::ZERO, ws.stage_extent());
    let shown = texture_region(&mut ws, &ctx, 0.0);
    assert!(shown.contains_rect(stage), "{shown:?}");
    // The panel is not the stage's shape: the room beside or above and below it is drawn too.
    let beyond = |r: Rect| r.width() > stage.width() || r.height() > stage.height();
    assert!(
        beyond(shown),
        "the panel has room around the fitted stage, and it is drawn: {shown:?}"
    );
    assert_eq!(ws.label(MenuAction::TogglePasteboard), "Hide Pasteboard");

    ws.perform(MenuAction::TogglePasteboard);
    assert_eq!(
        texture_region(&mut ws, &ctx, 1.0),
        stage,
        "cut to the stage"
    );
    assert_eq!(ws.label(MenuAction::TogglePasteboard), "Show Pasteboard");

    ws.perform(MenuAction::TogglePasteboard);
    let again = texture_region(&mut ws, &ctx, 2.0);
    assert!(again.contains_rect(stage) && beyond(again), "{again:?}");
}

#[test]
fn looking_through_the_camera_shows_only_what_it_frames() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    ws.set_tool(Tool::Camera);
    ws.set_tool(Tool::Select);
    ws.set_camera_preview(true);
    let stage = Rect::from_min_size(Pos2::ZERO, ws.stage_extent());
    assert_eq!(texture_region(&mut ws, &ctx, 0.0), stage);
    ws.set_camera_preview(false);
    assert!(texture_region(&mut ws, &ctx, 1.0).contains_rect(stage));
}

#[test]
fn artwork_drawn_on_the_pasteboard_stays_there_and_its_color_can_be_taken() {
    let mut ws = workspace();
    ws.paint.fill = Color32::from_rgb(10, 200, 30);
    ws.commit_rectangle(Pos2::new(-300.0, -200.0), Pos2::new(-100.0, -50.0));
    let drawn = drawings(&ws);
    let Some(Content::Shape(shape)) = drawn.last() else {
        panic!("the rectangle is drawn: {drawn:?}");
    };
    let bounds = ops::shape_bounds(shape).expect("bounds");
    assert!(bounds.max.x <= -99.0 && bounds.max.y <= -49.0, "{bounds:?}");

    ws.paint.fill = Color32::from_rgb(0, 0, 255);
    ws.set_tool(Tool::Eyedropper);
    ws.click_with_tool(Pos2::new(-200.0, -100.0), false);
    assert_eq!(ws.paint.fill, Color32::from_rgb(10, 200, 30));
    // Bare pasteboard has no color to take: the stage's color is only on the stage.
    ws.click_with_tool(Pos2::new(-50.0, 300.0), false);
    assert_eq!(ws.paint.fill, Color32::from_rgb(10, 200, 30));
}

#[test]
fn rapid_pans_allow_a_worker_picture_to_finish_and_edits_still_overtake_it() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    texture_region(&mut ws, &ctx, 0.0);
    let texture = ws.texture.as_ref().expect("texture");
    let mut view = texture.view;
    view.region = view.region.translate(Vec2::new(5., 0.));
    ws.pending_render = Some(PendingRender {
        id: u64::MAX,
        key: texture.key,
        document: ws.active().snapshot(),
        onion: texture.onion,
        ghost_layer: texture.ghost_layer,
        view,
        signature: 0,
        text_epoch: texture.text_epoch,
        preview: None,
        look: texture.look,
    });
    for n in 1..=5 {
        ws.stage_view.pan_by(Vec2::new(20., 8.));
        run(&mut ws, &ctx, f64::from(n));
        assert_eq!(ws.pending_render.as_ref().map(|p| p.id), Some(u64::MAX));
    }
    ws.commit_rectangle(Pos2::ZERO, Pos2::new(100., 100.));
    run(&mut ws, &ctx, 6.);
    assert!(ws.pending_render.is_none());
    assert_eq!(
        ws.texture.as_ref().expect("new").key.1,
        ws.active().revision()
    );
}

#[test]
fn exposed_patches_never_double_paint_transparent_artwork() {
    let view = Rect::from_min_size(Pos2::ZERO, Vec2::splat(100.));
    for offset in [0., 40., 120.] {
        let covered = view.shrink(10.).translate(Vec2::splat(offset));
        let strips = render::outside(view, covered);
        let area = view.intersect(covered).size().max(Vec2::ZERO);
        for (i, strip) in strips.iter().enumerate() {
            assert!(view.contains_rect(*strip));
            assert!(!strip.intersect(covered).is_positive());
            assert!(
                strips[..i]
                    .iter()
                    .all(|s| !s.intersect(*strip).is_positive())
            );
        }
        assert_eq!(
            area.x * area.y + strips.iter().map(|r| r.area()).sum::<f32>(),
            view.area()
        );
    }
}

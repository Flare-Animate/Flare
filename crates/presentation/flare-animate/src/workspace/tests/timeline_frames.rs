use super::*;

#[test]
fn a_short_scene_gets_small_frames_not_the_width_of_the_panel() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    // A new document has one frame; its cell is a few points wide, as Animate's is.
    run(&mut ws, &ctx, 0.0);
    run(&mut ws, &ctx, 0.1);
    let width = ws.timeline_frame_width();
    assert!(
        (4.0..=24.0).contains(&width),
        "a frame is {width} points wide"
    );
}

#[test]
fn zoom_widens_and_narrows_the_frames_and_fit_fills_the_panel_with_the_scene() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    run(&mut ws, &ctx, 0.0);
    let normal = ws.timeline_frame_width();
    ws.zoom_timeline(timeline_view::STEP);
    assert!(ws.timeline_frame_width() > normal);
    ws.zoom_timeline(0.1);
    assert!(ws.timeline_frame_width() < normal);
    // Fit widens the cells until the scene's frames fill the panel, or as far as the range
    // allows, never past it: either way no more than a cell or two of empty space is left in
    // view. Past the view the timeline goes on one panel more, to scroll into, so the cells drawn
    // are the scene's and as many again.
    ws.timeline_fit = true;
    run(&mut ws, &ctx, 0.1);
    assert!(!ws.timeline_fit, "it is done once");
    assert!(ws.timeline_zoom > normal / timeline_view::BASE_FRAME_WIDTH);
    let layout = ws.timeline_layout.expect("drawn");
    // A whole number of cells, measured in floating point.
    let cells = ((layout.rect.width() - ws.display.timeline_names) / layout.per_frame).round();
    let frames = ws.scene_frames() as f32;
    assert!(
        ws.timeline_zoom == timeline_view::MAX_ZOOM || cells <= 2.0 * (frames + 2.0),
        "{cells} cells drawn for {frames} frames"
    );
    assert!(!ws.is_dirty(), "the view is not the document");
}

#[test]
fn the_toolbar_says_how_long_the_animation_runs_and_follows_the_rate() {
    let mut ws = workspace();
    let frames = f64::from(ws.scene_frames());
    let fps = ws.document().frame_rate().per_second();
    assert_eq!(
        ws.timeline_length_text(),
        format!("Length {}", flare_core::FrameRate::clock(frames / fps))
    );
    ws.set_frame_rate(fps * 2.0);
    assert_eq!(
        ws.timeline_length_text(),
        format!(
            "Length {}",
            flare_core::FrameRate::clock(frames / fps / 2.0)
        ),
        "twice the rate, half the length"
    );
    // The toolbar draws it.
    let ctx = egui::Context::default();
    flare_ui::icons::install(&ctx);
    let wanted = ws.timeline_length_text();
    let mut seen = false;
    for step in 0..4 {
        let mut out = ctx.run_ui(input(f64::from(step) * 0.1, vec![]), |ui| ws.show(ui));
        out.textures_delta.clear();
        seen = out
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::epaint::Shape::Text(t) if t.galley.text() == wanted));
    }
    assert!(seen, "{wanted} is drawn in the timeline's toolbar");
}

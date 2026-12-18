//! The fifth list of the studio's fixes: a key swaps the colors (K then, X since the twelfth
//! list), a layer shown as outlines is drawn again on the stage at once, and a sound inside a
//! symbol plays on the scene.

use super::*;

#[test]
fn x_swaps_fill_and_stroke_and_the_bucket_has_w() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    run(&mut ws, &ctx, 0.0);
    let (fill, stroke) = (ws.paint.fill, ws.paint.stroke_color);
    pass(
        &mut ws,
        &ctx,
        input(0.1, vec![key(Key::X, Modifiers::NONE)]),
    );
    assert_eq!((ws.paint.fill, ws.paint.stroke_color), (stroke, fill));
    assert_ne!(ws.tool(), Tool::Mirror, "X no longer picks the Mirror");
    pass(
        &mut ws,
        &ctx,
        input(0.2, vec![key(Key::W, Modifiers::NONE)]),
    );
    assert_eq!(ws.tool(), Tool::Bucket);
    for (at, letter) in [(0.3, Key::K), (0.4, Key::S)] {
        pass(&mut ws, &ctx, input(at, vec![key(letter, Modifiers::NONE)]));
        assert_eq!(ws.tool(), Tool::Bucket, "{letter:?} picks no tool now");
    }
}

#[test]
fn a_layer_shown_as_outlines_is_drawn_again_at_once() {
    let mut ws = workspace();
    rect(&mut ws);
    let ctx = egui::Context::default();
    for time in [0.0, 0.1, 0.2] {
        run(&mut ws, &ctx, time);
    }
    let before = ws.frames_rendered;
    let layer = ws.active_layer_id().expect("layer");
    ws.toggle_layer_outlined(layer);
    run(&mut ws, &ctx, 0.3);
    assert!(
        ws.frames_rendered > before,
        "the stage picture was drawn again"
    );
}

/// Plays from frame 0 and gives what the sound card was asked for.
fn played_from_start(ws: &mut Workspace, ctx: &egui::Context, time: f64) -> Vec<String> {
    ws.playing = false;
    run(ws, ctx, time);
    ws.set_frame(0);
    run(ws, ctx, time);
    ws.take_audio_events();
    ws.playing = true;
    run(ws, ctx, time);
    super::sound_helpers::drain_audio(ws)
}

#[test]
fn a_sound_imported_inside_a_symbol_plays_on_the_scene_unless_the_instance_is_silent() {
    let dir = tempfile::tempdir().expect("dir");
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    let symbol = ws.document().symbols()[0].id();
    assert!(ws.enter_symbol(symbol));
    assert!(
        ws.is_enabled(MenuAction::ImportSound),
        "allowed in a symbol"
    );
    ws.import_sound(&wav_file(dir.path(), "a.wav"));
    assert_eq!(
        ws.document().sounds().len(),
        1,
        "in the symbol's own timeline"
    );
    assert!(ws.exit_symbol());
    assert_eq!(
        ws.document().sounds().len(),
        1,
        "joined the project's library"
    );
    let inner = ws.document().symbol(symbol).expect("symbol").timeline();
    assert_eq!(inner.cues().count(), 1);
    run(&mut ws, &ctx, 0.0);
    let events = played_from_start(&mut ws, &ctx, 0.1);
    assert!(events.iter().any(|e| e.starts_with("play@")), "{events:?}");
    ws.select_all();
    assert_eq!(ws.selection_plays_sounds(), Some(true));
    ws.set_selection_plays_sounds(false);
    assert_eq!(ws.selection_plays_sounds(), Some(false));
    let events = played_from_start(&mut ws, &ctx, 0.2);
    assert_eq!(events, vec!["stop"], "a silent instance");
}

#[test]
fn several_layers_are_picked_with_ctrl_or_shift_and_deleted_together() {
    let mut ws = workspace();
    for _ in 0..3 {
        ws.add_layer();
    }
    let layers = |ws: &Workspace| -> Vec<flare_core::LayerId> {
        ws.document().scenes()[0]
            .timeline()
            .layers()
            .iter()
            .map(|l| l.id())
            .collect()
    };
    let all = layers(&ws);
    assert_eq!(all.len(), 4);
    ws.pick_layer(all[0], Modifiers::NONE);
    ws.pick_layer(all[2], Modifiers::COMMAND);
    assert_eq!(ws.picked_layers(), vec![all[2], all[0]]);
    ws.pick_layer(all[2], Modifiers::COMMAND);
    assert_eq!(ws.picked_layers(), vec![all[0]], "Ctrl again takes it away");
    ws.pick_layer(all[2], Modifiers::SHIFT);
    assert_eq!(
        ws.picked_layers().len(),
        3,
        "the run from the first to the third"
    );
    ws.perform(MenuAction::DeleteLayer);
    assert_eq!(layers(&ws), vec![all[3]], "deleted in one step");
    ws.undo();
    assert_eq!(layers(&ws), all);
    // Every layer picked: one stays.
    ws.pick_layer(all[0], Modifiers::NONE);
    ws.pick_layer(all[3], Modifiers::SHIFT);
    ws.perform(MenuAction::DeleteLayer);
    assert_eq!(layers(&ws).len(), 1);
}

#[test]
fn the_library_lists_symbols_and_media_together_and_filters_them() {
    use crate::workspace::symbols::LibrarySection;
    let mut ws = workspace();
    assert_eq!(ws.library.section, LibrarySection::All, "one list at first");
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    let png = flare_runtime::rgba_png(4, 4, &[90; 64]).expect("png");
    ws.import_image_bytes("photo.png", png, false);
    assert!(ws.library.selected_media.is_some());
    let ctx = egui::Context::default();
    ws.show_pane(Pane::Library);
    for (time, section) in [
        (0.0, LibrarySection::All),
        (0.1, LibrarySection::Symbols),
        (0.2, LibrarySection::Media),
    ] {
        ws.library.section = section;
        run(&mut ws, &ctx, time);
    }
    assert_eq!(ws.library.section, LibrarySection::Media);
}

#[test]
fn the_pivot_is_dragged_turns_the_selection_and_goes_along_with_it() {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    ws.handle_radius = 6.0;
    ws.set_tool(Tool::FreeTransform);
    // The rectangle runs 10..110 by 10..60: its middle is the pivot at first.
    assert_eq!(ws.selection_pivot(), Some(Pos2::new(60.0, 35.0)));
    ws.begin_drag(Pos2::new(61.0, 35.0));
    ws.update_drag(Pos2::new(10.0, 10.0));
    ws.end_drag();
    assert_eq!(
        ws.selection_pivot(),
        Some(Pos2::new(10.0, 10.0)),
        "a temporary one"
    );
    // A turn is about it: the pivot stays where it is.
    let drag = Drag {
        frame: flare_tools::free_transform::Frame::upright(ws.selection_bounds().expect("bounds")),
        mode: DragMode::Rotate,
        start: Pos2::new(110.0, 10.0),
        current: Pos2::new(10.0, 110.0),
    };
    let turn = ws.drag_matrix(&drag).expect("a turn");
    let kept = turn.transform_point2(glamx::DVec2::new(10.0, 10.0));
    assert!(
        (kept - glamx::DVec2::new(10.0, 10.0)).length() < 1e-4,
        "{kept:?}"
    );
    // Moving the selection carries it along.
    ws.move_selection(egui::vec2(5.0, 0.0));
    assert_eq!(ws.selection_pivot(), Some(Pos2::new(15.0, 10.0)));
    ws.reset_selection_pivot();
    assert_eq!(ws.selection_pivot(), Some(Pos2::new(65.0, 35.0)));
}

#[test]
fn an_instance_keeps_its_own_pivot_as_an_undoable_edit() {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    ws.handle_radius = 6.0;
    ws.set_tool(Tool::FreeTransform);
    let middle = ws.selection_pivot().expect("pivot");
    ws.set_selection_pivot(Pos2::new(20.0, 50.0));
    let own = ws.selection_pivot().expect("pivot");
    assert!((own - Pos2::new(20.0, 50.0)).length() < 1e-3, "{own:?}");
    assert!(ws.temp_pivot.is_none(), "kept in the instance");
    ws.move_selection(egui::vec2(0.0, 10.0));
    let moved = ws.selection_pivot().expect("pivot");
    assert!((moved - Pos2::new(20.0, 60.0)).length() < 1e-3, "{moved:?}");
    ws.undo();
    ws.undo();
    assert_eq!(ws.selection_pivot(), Some(middle));
}

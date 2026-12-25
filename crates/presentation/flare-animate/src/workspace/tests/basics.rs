use super::*;

#[test]
fn renders_the_stage_and_refreshes_when_content_or_frame_changes() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    run(&mut ws, &ctx, 0.0);
    assert_eq!(ws.texture.as_ref().map(|t| t.key), Some((0, 0, 0)));
    rect(&mut ws);
    run(&mut ws, &ctx, 0.1);
    let after_edit = ws.texture.as_ref().expect("texture").key;
    assert_eq!(after_edit.2, 0);
    assert!(after_edit.1 > 0);
    ws.set_frame(5);
    run(&mut ws, &ctx, 0.2);
    assert_eq!(ws.texture.as_ref().map(|t| t.key.2), Some(5));
}

#[test]
fn untitled_documents_start_clean_with_one_layer() {
    let ws = Workspace::untitled().expect("untitled");
    assert_eq!(layer_count(&ws), 1);
    assert!(!ws.is_dirty());
    assert_eq!(ws.title(), "Untitled - Flare");
}

#[test]
fn a_rectangle_is_one_undo_step_and_tracks_dirty_state() {
    let mut ws = workspace();
    assert!(!ws.is_dirty());
    rect(&mut ws);
    assert_eq!(drawing_count(&ws), 1, "layer and span are added together");
    assert!(ws.is_dirty());
    assert!(ws.title().contains('*'));
    ws.undo();
    assert_eq!(drawing_count(&ws), 0);
    assert!(!ws.is_dirty());
    ws.redo();
    assert_eq!(drawing_count(&ws), 1);
}

#[test]
fn rectangles_get_a_stroke_only_when_outline_is_enabled() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.paint.stroke_enabled = true;
    ws.paint.stroke_color = Color32::from_rgb(1, 2, 3);
    ws.paint.stroke_width = 6.0;
    ws.commit_rectangle(Pos2::new(200.0, 200.0), Pos2::new(260.0, 240.0));
    let stroke_of = |nth: usize| match drawings(&ws).get(nth - 1) {
        Some(Content::Shape(shape)) => shape.stroke(),
        _ => panic!("shape expected"),
    };
    assert_eq!(stroke_of(1), None);
    let stroke = stroke_of(2).expect("outlined rectangle");
    assert_eq!(
        (stroke.width(), stroke.color()),
        (6.0, Rgba8::opaque(1, 2, 3))
    );
}

#[test]
fn clicks_and_degenerate_drags_create_nothing() {
    let mut ws = workspace();
    ws.commit_rectangle(Pos2::new(5.0, 5.0), Pos2::new(5.0, 5.0));
    ws.commit_rectangle(Pos2::new(5.0, 5.0), Pos2::new(5.5, 90.0));
    assert_eq!(layer_count(&ws), 1);
    assert!(!ws.is_dirty());
}

#[test]
fn keyboard_shortcuts_undo_and_redo() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    run(&mut ws, &ctx, 0.0);
    rect(&mut ws);
    let command = Modifiers::COMMAND;
    pass(&mut ws, &ctx, input(0.1, vec![key(Key::Z, command)]));
    assert_eq!(drawing_count(&ws), 0);
    pass(&mut ws, &ctx, input(0.2, vec![key(Key::Y, command)]));
    assert_eq!(drawing_count(&ws), 1);
}

#[test]
fn escape_cancels_a_drag_without_committing() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    run(&mut ws, &ctx, 0.0);
    ws.drag = Some(Drag {
        frame: flare_tools::free_transform::Frame::upright(Rect::NOTHING),
        mode: DragMode::Draw,
        start: Pos2::new(1.0, 1.0),
        current: Pos2::new(50.0, 50.0),
    });
    pass(
        &mut ws,
        &ctx,
        input(0.1, vec![key(Key::Escape, Modifiers::NONE)]),
    );
    assert!(ws.drag.is_none());
    assert!(ws.drag_cancelled);
    assert_eq!(layer_count(&ws), 1);
}

#[test]
fn playback_advances_at_the_document_frame_rate_and_loops() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    rect(&mut ws); // makes the scene 24 frames long
    run(&mut ws, &ctx, 0.0);
    ws.playing = true;
    run(&mut ws, &ctx, 0.0);
    run(&mut ws, &ctx, 0.5);
    assert_eq!(ws.frame(), 12);
    run(&mut ws, &ctx, 1.0);
    assert_eq!(ws.frame(), 0, "24 fps over 24 frames wraps around");
    ws.playing = false;
    run(&mut ws, &ctx, 5.0);
    assert_eq!(ws.frame(), 0);
}

#[test]
fn frames_are_clamped_to_the_scene() {
    let mut ws = blank_workspace();
    ws.set_frame(10_000);
    assert_eq!(ws.frame(), 0, "an empty scene has a single frame");
    let mut ws = workspace();
    rect(&mut ws);
    ws.set_frame(10_000);
    assert_eq!(ws.frame(), 23);
}

#[test]
fn save_and_open_round_trip_and_unsaved_work_opens_beside_not_over_it() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("a.flare");
    let mut ws = workspace();
    ws.save();
    assert_eq!(ws.take_dialog(), Some(DialogRequest::SaveAs));
    rect(&mut ws);
    ws.save_as(&path);
    assert!(!ws.is_dirty());
    assert_eq!(ws.path(), Some(path.as_path()));

    rect(&mut ws);
    ws.open(&path);
    assert_eq!(ws.tabs().len(), 2, "the file opened in a tab of its own");
    assert_eq!(drawing_count(&ws), 1, "the saved copy is on show");
    ws.switch_to_tab(0);
    assert_eq!(drawing_count(&ws), 2, "dirty work was not replaced");

    ws.save();
    let mut other = workspace();
    other.open(&path);
    assert_eq!(drawing_count(&other), 2);
    assert_eq!(other.path(), Some(path.as_path()));
}

#[test]
fn failed_open_reports_and_keeps_the_current_document() {
    let dir = tempfile::tempdir().expect("dir");
    let mut ws = workspace();
    ws.open(&dir.path().join("missing.flare"));
    assert!(ws.status().is_some_and(|s| s.contains("Cannot open")));
    assert_eq!(layer_count(&ws), 1);
}

#[test]
fn screen_positions_map_to_stage_coordinates_kept_on_the_pasteboard() {
    let rect = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(400.0, 225.0)); // half scale
    let extent = Vec2::new(800.0, 450.0);
    // Fitted, the stage fills the panel exactly.
    let mut view = StageView::default();
    assert_eq!(
        screen_to_stage(&view, rect, extent, Pos2::new(100.0, 50.0)),
        Pos2::ZERO
    );
    assert_eq!(
        screen_to_stage(&view, rect, extent, Pos2::new(300.0, 162.5)),
        Pos2::new(400.0, 225.0)
    );
    // Off the stage is the pasteboard: a point there is where it is, not pulled to the edge.
    assert_eq!(
        screen_to_stage(&view, rect, extent, Pos2::new(50.0, 25.0)),
        Pos2::new(-100.0, -50.0)
    );
    // Past the pasteboard (twice the longer side, 1600, beyond each edge), it stops.
    assert_eq!(
        screen_to_stage(&view, rect, extent, Pos2::new(-9999.0, 9999.0)),
        Pos2::new(-1600.0, 2050.0)
    );
    // Turned half way round, the panel's top left corner is over the stage's bottom right.
    view.set_rotation_degrees(180.0);
    let corner = screen_to_stage(&view, rect, extent, rect.min);
    assert!(
        (corner - Pos2::new(800.0, 450.0)).length() < 0.01,
        "{corner:?}"
    );
}

#[test]
fn select_tool_selects_the_shape_under_the_pointer_and_clears_on_empty_space() {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    assert!(ws.has_selection());
    ws.begin_drag(Pos2::new(700.0, 400.0));
    assert!(!ws.has_selection());
    assert!(
        matches!(ws.drag.map(|d| d.mode), Some(DragMode::Marquee { .. })),
        "nothing to move: a selection box starts"
    );
}

#[test]
fn dragging_a_selection_moves_it_as_one_undo_step() {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    let before = ws.document().clone();
    ws.begin_drag(Pos2::new(50.0, 30.0));
    ws.update_drag(Pos2::new(80.0, 20.0));
    assert_eq!(
        ws.document(),
        &before,
        "the document is untouched mid-gesture"
    );
    ws.end_drag();
    assert_eq!(shape_bounds(&ws).min, Pos2::new(40.0, 0.0));
    ws.undo();
    assert_eq!(ws.document(), &before);
    assert!(ws.has_selection(), "the span still exists after undo");
}

#[test]
fn cancelled_and_switched_gestures_commit_nothing() {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    let before = ws.document().clone();
    ws.begin_drag(Pos2::new(50.0, 30.0));
    ws.update_drag(Pos2::new(300.0, 300.0));
    ws.cancel_drag();
    ws.end_drag();
    assert_eq!(ws.document(), &before);

    ws.begin_drag(Pos2::new(50.0, 30.0));
    ws.update_drag(Pos2::new(300.0, 300.0));
    ws.set_tool(Tool::Rectangle);
    ws.end_drag();
    assert_eq!(ws.document(), &before);
}

#[test]
fn delete_removes_the_selection_and_undo_brings_it_back() {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    ws.delete_selection();
    assert_eq!(spans_of(&ws, 1), 0);
    assert!(!ws.has_selection());
    ws.undo();
    assert_eq!(spans_of(&ws, 1), 1);
}

#[test]
fn convert_to_symbol_then_place_instances_from_the_library() {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    assert!(ws.can_convert_selection());
    ws.convert_selection_to_symbol();
    assert_eq!(ws.document().symbols().len(), 1);
    assert!(ws.library.selected.is_some());
    assert!(
        ws.has_selection(),
        "the instance span takes the shape's place"
    );
    assert!(!ws.can_convert_selection(), "an instance is not a shape");

    let layers = layer_count(&ws);
    ws.place_selected_symbol();
    assert_eq!(layer_count(&ws), layers + 1);
    ws.undo();
    assert_eq!(layer_count(&ws), layers);
    ws.undo();
    assert_eq!(ws.document().symbols().len(), 0);
    assert!(
        ws.library.selected.is_none(),
        "stale library selection is dropped"
    );
}

#[test]
fn placing_without_a_library_selection_explains_itself() {
    let mut ws = workspace();
    ws.place_selected_symbol();
    assert!(ws.status().is_some_and(|s| s.contains("library")));
    assert_eq!(layer_count(&ws), 1);
}

#[test]
fn delete_and_f8_shortcuts_act_on_the_selection() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    draw_and_select(&mut ws);
    run(&mut ws, &ctx, 0.0);
    pass(
        &mut ws,
        &ctx,
        input(0.1, vec![key(Key::F8, Modifiers::NONE)]),
    );
    assert!(ws.document().symbols().is_empty(), "F8 asks first");
    assert!(ws.symbol_dialog().is_some());
    // Return answers the Convert to Symbol dialog with OK.
    pass(
        &mut ws,
        &ctx,
        input(0.15, vec![key(Key::Enter, Modifiers::NONE)]),
    );
    assert!(ws.symbol_dialog().is_none());
    assert_eq!(ws.document().symbols().len(), 1);
    pass(
        &mut ws,
        &ctx,
        input(0.2, vec![key(Key::Delete, Modifiers::NONE)]),
    );
    assert_eq!(spans_of(&ws, 1), 0);
}

#[test]
fn stage_edits_are_undoable_and_invalid_sizes_are_refused() {
    let mut ws = workspace();
    let original = ws.document().stage();
    ws.set_stage_size(400, 200);
    assert_eq!(
        (
            ws.document().stage().width(),
            ws.document().stage().height()
        ),
        (400, 200)
    );
    assert!(ws.is_dirty());
    ws.set_stage_background(Rgba8::opaque(1, 2, 3));
    assert_eq!(ws.document().stage().background(), Rgba8::opaque(1, 2, 3));
    assert_eq!(ws.document().stage().width(), 400, "size is kept");
    ws.undo();
    ws.undo();
    assert_eq!(ws.document().stage(), original);

    ws.set_stage_size(0, 100);
    assert!(ws.status().is_some_and(|s| s.contains("stage sides")));
    assert_eq!(ws.document().stage(), original);
    let before = ws.document().clone();
    ws.set_stage_background(original.background());
    assert_eq!(
        ws.document(),
        &before,
        "an unchanged background is not an edit"
    );
}

#[test]
fn placement_and_rendering_follow_the_document_stage() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    ws.set_stage_size(400, 200);
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    ws.place_selected_symbol();
    let scene = ws.scene_id().expect("scene");
    let layer = ws.document().scenes()[0]
        .timeline()
        .layers()
        .last()
        .expect("layer")
        .id();
    let placed = ops::span_bounds(
        ws.document(),
        scene,
        SpanRef {
            layer,
            start: 0,
            element: 0,
        },
    )
    .expect("bounds");
    assert_eq!(placed.center(), Pos2::new(200.0, 100.0));
    run(&mut ws, &ctx, 0.0);
    assert!(ws.texture.is_some());
    assert_eq!(ws.stage_extent(), Vec2::new(400.0, 200.0));
}

#[test]
fn drawing_leaves_its_layer_active_and_frame_ops_act_on_it() {
    let mut ws = workspace();
    rect(&mut ws);
    assert_eq!(
        ws.active_layer_id(),
        Some(ws.document().scenes()[0].timeline().layers()[0].id())
    );
    assert_eq!(active_spans(&ws), vec![(0, 24)]);
    ws.set_frame(10);
    ws.frame_edit(FrameOp::InsertKeyframe);
    assert_eq!(active_spans(&ws), vec![(0, 10), (10, 14)]);
    // Already a keyframe at 10: F7 puts the blank one on the next frame, and the playhead goes.
    ws.frame_edit(FrameOp::InsertBlankKeyframe);
    assert_eq!(active_spans(&ws), vec![(0, 10), (10, 1), (11, 13)]);
    assert_eq!(ws.frame(), 11);
    ws.undo();
    ws.set_frame(3);
    ws.frame_edit(FrameOp::InsertFrame);
    assert_eq!(active_spans(&ws), vec![(0, 11), (11, 14)]);
    ws.frame_edit(FrameOp::RemoveFrame);
    assert_eq!(active_spans(&ws), vec![(0, 10), (10, 14)]);
    ws.set_frame(10);
    ws.frame_edit(FrameOp::ClearKeyframe);
    assert_eq!(active_spans(&ws), vec![(0, 24)]);
    ws.undo();
    assert_eq!(
        active_spans(&ws),
        vec![(0, 10), (10, 14)],
        "each operation is one undo step"
    );
}

#[test]
fn selecting_a_layer_redirects_frame_operations() {
    let mut ws = workspace();
    rect(&mut ws);
    let drawn = ws.active_layer_id().expect("the layer drawn on");
    ws.add_layer();
    let empty = ws.active_layer_id().expect("the new layer");
    assert_ne!(drawn, empty);
    ws.select_layer(empty);
    ws.frame_edit(FrameOp::InsertFrame);
    assert_eq!(ws.status(), None);
    assert_eq!(
        active_spans(&ws),
        vec![(0, 1)],
        "the new layer had no frames: it gets a blank one at the playhead, as in Animate"
    );
    ws.select_layer(drawn);
    ws.frame_edit(FrameOp::InsertFrame);
    assert_eq!(
        active_spans(&ws),
        vec![(0, 25)],
        "the layer drawn on is extended"
    );
    assert_eq!(drawing_count(&ws), 1);
}

#[test]
fn a_project_read_by_the_front_end_opens_clean_in_place_of_a_blank_one_and_beside_a_used_one() {
    let mut source = blank_workspace();
    rect(&mut source);
    let document = source.document().clone();
    let mut ws = blank_workspace();
    assert!(ws.is_blank());
    ws.open_loaded("film.flare", document.clone());
    assert_eq!(ws.document(), &document, "it replaced the blank one");
    assert!(!ws.is_dirty(), "a file just opened has nothing unsaved");
    assert_eq!(ws.tabs().len(), 1);
    assert!(ws.status().is_some_and(|s| s.contains("film.flare")));
    // The next one does not replace work.
    let mut other = blank_workspace();
    rect(&mut other);
    other.set_stage_size(300, 300);
    let second = other.document().clone();
    ws.open_loaded("second.flare", second.clone());
    assert_eq!(ws.tabs().len(), 2, "beside, not over");
    assert_eq!(ws.document(), &second);
}

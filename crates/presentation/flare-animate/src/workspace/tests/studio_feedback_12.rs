//! The twelfth list of the studio's fixes: a selection on the stage shown in the timeline, F6 and
//! F7 where a layer has no frames yet, Paste that comes however the system sends it, and the
//! Properties panel on the Tool tab after a tool is picked.

use super::layer_names::click;
use super::*;
use egui::PointerButton;

fn screen_of(ws: &Workspace, at: Pos2) -> Pos2 {
    ws.stage_view
        .to_screen(ws.stage_panel, ws.stage_extent(), at)
}

fn settled(ws: &mut Workspace) -> (egui::Context, f64) {
    let ctx = egui::Context::default();
    for time in [0.0, 0.05, 0.1] {
        run(ws, &ctx, time);
    }
    (ctx, 0.2)
}

#[test]
fn a_click_on_the_stage_selects_the_layer_and_frame_of_what_it_picks() {
    // Two rectangles in the middle of the stage, the second on a new layer above the first.
    let mut ws = workspace();
    ws.commit_rectangle(Pos2::new(300.0, 200.0), Pos2::new(400.0, 300.0));
    ws.add_layer();
    ws.commit_rectangle(Pos2::new(600.0, 200.0), Pos2::new(700.0, 300.0));
    ws.set_tool(Tool::Select);
    let layers: Vec<LayerId> = ws.document().scenes()[0]
        .timeline()
        .layers()
        .iter()
        .map(Layer::id)
        .collect();
    let (top, bottom) = (layers[0], layers[1]);
    ws.select_layer(top);
    let (ctx, mut time) = settled(&mut ws);
    // The first rectangle is on the lower layer.
    let at = screen_of(&ws, Pos2::new(350.0, 250.0));
    click(&mut ws, &ctx, &mut time, at, PointerButton::Primary);
    assert_eq!(ws.selected.map(|s| s.layer), Some(bottom));
    assert_eq!(ws.active_layer_id(), Some(bottom), "the layer follows");
    let range = ws.frame_range.expect("a frame is selected");
    assert_eq!(
        (range.layer, range.from, range.to),
        (bottom, ws.frame, ws.frame)
    );
    // Shift adds the other one: both layers' frames are selected. (A second press soon after
    // the first would be a double click.)
    time += 1.0;
    run(&mut ws, &ctx, time);
    let other = screen_of(&ws, Pos2::new(650.0, 250.0));
    for pressed in [None, Some(true), Some(false)] {
        time += 0.05;
        let event = match pressed {
            None => Event::PointerMoved(other),
            Some(pressed) => Event::PointerButton {
                pos: other,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::SHIFT,
            },
        };
        let shifted = vec![Event::ModifiersChanged(Modifiers::SHIFT), event];
        pass(&mut ws, &ctx, input(time, shifted));
    }
    assert_eq!(ws.selection_all().len(), 2);
    assert_eq!(ws.selected_frame_layers(), vec![bottom, top]);
    // A click on empty stage leaves the timeline as it was.
    time += 1.0;
    let let_go = vec![Event::ModifiersChanged(Modifiers::NONE)];
    pass(&mut ws, &ctx, input(time, let_go));
    let empty = screen_of(&ws, Pos2::new(500.0, 400.0));
    click(&mut ws, &ctx, &mut time, empty, PointerButton::Primary);
    assert!(!ws.has_selection());
    assert_eq!(ws.active_layer_id(), Some(bottom));
}

#[test]
fn f6_and_f7_on_a_layer_with_no_frames_make_the_frames_before() {
    for action in [MenuAction::InsertKeyframe, MenuAction::InsertBlankKeyframe] {
        let mut ws = blank_workspace();
        // The playhead rests in the empty cells, where a click in the timeline leaves it.
        ws.set_frame_in_view(6, 100);
        ws.perform(action);
        assert_eq!(active_spans(&ws), vec![(0, 6), (6, 1)], "{action:?}");
        assert!(ws.status.is_none(), "{:?}", ws.status);
    }
}

#[test]
fn paste_comes_as_a_picture_or_a_bare_key_too_and_copy_puts_text_on_the_clipboard() {
    let pastes = [
        Event::PasteImage(std::sync::Arc::new(egui::ColorImage::filled(
            [1, 1],
            Color32::WHITE,
        ))),
        key(Key::V, Modifiers::COMMAND),
    ];
    for paste in pastes {
        let mut ws = workspace();
        rect(&mut ws);
        ws.select_all();
        let ctx = egui::Context::default();
        run(&mut ws, &ctx, 0.0);
        let mut out = ctx.run_ui(input(0.1, vec![Event::Copy]), |ui| ws.show(ui));
        out.textures_delta.clear();
        let told = out
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c, egui::OutputCommand::CopyText(text) if !text.is_empty()));
        assert!(told, "the system's clipboard holds text after a copy");
        let before = drawing_count(&ws);
        pass(&mut ws, &ctx, input(0.2, vec![paste.clone()]));
        assert_eq!(drawing_count(&ws), before + 1, "{paste:?} pastes");
    }
}

#[test]
fn a_tool_picked_shows_the_tool_tab_even_after_a_frame_was_clicked_and_a_stroke_drawn() {
    let mut ws = workspace();
    rect(&mut ws);
    let layer = ws.active_layer_id().expect("layer");
    ws.click_frame(layer, 0);
    assert_eq!(ws.props_context(), PropsContext::Object);
    ws.set_tool(Tool::Brush);
    assert_eq!(ws.props_context(), PropsContext::Tool);
    ws.set_tool(Tool::Rectangle);
    ws.begin_drag(Pos2::new(200.0, 200.0));
    ws.update_drag(Pos2::new(260.0, 240.0));
    ws.end_drag();
    assert_eq!(ws.props_context(), PropsContext::Tool, "drawing keeps it");
    ws.set_tool(Tool::Select);
    assert_eq!(ws.props_context(), PropsContext::Tool);
}

#[test]
fn the_library_makes_folders_and_symbols_go_in_and_out_of_them() {
    let (mut ws, symbol) = with_symbol();
    let name = |ws: &Workspace| {
        ws.document()
            .symbol(symbol)
            .map(|s| s.name().to_owned())
            .expect("symbol")
    };
    let before = name(&ws);
    ws.new_library_folder();
    let (made, typed) = ws.library.renaming_folder.clone().expect("named at once");
    assert_eq!(made, typed, "a folder at the top is its own name");
    assert!(
        ws.library_folders().contains(&made),
        "an empty folder is listed"
    );
    ws.library.renaming_folder = None;
    ws.rename_library_folder(&made, "Hero");
    assert_eq!(ws.library_folders(), ["Hero"]);
    ws.move_symbols_to_folder(&[symbol], "Hero");
    assert_eq!(name(&ws), format!("Hero/{before}"));
    // A folder inside it, and the symbol moved down into it.
    ws.library.selected_folder = Some("Hero".to_owned());
    ws.new_library_folder();
    let (inner, _) = ws.library.renaming_folder.take().expect("named");
    ws.rename_library_folder(&inner, "Parts");
    ws.move_symbols_to_folder(&[symbol], "Hero/Parts");
    assert_eq!(name(&ws), format!("Hero/Parts/{before}"));
    // Renaming the outer folder carries everything in it; deleting it keeps the symbol.
    ws.rename_library_folder("Hero", "Micotuco");
    assert_eq!(name(&ws), format!("Micotuco/Parts/{before}"));
    ws.remove_library_folder("Micotuco");
    assert_eq!(name(&ws), format!("Parts/{before}"));
    ws.undo();
    assert_eq!(
        name(&ws),
        format!("Micotuco/Parts/{before}"),
        "one undo step"
    );
}

#[test]
fn a_color_picked_with_a_drawing_selected_paints_it_in_one_step() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.select_all();
    let ctx = egui::Context::default();
    run(&mut ws, &ctx, 0.0);
    let steps = ws.active().undo_labels().len();
    ws.paint.fill = Color32::from_rgb(0, 0, 255);
    run(&mut ws, &ctx, 0.1);
    ws.paint.fill = Color32::from_rgb(0, 200, 0);
    run(&mut ws, &ctx, 0.2);
    assert_eq!(selected_shape(&ws).fill(), Rgba8::opaque(0, 200, 0));
    assert_eq!(
        ws.active().undo_labels().len(),
        steps + 2,
        "a step each, unheld"
    );
    // A gradient chosen in the panel is laid across it.
    ws.paint.gradient_enabled = true;
    ws.paint.gradient_radial = true;
    run(&mut ws, &ctx, 0.3);
    let gradient = selected_shape(&ws).gradient().expect("a gradient");
    assert_eq!(gradient.kind(), flare_document::GradientKind::Radial);
    // Nothing selected, nothing changes.
    ws.clear_selection();
    let before = ws.active().revision();
    ws.paint.fill = Color32::WHITE;
    run(&mut ws, &ctx, 0.4);
    assert_eq!(ws.active().revision(), before);
}

#[test]
fn the_gradient_transform_tool_moves_a_radial_gradient_in_one_step_and_escape_takes_it_back() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.select_all();
    ws.paint.gradient_enabled = true;
    ws.paint.gradient_radial = true;
    ws.apply_gradient_to_shape(ws.selected.expect("selected"));
    let placed = selected_shape(&ws).gradient().expect("radial");
    ws.clear_selection();
    ws.set_tool(Tool::GradientTransform);
    let point = |p: flare_core::DocumentPoint| Pos2::new(p.as_vec().x as f32, p.as_vec().y as f32);
    let centre = point(placed.from());
    // The first press picks the shape and takes its round handle at once.
    ws.begin_drag(centre);
    assert!(ws.gradient_transform_held());
    let steps = ws.active().undo_labels().len();
    ws.update_drag(centre + Vec2::new(5.0, 0.0));
    ws.update_drag(centre + Vec2::new(10.0, 4.0));
    ws.end_drag();
    let moved = selected_shape(&ws).gradient().expect("still radial");
    assert_eq!(moved.kind(), flare_document::GradientKind::Radial);
    let shift = moved.from().as_vec() - placed.from().as_vec();
    assert!(
        (shift.x - 10.0).abs() < 1e-3 && (shift.y - 4.0).abs() < 1e-3,
        "{shift:?}"
    );
    assert_eq!(ws.active().undo_labels().len(), steps + 1, "one step");
    // A drag cancelled takes its change back.
    ws.begin_drag(point(moved.to()));
    ws.update_drag(point(moved.to()) + Vec2::new(20.0, 0.0));
    ws.cancel_drag();
    ws.end_drag();
    assert_eq!(selected_shape(&ws).gradient(), Some(moved));
}

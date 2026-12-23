//! The thirteenth list of the studio's fixes: simple drawing selected shows dots, Break Apart on
//! a drawing object, Delete keeping the keyframe, F6 on selected frames, the Properties tab in
//! front for a new tool, folder renaming in the Library and the map of layer parents.

use super::layer_names::click;
use super::*;
use egui::PointerButton;

#[test]
fn a_drawing_object_has_its_box_and_simple_drawing_its_dots_on_the_ink_alone() {
    let mut ws = blank_workspace();
    ws.paint.object_drawing = true;
    // A drawing object: the blue box, no dots.
    draw_and_select(&mut ws);
    let look = ws.selection_look(1.0);
    assert_eq!(look.boxes.len(), 1);
    assert!(look.dots.is_empty());

    // Break Apart makes it simple drawing: dots over its ink, inside the rectangle, and no box.
    ws.break_apart_selection();
    assert!(ws.has_selection(), "still selected");
    let look = ws.selection_look(1.0);
    assert!(look.boxes.is_empty(), "no box: {:?}", look.boxes);
    // The rectangle covers 10..110 x 10..60: about one dot every 4 units of it.
    assert!(look.dots.len() > 200, "{} dots", look.dots.len());
    let around = Rect::from_min_max(Pos2::new(8.0, 8.0), Pos2::new(112.0, 62.0));
    assert!(look.dots.iter().all(|d| around.contains(*d)));
    // Zoomed in twice as far, twice as many dots each way.
    let closer = ws.selection_look(2.0);
    assert!(closer.dots.len() > look.dots.len() * 3);
}

/// A workspace drawn a few times with the Library in front, as the studio keeps it.
fn with_library_shown() -> (egui::Context, Workspace, f64) {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    flare_ui::icons::install(&ctx);
    ws.show_pane(flare_dock::Pane::Library);
    let mut time = 0.0;
    super::layer_names::settle(&mut ws, &ctx, &mut time);
    (ctx, ws, time)
}

#[test]
fn a_new_folder_takes_the_name_typed_for_it() {
    let (ctx, mut ws, mut time) = with_library_shown();
    ws.new_library_folder();
    super::layer_names::settle(&mut ws, &ctx, &mut time);
    assert!(
        ws.library.renaming_folder.is_some(),
        "its name is asked for"
    );
    time += 0.1;
    let select_all = key(Key::A, Modifiers::COMMAND);
    pass(&mut ws, &ctx, input(time, vec![select_all]));
    time += 0.1;
    pass(&mut ws, &ctx, input(time, vec![Event::Text("Hero".into())]));
    time += 0.1;
    pass(
        &mut ws,
        &ctx,
        input(time, vec![key(Key::Enter, Modifiers::NONE)]),
    );
    super::layer_names::settle(&mut ws, &ctx, &mut time);
    assert!(
        ws.library.renaming_folder.is_none(),
        "Enter ends the naming"
    );
    assert_eq!(ws.library_folders(), ["Hero"]);
}

#[test]
fn a_folder_is_renamed_from_the_bar_or_a_double_click_and_a_click_elsewhere_keeps_the_name() {
    let (ctx, mut ws, mut time) = with_library_shown();
    ws.new_library_folder();
    ws.library.renaming_folder = None;
    let made = ws.library_folders()[0].clone();
    // Its name, chosen by a click: the bar's Rename is the folder's.
    ws.library.selected_folder = Some(made.clone());
    ws.library.selected = None;
    super::layer_names::settle(&mut ws, &ctx, &mut time);
    let at = super::layer_names::find(&mut ws, &ctx, time, vec![], &made).expect("listed");
    for _ in 0..2 {
        click(&mut ws, &ctx, &mut time, at, PointerButton::Primary);
    }
    super::layer_names::settle(&mut ws, &ctx, &mut time);
    let (target, text) = ws
        .library
        .renaming_folder
        .as_mut()
        .expect("a double click names it");
    assert_eq!(target, &made);
    *text = "Props".to_owned();
    // A click on the stage ends it, keeping the name typed.
    let stage = ws.stage_panel.center();
    click(&mut ws, &ctx, &mut time, stage, PointerButton::Primary);
    super::layer_names::settle(&mut ws, &ctx, &mut time);
    assert!(ws.library.renaming_folder.is_none());
    assert_eq!(ws.library_folders(), ["Props"]);
}

#[test]
fn deleting_every_drawing_of_a_keyframe_leaves_the_keyframe_empty() {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    ws.delete_selection();
    assert_eq!(active_spans(&ws).len(), 1, "the keyframe stays");
    assert_eq!(active_layer(&ws).spans()[0].content(), &Content::Empty);
    assert!(!ws.has_selection());
    ws.undo();
    assert_eq!(drawing_count(&ws), 1, "one undo step");
}

#[test]
fn f6_on_selected_frames_makes_every_one_a_keyframe() {
    let mut ws = workspace();
    rect(&mut ws);
    let (scene, layer) = (
        ws.scene_id().expect("scene"),
        ws.active_layer_id().expect("layer"),
    );
    let held = active_layer(&ws).spans()[0].retimed(0, NonZeroU32::new(5).expect("5"));
    ws.active_mut()
        .apply([
            Command::RemoveSpan {
                scene,
                layer,
                start: 0,
            },
            Command::InsertSpan {
                scene,
                layer,
                span: held,
            },
        ])
        .expect("five frames");
    ws.set_frame(1);
    ws.select_frames(layer, 1, 3);
    ws.frame_edit(FrameOp::InsertKeyframe);
    assert_eq!(active_spans(&ws), vec![(0, 1), (1, 1), (2, 1), (3, 2)]);
    ws.undo();
    assert_eq!(active_spans(&ws), vec![(0, 5)], "one undo step");
    // One frame selected is the plain F6.
    ws.set_frame(2);
    ws.select_frames(layer, 2, 2);
    ws.frame_edit(FrameOp::InsertKeyframe);
    assert_eq!(active_spans(&ws), vec![(0, 2), (2, 3)]);
}

#[test]
fn picking_a_tool_puts_the_properties_tab_in_front_of_the_library() {
    let mut ws = workspace();
    ws.show_pane(flare_dock::Pane::Library);
    let properties = ws
        .panels
        .layout
        .tree
        .tiles
        .find_pane(&flare_dock::Pane::Properties)
        .expect("docked");
    assert!(!ws.panels.layout.tree.active_tiles().contains(&properties));
    ws.set_tool(Tool::Brush);
    assert!(
        ws.panels.layout.tree.active_tiles().contains(&properties),
        "Properties is in front"
    );
    assert_eq!(ws.props_context(), PropsContext::Tool);
}

#[test]
fn the_parent_map_shows_who_follows_whom_and_a_click_selects_the_layer_on_the_stage() {
    let (mut ws, _) = with_symbol();
    let arm = ws.active_layer_id().expect("the symbol's layer");
    ws.add_layer();
    ws.commit_rectangle(Pos2::new(200.0, 10.0), Pos2::new(240.0, 40.0));
    let hand = ws.active_layer_id().expect("the new layer");
    assert_ne!(arm, hand);
    ws.set_layer_parent(hand, Some(arm));
    assert_eq!(ws.parent_name(hand).as_deref(), Some("Layer 1"));

    let ctx = egui::Context::default();
    flare_ui::icons::install(&ctx);
    ws.toggle_parent_map();
    let mut time = 0.0;
    super::layer_names::settle(&mut ws, &ctx, &mut time);
    let hand_name = ws.layer(hand).expect("hand").name().to_owned();
    let follows = super::layer_names::find(&mut ws, &ctx, time, vec![], "follows Layer 1");
    assert!(follows.is_some(), "the follower says what it follows");
    // A click on the arm's name in the map selects the arm's instance on the stage.
    ws.clear_selection();
    ws.select_layer(hand);
    let at = super::layer_names::find(&mut ws, &ctx, time, vec![], "Layer 1").expect("listed");
    click(&mut ws, &ctx, &mut time, at, PointerButton::Primary);
    assert_eq!(ws.active_layer_id(), Some(arm));
    let selected = ws.selected.expect("the arm's instance is selected");
    assert_eq!(selected.layer, arm);
    assert_ne!(hand_name, "Layer 1");
}

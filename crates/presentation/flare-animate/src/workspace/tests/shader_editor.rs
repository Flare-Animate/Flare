//! The node editor of the Shaders panel: new graphs, nodes added, connected, cut and taken out,
//! each batch one undo step, loops and wrong types refused and said, and the plugs clicked and
//! dragged with the pointer.

use super::*;
use crate::workspace::panels::shader_layout::layout;
use flare_core::ShaderNode;
use flare_editor::shader_edit::{NodeKind, ShaderEdit};

fn graph(ws: &Workspace) -> flare_core::ShaderGraph {
    let name = ws.shaders.selected.clone().expect("a graph is chosen");
    ws.document()
        .shader_assets()
        .iter()
        .find(|a| a.name() == name)
        .expect("in the project")
        .graph()
        .clone()
}

fn panel(ws: &mut Workspace, ctx: &egui::Context, time: f64, events: Vec<Event>) {
    let mut out = ctx.run_ui(input(time, events), |ui| ws.shaders_panel(ui));
    out.textures_delta.clear();
}

fn click(pos: Pos2, button: egui::PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// The panel drawn a few times so its canvas has a place.
fn drawn(ws: &mut Workspace, ctx: &egui::Context, time: &mut f64) {
    for _ in 0..3 {
        *time += 0.1;
        panel(ws, ctx, *time, vec![]);
    }
}

/// Clicks `at` and lets go.
fn tap(
    ws: &mut Workspace,
    ctx: &egui::Context,
    time: &mut f64,
    at: Pos2,
    button: egui::PointerButton,
) {
    for events in [
        vec![Event::PointerMoved(at)],
        vec![click(at, button, true)],
        vec![click(at, button, false)],
        vec![],
    ] {
        *time += 0.1;
        panel(ws, ctx, *time, events);
    }
}

/// Where plugs are on the screen: the canvas's corner and the layout's points.
fn plugs(
    ws: &Workspace,
) -> (
    Pos2,
    Pos2,
    Vec<crate::workspace::panels::shader_layout::NodeBox>,
) {
    let canvas = ws.shaders.canvas.expect("the canvas was drawn");
    let (boxes, _) = layout(&graph(ws));
    (canvas.min, Pos2::ZERO, boxes)
}

#[test]
fn new_graphs_get_names_one_undo_step_and_the_choice() {
    let mut ws = workspace();
    assert!(ws.new_shader_graph(""));
    assert_eq!(ws.shaders.selected.as_deref(), Some("Shader 1"));
    assert!(ws.new_shader_graph("  "));
    assert_eq!(ws.shaders.selected.as_deref(), Some("Shader 2"));
    assert!(ws.new_shader_graph("Glow"));
    assert_eq!(ws.document().shader_assets().len(), 3);
    assert!(!ws.new_shader_graph("Glow"), "a name the project has");
    assert!(ws.status().is_some_and(|s| s.contains("Glow")));
    ws.undo();
    assert_eq!(
        ws.document().shader_assets().len(),
        2,
        "one undo for one graph"
    );
}

#[test]
fn nodes_are_added_connected_and_the_graph_still_renders_as_one_undo_step_each() {
    let mut ws = workspace();
    ws.new_shader_graph("g");
    assert!(ws.add_shader_node(NodeKind::Constant));
    assert_eq!(ws.shaders.node, Some(6), "the node added is chosen");
    assert!(ws.edit_shader(&[ShaderEdit::SetValue {
        node: 6,
        value: 1.0
    }]));
    // The constant into the color's green input (node 5, slot 1).
    assert!(ws.connect_shader_nodes(5, 1, 6));
    let g = graph(&ws);
    let out = flare_render::render_shader(&g, 4, 4, 0.0).expect("renders");
    assert_eq!(out.rgba()[1], 255, "green is full");
    ws.undo();
    assert_ne!(graph(&ws), g, "one undo takes the connection back");
    ws.undo();
    ws.undo();
    assert_eq!(graph(&ws).nodes().len(), 6, "and the rest");
}

#[test]
fn a_loop_a_wrong_type_and_a_missing_node_are_refused_and_said_and_change_nothing() {
    let mut ws = workspace();
    ws.new_shader_graph("g");
    ws.add_shader_node(NodeKind::Sin);
    let before = graph(&ws);
    let revision = ws.active().revision();
    let sine = ws.shaders.node.expect("chosen");
    assert!(
        !ws.connect_shader_nodes(sine, 0, sine),
        "a node reading itself"
    );
    assert!(
        ws.status().is_some_and(|s| s.contains("loop")),
        "{:?}",
        ws.status()
    );
    assert!(
        !ws.connect_shader_nodes(5, 0, 0),
        "a color where a number goes"
    );
    assert!(ws.status().is_some_and(|s| s.contains("takes a number")));
    assert!(!ws.connect_shader_nodes(99, 0, 0));
    assert!(!ws.edit_shader(&[ShaderEdit::SetValue {
        node: 0,
        value: f32::NAN
    }]));
    assert_eq!(graph(&ws), before);
    assert_eq!(ws.active().revision(), revision);
    ws.shaders.selected = None;
    assert!(!ws.add_shader_node(NodeKind::Sin), "no graph chosen");
}

#[test]
fn removing_cutting_the_output_and_pruning() {
    let mut ws = workspace();
    ws.new_shader_graph("g");
    // Blue's channel node (3) is cut from the color: a fresh constant reads in its place.
    assert!(ws.disconnect_shader_input(5, 2));
    let g = graph(&ws);
    assert!(matches!(g.nodes()[g.output()], ShaderNode::Color(_)));
    ws.edit_shader(&[ShaderEdit::Prune]);
    assert_eq!(
        graph(&ws).nodes().len(),
        6,
        "the cut channel went, a constant came"
    );
    assert!(!ws.disconnect_shader_input(0, 0), "a node with no inputs");
    // The output cannot be removed; another node can, and what read it is rewired.
    assert!(!ws.remove_shader_node(graph(&ws).output()));
    ws.shaders.node = Some(1);
    assert!(ws.remove_shader_node(1));
    assert_eq!(ws.shaders.node, None);
    assert!(ws.edit_shader(&[ShaderEdit::AddNode {
        op: NodeKind::SourceColor,
        inputs: vec![],
        value: None,
        channel: None
    }]));
    let fresh = ws.shaders.node.expect("chosen");
    assert!(ws.edit_shader(&[ShaderEdit::SetOutput { node: fresh }]));
    assert_eq!(graph(&ws).output(), ws.shaders.node.expect("followed"));
}

#[test]
fn the_layout_reads_left_to_right_and_every_plug_has_a_place() {
    let mut ws = workspace();
    ws.new_shader_graph("g");
    let g = graph(&ws);
    let (boxes, size) = layout(&g);
    assert_eq!(boxes.len(), g.nodes().len());
    assert_eq!(boxes[0].depth, 0, "the source color starts");
    assert_eq!(boxes[1].depth, 1, "a channel reads it");
    assert_eq!(boxes[5].depth, 2, "the color reads the channels");
    assert_eq!(boxes[5].inputs.len(), 4);
    assert!(boxes[0].inputs.is_empty());
    for (i, b) in boxes.iter().enumerate() {
        assert!(b.rect.max.x <= size.x && b.rect.max.y <= size.y, "{i} fits");
        assert_eq!(b.output.x, b.rect.max.x);
        for other in &boxes[i + 1..] {
            assert!(!b.rect.intersects(other.rect), "boxes do not overlap");
        }
        for input in &b.inputs {
            assert_eq!(input.x, b.rect.min.x);
        }
    }
    // A wire never runs backward: each input is to the right of what feeds it.
    for (i, node) in g.nodes().iter().enumerate() {
        for source in flare_editor::shader_edit::inputs_of(node) {
            assert!(boxes[source].rect.max.x < boxes[i].rect.min.x);
        }
    }
}

#[test]
fn a_click_on_an_output_then_an_input_connects_and_a_right_click_cuts() {
    let mut ws = workspace();
    ws.new_shader_graph("g");
    ws.add_shader_node(NodeKind::Constant);
    ws.edit_shader(&[ShaderEdit::SetValue {
        node: 6,
        value: 1.0,
    }]);
    let ctx = egui::Context::default();
    let mut time = 0.0;
    drawn(&mut ws, &ctx, &mut time);
    let (origin, _, boxes) = plugs(&ws);
    let output = origin + boxes[6].output.to_vec2();
    let input = origin + boxes[5].inputs[0].to_vec2();
    tap(
        &mut ws,
        &ctx,
        &mut time,
        output,
        egui::PointerButton::Primary,
    );
    assert_eq!(ws.shaders.pending, Some(6), "the output waits for an input");
    tap(
        &mut ws,
        &ctx,
        &mut time,
        input,
        egui::PointerButton::Primary,
    );
    assert_eq!(ws.shaders.pending, None);
    let g = graph(&ws);
    let ShaderNode::Color([red, ..]) = g.nodes()[g.output()] else {
        panic!("a color");
    };
    assert!(
        matches!(g.nodes()[red], ShaderNode::Constant(v) if v == 1.0),
        "red reads the constant"
    );
    // The graph may have been put in order again: find the plug where it is now.
    drawn(&mut ws, &ctx, &mut time);
    let (origin, _, boxes) = plugs(&ws);
    let input = origin + boxes[g.output()].inputs[0].to_vec2();
    tap(
        &mut ws,
        &ctx,
        &mut time,
        input,
        egui::PointerButton::Secondary,
    );
    let cut = graph(&ws);
    let ShaderNode::Color([red, ..]) = cut.nodes()[cut.output()] else {
        panic!("a color");
    };
    assert!(
        matches!(cut.nodes()[red], ShaderNode::Constant(v) if v == 0.0),
        "red reads a fresh 0"
    );
}

#[test]
fn dragging_from_an_output_to_an_input_connects_and_a_type_mismatch_is_said() {
    let mut ws = workspace();
    ws.new_shader_graph("g");
    ws.add_shader_node(NodeKind::UvX);
    let ctx = egui::Context::default();
    let mut time = 0.0;
    drawn(&mut ws, &ctx, &mut time);
    let (origin, _, boxes) = plugs(&ws);
    let from = origin + boxes[6].output.to_vec2();
    let to = origin + boxes[5].inputs[3].to_vec2();
    for events in [
        vec![Event::PointerMoved(from)],
        vec![click(from, egui::PointerButton::Primary, true)],
        vec![Event::PointerMoved(from + (to - from) * 0.5)],
        vec![Event::PointerMoved(to)],
        vec![click(to, egui::PointerButton::Primary, false)],
        vec![],
    ] {
        time += 0.1;
        panel(&mut ws, &ctx, time, events);
    }
    let g = graph(&ws);
    let ShaderNode::Color([.., alpha]) = g.nodes()[g.output()] else {
        panic!("a color");
    };
    assert!(
        matches!(g.nodes()[alpha], ShaderNode::UvX),
        "alpha reads the x coordinate"
    );

    // A channel reads a color, so a number node is refused.
    let revision = ws.active().revision();
    ws.add_shader_node(NodeKind::Channel);
    let channel = ws.shaders.node.expect("chosen");
    let uv = graph(&ws)
        .nodes()
        .iter()
        .position(|n| matches!(n, ShaderNode::UvX))
        .expect("the x coordinate");
    assert!(!ws.connect_shader_nodes(channel, 0, uv));
    assert!(ws.status().is_some_and(|s| s.contains("takes a color")));
    assert!(
        ws.active().revision() > revision,
        "the node added counted, the refusal did not"
    );
}

#[test]
fn the_constant_and_channel_settings_commit_one_undo_step_and_the_preview_follows() {
    let mut ws = workspace();
    ws.new_shader_graph("g");
    ws.add_shader_node(NodeKind::Constant);
    let ctx = egui::Context::default();
    let mut time = 0.0;
    drawn(&mut ws, &ctx, &mut time);
    assert!(ws.shaders.preview.is_some(), "the preview is drawn");
    ws.shaders.draft = Some((6, 0.5));
    drawn(&mut ws, &ctx, &mut time);
    let shown = ws
        .shaders
        .preview
        .as_ref()
        .map(|(g, _)| g.clone())
        .expect("preview");
    assert!(
        matches!(shown.nodes()[6], ShaderNode::Constant(v) if v == 0.5),
        "the draft is shown before it is kept"
    );
    assert!(
        matches!(graph(&ws).nodes()[6], ShaderNode::Constant(v) if v == 0.0),
        "and not yet in the project"
    );
    assert!(ws.edit_shader(&[ShaderEdit::SetChannel {
        node: 1,
        channel: 3
    }]));
    assert!(matches!(graph(&ws).nodes()[1], ShaderNode::Channel(0, 3)));
    assert_eq!(ws.shaders.draft, None, "a committed edit clears the draft");
}

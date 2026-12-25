//! The sixth list of the studio's fixes: paint poured inside a shape of its colour is one drawing
//! with it, every panel keeps a tab to move it by, and a bug caught in a frame leaves the editor
//! working.

use flare_dock::Pane;
use flare_input::{InputSample, PointerKind};

use super::*;

/// A loop drawn with `tool` in Merge Drawing, in one colour, around (150, 150).
fn loop_drawn(tool: Tool) -> Workspace {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    ws.set_tool(tool);
    ws.brush_size = 8.0;
    ws.paint.fill = Color32::from_rgb(200, 30, 30);
    ws.paint.stroke_color = Color32::from_rgb(200, 30, 30);
    ws.freehand = (0..=60)
        .filter_map(|i| {
            let a = f64::from(i) / 60.0 * std::f64::consts::TAU;
            InputSample::new(
                150.0 + 60.0 * a.cos(),
                150.0 + 60.0 * a.sin(),
                1.0,
                PointerKind::Pen,
            )
        })
        .collect();
    ws.finish_freehand(1.0);
    ws
}

#[test]
fn paint_poured_inside_a_brush_loop_of_its_colour_is_one_drawing_with_it() {
    let mut ws = loop_drawn(Tool::Brush);
    assert_eq!(drawing_count(&ws), 1);
    ws.set_tool(Tool::Bucket);
    ws.click_with_tool(Pos2::new(150.0, 150.0), false);
    let drawn = drawings(&ws);
    assert_eq!(drawn.len(), 1, "one drawing, not the loop and the paint");
    let Content::Shape(shape) = &drawn[0] else {
        panic!("a shape");
    };
    assert!(shape.is_merged(), "still merged drawing");
    // Smooth softens it, selected with a click.
    ws.set_tool(Tool::Select);
    ws.select_at(Pos2::new(150.0, 150.0), false);
    ws.perform(MenuAction::SmoothShape);
    assert_eq!(ws.status(), None, "smoothed, not refused");
}

#[test]
fn paint_poured_in_object_drawing_stays_a_drawing_of_its_own() {
    let mut ws = loop_drawn(Tool::Brush);
    ws.paint.object_drawing = true;
    ws.set_tool(Tool::Bucket);
    ws.click_with_tool(Pos2::new(150.0, 150.0), false);
    assert_eq!(drawing_count(&ws), 2);
}

#[test]
fn a_panel_dropped_beside_another_gets_its_tab_row_back() {
    let mut ws = workspace();
    ws.panels.layout.dock(Pane::Color);
    ws.panels.layout.reveal(Pane::Color);
    let tree = &mut ws.panels.layout.tree;
    let color = tree.tiles.find_pane(&Pane::Color).expect("docked");
    let stack = tree.tiles.parent_of(color).expect("in a stack");
    if let Some(egui_tiles::Tile::Container(container)) = tree.tiles.get_mut(stack) {
        container.remove_child(color);
    }
    // What a drop at the side of another panel leaves: the panel alone in a row.
    let root = tree.root().expect("a root");
    if let Some(egui_tiles::Tile::Container(container)) = tree.tiles.get_mut(root) {
        container.add_child(color);
    }
    let ctx = egui::Context::default();
    run(&mut ws, &ctx, 0.0);
    run(&mut ws, &ctx, 0.1);
    let tree = &ws.panels.layout.tree;
    let color = tree.tiles.find_pane(&Pane::Color).expect("still docked");
    let parent = tree.tiles.parent_of(color).and_then(|p| tree.tiles.get(p));
    assert!(
        matches!(
            parent,
            Some(egui_tiles::Tile::Container(egui_tiles::Container::Tabs(_)))
        ),
        "a tab to drag it by"
    );
    // The stage stays without one.
    let stage = tree.tiles.find_pane(&Pane::Stage).expect("the stage");
    let parent = tree.tiles.parent_of(stage).and_then(|p| tree.tiles.get(p));
    assert!(!matches!(
        parent,
        Some(egui_tiles::Tile::Container(egui_tiles::Container::Tabs(_)))
    ));
}

#[test]
fn after_a_fault_the_editor_drops_what_was_half_done_and_says_so() {
    let mut ws = workspace();
    ws.set_tool(Tool::Subselection);
    ws.recover_from_fault();
    assert_eq!(ws.tool(), Tool::Select);
    assert!(ws.status().is_some(), "the status bar says what happened");
}

#![allow(clippy::expect_used)]

use egui_tiles::{Container, Tile, TileId, Tree};

use super::*;
use crate::arrange::find;

fn in_a_stack(tree: &Tree<Pane>, pane: Pane) -> bool {
    let tile = find(tree, pane).expect("docked");
    matches!(
        tree.tiles.parent_of(tile).and_then(|p| tree.tiles.get(p)),
        Some(Tile::Container(Container::Tabs(_)))
    )
}

/// The default layout with Info taken out of the strip and dropped bare beside the stack on the
/// right, as egui_tiles leaves a panel dropped on the edge of a split.
fn info_bare_under_the_side_stack() -> Layout {
    let mut layout = default_layout();
    layout.strip.retain(|p| *p != Pane::Info);
    let tree = &mut layout.tree;
    let properties = find(tree, Pane::Properties).expect("docked");
    let stack = tree.tiles.parent_of(properties).expect("stack");
    let row = tree.tiles.parent_of(stack).expect("row");
    let info = tree.tiles.insert_pane(Pane::Info);
    let column = tree.tiles.insert_vertical_tile(vec![stack, info]);
    if let Some(Tile::Container(Container::Linear(linear))) = tree.tiles.get_mut(row) {
        let at = linear
            .children
            .iter()
            .position(|c| *c == stack)
            .expect("in the row");
        linear.children[at] = column;
    }
    check(&layout).expect("complete");
    layout
}

#[test]
fn a_panel_dropped_bare_in_a_split_is_given_a_stack_of_its_own() {
    let mut layout = info_bare_under_the_side_stack();
    assert!(!in_a_stack(&layout.tree, Pane::Info));
    stack_lone_panels(&mut layout.tree);
    assert!(in_a_stack(&layout.tree, Pane::Info));
    assert!(in_a_stack(&layout.tree, Pane::Properties));
    check(&layout).expect("still complete");
}

#[test]
fn the_tool_strip_and_the_stage_stay_without_a_tab_row() {
    let mut layout = info_bare_under_the_side_stack();
    stack_lone_panels(&mut layout.tree);
    assert!(!in_a_stack(&layout.tree, Pane::Tools));
    assert!(!in_a_stack(&layout.tree, Pane::Stage));
    assert!(in_a_stack(&layout.tree, Pane::Timeline));
}

#[test]
fn a_stack_left_with_one_panel_keeps_its_tab_row_when_the_dock_tidies_it() {
    let mut layout = default_layout();
    layout.collapse(Pane::Library).expect("collapses");
    layout.collapse(Pane::Assets).expect("collapses");
    layout.tree.simplify(&simplification());
    assert!(in_a_stack(&layout.tree, Pane::Properties));
    check(&layout).expect("complete");
}

#[test]
fn a_saved_layout_with_a_bare_panel_opens_with_the_panel_in_a_stack() {
    let saved = to_json(&info_bare_under_the_side_stack()).expect("saves");
    let opened = from_json(&saved).expect("opens");
    assert!(in_a_stack(&opened.tree, Pane::Info));
    assert!(!in_a_stack(&opened.tree, Pane::Stage));
}

#[test]
fn a_bare_panel_at_the_root_becomes_a_stack_at_the_root() {
    let mut tiles = egui_tiles::Tiles::default();
    let info = tiles.insert_pane(Pane::Info);
    let mut tree = Tree::new(egui::Id::unique("root"), info, tiles);
    stack_lone_panels(&mut tree);
    let root = tree.root().expect("root");
    assert!(matches!(
        tree.tiles.get(root),
        Some(Tile::Container(Container::Tabs(tabs))) if tabs.children == vec![info]
    ));
}

#[test]
fn a_panel_outside_the_tree_is_left_alone() {
    let mut tiles = egui_tiles::Tiles::default();
    let stage = tiles.insert_pane(Pane::Stage);
    let orphan: TileId = tiles.insert_pane(Pane::Info);
    let mut tree = Tree::new(egui::Id::unique("orphan"), stage, tiles);
    let before = tree.tiles.len();
    stack_lone_panels(&mut tree);
    assert_eq!(tree.tiles.len(), before);
    assert_eq!(tree.tiles.parent_of(orphan), None);
    assert_eq!(tree.root(), Some(stage));
}

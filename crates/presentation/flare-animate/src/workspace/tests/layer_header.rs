//! The buttons over the layer toggles turn one toggle of every layer on or off.

use super::layer_names::{click, settle};
use super::*;
use crate::workspace::layer_header::{LayerColumn, set_all_to};
use egui::PointerButton;

fn three_layers() -> Workspace {
    let mut ws = workspace();
    ws.perform(MenuAction::NewLayer);
    ws.perform(MenuAction::NewLayer);
    assert_eq!(layer_count(&ws), 3);
    ws
}

fn every(ws: &Workspace, toggle: impl Fn(&Layer) -> bool) -> Vec<bool> {
    ws.document().scenes()[0]
        .timeline()
        .layers()
        .iter()
        .map(toggle)
        .collect()
}

#[test]
fn a_column_is_turned_off_when_every_layer_has_it_and_on_otherwise_but_solo_goes_when_any_has_it() {
    assert_eq!(set_all_to(LayerColumn::Eye, &[true, true]), Some(false));
    assert_eq!(set_all_to(LayerColumn::Eye, &[true, false]), Some(true));
    assert_eq!(set_all_to(LayerColumn::Lock, &[false, false]), Some(true));
    assert_eq!(set_all_to(LayerColumn::Solo, &[false, true]), Some(false));
    assert_eq!(set_all_to(LayerColumn::Solo, &[false, false]), Some(true));
    assert_eq!(set_all_to(LayerColumn::Sound, &[]), None);
}

#[test]
fn the_eye_over_the_layers_hides_and_shows_them_all_in_one_undo_step() {
    let mut ws = three_layers();
    ws.toggle_all_layers(LayerColumn::Eye);
    assert_eq!(every(&ws, Layer::is_visible), vec![false; 3]);
    ws.perform(MenuAction::Undo);
    assert_eq!(every(&ws, Layer::is_visible), vec![true; 3], "one step");
    // With one hidden, the button shows them all.
    let first = ws.document().scenes()[0].timeline().layers()[0].id();
    ws.toggle_layer_visible(first);
    ws.toggle_all_layers(LayerColumn::Eye);
    assert_eq!(every(&ws, Layer::is_visible), vec![true; 3]);
}

#[test]
fn lock_sound_solo_and_outline_buttons_set_every_layer() {
    let mut ws = three_layers();
    ws.toggle_all_layers(LayerColumn::Lock);
    assert_eq!(every(&ws, Layer::is_locked), vec![true; 3]);
    ws.toggle_all_layers(LayerColumn::Sound);
    assert_eq!(every(&ws, Layer::is_muted), vec![true; 3]);
    ws.toggle_all_layers(LayerColumn::Solo);
    assert_eq!(every(&ws, Layer::is_solo), vec![true; 3]);
    ws.toggle_all_layers(LayerColumn::Solo);
    assert_eq!(every(&ws, Layer::is_solo), vec![false; 3]);
    ws.toggle_all_layers(LayerColumn::Outline);
    let outlined = every(&ws, |l| ws.is_layer_outlined(l.id()));
    assert_eq!(outlined, vec![true; 3]);
    ws.toggle_all_layers(LayerColumn::Outline);
    let outlined = every(&ws, |l| ws.is_layer_outlined(l.id()));
    assert_eq!(outlined, vec![false; 3]);
}

#[test]
fn a_click_on_the_eye_over_the_names_hides_every_layer() {
    let (ctx, mut ws) = (egui::Context::default(), three_layers());
    flare_ui::icons::install(&ctx);
    let mut time = 0.0;
    settle(&mut ws, &ctx, &mut time);
    let l = ws.timeline_layout.expect("the timeline was drawn");
    let eye = Pos2::new(l.label_edge - 45.0, l.ruler_top + 10.0);
    click(&mut ws, &ctx, &mut time, eye, PointerButton::Primary);
    assert_eq!(every(&ws, Layer::is_visible), vec![false; 3]);
    assert_eq!(ws.frame, 0, "the playhead stays where it was");
}

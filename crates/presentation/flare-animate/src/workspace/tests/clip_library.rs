//! Copy in one tab and Paste in another: the clipboards go along, and what the copied art needs
//! from its document's library comes with it. Frames copied from several layers paste onto as
//! many.

use super::*;

/// The symbol an instance on the first layer's keyframe at frame 0 shows.
fn placed_symbol(ws: &Workspace) -> Option<SymbolId> {
    ws.document().scenes()[0]
        .timeline()
        .layers()
        .iter()
        .flat_map(|l| l.spans())
        .flat_map(|s| s.elements())
        .find_map(|c| match c {
            Content::Instance(i) => Some(i.symbol()),
            _ => None,
        })
}

/// A workspace with a drawing turned into a symbol and selected, and a second tab opened beside
/// it; the first tab is shown.
fn symbol_and_a_second_tab() -> (Workspace, SymbolId) {
    let mut ws = workspace();
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    let symbol = placed_symbol(&ws).expect("an instance");
    ws.new_tab();
    assert_eq!(ws.tabs().len(), 2);
    ws.switch_to_tab(0);
    (ws, symbol)
}

#[test]
fn a_symbol_copied_in_one_tab_is_pasted_in_another_with_its_symbol() {
    let (mut ws, symbol) = symbol_and_a_second_tab();
    ws.perform(MenuAction::Copy);
    ws.switch_to_tab(1);
    assert!(
        ws.document().symbol(symbol).is_none(),
        "a document of its own"
    );
    assert!(ws.is_enabled(MenuAction::Paste), "the copy came along");
    ws.perform(MenuAction::Paste);
    assert!(ws.status().is_none(), "{:?}", ws.status());
    assert!(
        ws.document().symbol(symbol).is_some(),
        "the symbol came too"
    );
    assert_eq!(placed_symbol(&ws), Some(symbol));
    // One undo step takes back the paste and the symbol it brought.
    ws.perform(MenuAction::Undo);
    assert!(ws.document().symbol(symbol).is_none());
    assert_eq!(placed_symbol(&ws), None);
    // Pasted again it comes once.
    ws.perform(MenuAction::Paste);
    ws.perform(MenuAction::Paste);
    let named = ws
        .document()
        .symbols()
        .iter()
        .filter(|s| s.id() == symbol)
        .count();
    assert_eq!(named, 1);
}

#[test]
fn frames_copied_in_one_tab_are_pasted_in_another_with_their_symbol() {
    let (mut ws, symbol) = symbol_and_a_second_tab();
    let layer = ws.active_layer_id().expect("layer");
    ws.select_frames(layer, 0, 1);
    ws.perform(MenuAction::CopyFrames);
    ws.switch_to_tab(1);
    assert!(ws.is_enabled(MenuAction::PasteFrames));
    ws.perform(MenuAction::PasteFrames);
    assert!(ws.status().is_none(), "{:?}", ws.status());
    assert!(ws.document().symbol(symbol).is_some());
    assert_eq!(placed_symbol(&ws), Some(symbol));
}

#[test]
fn frames_of_several_layers_paste_onto_as_many_and_new_layers_are_made_for_the_rest() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.perform(MenuAction::NewLayer);
    ws.commit_rectangle(Pos2::new(200.0, 200.0), Pos2::new(240.0, 240.0));
    let ids: Vec<LayerId> = ws.document().scenes()[0]
        .timeline()
        .layers()
        .iter()
        .map(Layer::id)
        .collect();
    assert_eq!(ids.len(), 2);
    // A box over both layers' first two frames.
    ws.select_frames(ids[0], 0, 1);
    ws.frame_range_more = vec![ids[1]];
    ws.copy_frames();
    let clips = ws.frame_clipboard.clone().expect("copied");
    assert_eq!(clips.layers.len(), 2, "a clip a layer");
    assert_eq!(clips.length(), 2);
    // Pasted from the bottom layer at frame 10: it takes the first, a new layer the second.
    ws.select_layer(ids[1]);
    ws.frame_range = None;
    ws.set_frame(10);
    ws.paste_frames();
    assert!(ws.status().is_none(), "{:?}", ws.status());
    let layers = ws.document().scenes()[0].timeline().layers();
    assert_eq!(layers.len(), 3, "one layer made");
    assert_eq!(layers[1].id(), ids[1]);
    assert!(layers[1].span_at(10).is_some_and(|s| s.start() == 10));
    assert!(layers[2].span_at(10).is_some_and(|s| s.start() == 10));
    assert_eq!(
        layers[2].name(),
        layers[1].name(),
        "named after the second layer copied"
    );
    assert_eq!(
        ws.selected_frame_layers(),
        vec![ids[1], layers[2].id()],
        "what was pasted is selected"
    );
}

//! The model of the person's own the figure wears: importing, choosing, cycling, removing, and
//! placing the figure wearing it, each one undo step.

use super::*;

const PYRAMID: &[u8] = b"v 0 0 0\nv 1 0 0\nv 1 0 1\nv 0 0 1\nv 0.5 4 0.5\n\
                         f 1 2 5\nf 2 3 5\nf 3 4 5\nf 4 1 5\nf 1 4 3 2\n";

#[test]
fn importing_a_model_stores_it_wears_it_and_one_undo_takes_it_back() {
    let mut ws = workspace();
    assert_eq!(ws.mannequin_model_name(), None);
    assert!(ws.import_mannequin_model("spire", PYRAMID));
    assert_eq!(ws.mannequin_model_name(), Some("spire"));
    assert_eq!(ws.document().model_assets().len(), 1);
    assert!(ws.mannequin_model().is_some());
    assert!(ws.status().is_some_and(|s| s.contains("spire")));
    ws.perform(MenuAction::Undo);
    assert!(ws.document().model_assets().is_empty());
    assert_eq!(
        ws.mannequin_model_name(),
        None,
        "a model an undo took out is not worn"
    );
    assert!(ws.mannequin_model().is_none());
    ws.perform(MenuAction::Redo);
    assert_eq!(
        ws.mannequin_model_name(),
        Some("spire"),
        "and redo wears it again"
    );
}

#[test]
fn a_file_that_is_not_a_model_is_reported_and_changes_nothing() {
    let mut ws = workspace();
    for bytes in [&b"v 0 0 0\n"[..], b"not a model", b"", b"glTF\x02\0\0\0"] {
        assert!(!ws.import_mannequin_model("bad", bytes), "{bytes:?}");
        assert!(ws.status().is_some_and(|s| s.contains("bad")), "said so");
    }
    assert!(
        !ws.import_mannequin_model("  ", PYRAMID),
        "a name is needed"
    );
    assert!(ws.document().model_assets().is_empty());
    assert_eq!(ws.mannequin_model_name(), None);
    ws.mannequin_model_failed("x", "the file is larger than a model may be");
    assert!(ws.status().is_some_and(|s| s.contains("larger")));
}

#[test]
fn choosing_cycling_and_removing_models() {
    let mut ws = workspace();
    ws.import_mannequin_model("one", PYRAMID);
    ws.import_mannequin_model("two", PYRAMID);
    assert_eq!(ws.mannequin_model_names(), ["one", "two"]);
    assert!(
        !ws.use_mannequin_model(Some("nobody")),
        "there is no such model"
    );
    assert!(ws.use_mannequin_model(None));
    assert_eq!(ws.mannequin_model_name(), None);
    assert!(ws.use_mannequin_model(Some(" one ")));
    ws.perform(MenuAction::NextMannequinModel);
    assert_eq!(ws.mannequin_model_name(), Some("two"));
    ws.perform(MenuAction::NextMannequinModel);
    assert_eq!(
        ws.mannequin_model_name(),
        None,
        "past the last, the built-in body"
    );
    ws.perform(MenuAction::NextMannequinModel);
    assert_eq!(ws.mannequin_model_name(), Some("one"));
    assert!(ws.remove_mannequin_model());
    assert_eq!(ws.mannequin_model_names(), ["two"]);
    assert_eq!(ws.mannequin_model_name(), None);
    assert!(
        !ws.remove_mannequin_model(),
        "the built-in body is not removed"
    );
}

#[test]
fn the_menu_asks_for_a_model_file() {
    let mut ws = workspace();
    assert!(ws.is_enabled(MenuAction::ImportMannequinModel));
    assert!(ws.is_enabled(MenuAction::NextMannequinModel));
    ws.perform(MenuAction::ImportMannequinModel);
    assert_eq!(
        ws.dialog,
        Some(crate::workspace::DialogRequest::ImportMannequinModel)
    );
}

#[test]
fn the_panel_shows_the_models_and_the_figure_is_placed_wearing_one() {
    let mut ws = workspace();
    let ctx = egui::Context::default();
    ws.import_mannequin_model("spire", PYRAMID);
    for step in 0..3 {
        panel(&mut ws, &ctx, f64::from(step) * 0.1, vec![]);
    }
    assert!(
        ws.mannequin.shown.is_some(),
        "the view is drawn with the model"
    );
    let worn = ws.mannequin.shown.as_ref().map(|s| s.picture.clone());
    ws.use_mannequin_model(None);
    for step in 3..6 {
        panel(&mut ws, &ctx, f64::from(step) * 0.1, vec![]);
    }
    assert_ne!(
        worn,
        ws.mannequin.shown.as_ref().map(|s| s.picture.clone()),
        "another picture without the model"
    );

    let size = |ws: &Workspace| {
        let Content::Bitmap(shown) = ws.document().scenes()[0].timeline().layers()[0].spans()[0]
            .content()
            .clone()
        else {
            panic!("a bitmap");
        };
        let bitmap = ws
            .document()
            .bitmap(shown.bitmap())
            .expect("in the library");
        (bitmap.width(), bitmap.height())
    };
    assert!(ws.place_mannequin());
    let plain = size(&ws);
    ws.use_mannequin_model(Some("spire"));
    assert!(ws.place_mannequin());
    assert_ne!(plain, size(&ws), "the spire is not the built-in body");
}

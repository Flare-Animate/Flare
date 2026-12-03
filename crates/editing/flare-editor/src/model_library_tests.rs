#![allow(clippy::expect_used)]

use flare_core::{DocumentId, FrameRate};
use flare_document::MAX_MODEL_ASSETS;
use flare_history::EditorSession;

use super::*;

const PYRAMID: &str = "v 0 0 0\nv 2 0 0\nv 2 0 2\nv 0 0 2\nv 1 3 1\n\
                       f 1 2 5\nf 2 3 5\nf 3 4 5\nf 4 1 5\nf 1 4 3 2\n";

fn session() -> EditorSession {
    let rate = FrameRate::new(24, 1).expect("rate");
    EditorSession::new(Document::new(DocumentId::new(), rate, vec![], vec![]).expect("doc"))
}

#[test]
fn a_model_is_imported_then_replaced_by_name_and_one_undo_takes_each_back() {
    let mut session = session();
    let (add, summary) = import(session.document(), " hero ", PYRAMID.as_bytes()).expect("add");
    assert_eq!((summary.name.as_str(), summary.triangles), ("hero", 6));
    session.apply([add]).expect("apply");
    assert_eq!(list(session.document()), vec![summary.clone()]);
    let model = load(session.document(), "hero").expect("loads");
    assert_eq!(model.vertex_count(), 5);
    let (again, _) = import(session.document(), "hero", PYRAMID.as_bytes()).expect("replace");
    session.apply([again]).expect("apply");
    assert_eq!(session.document().model_assets().len(), 1, "same name");
    assert!(session.undo());
    assert_eq!(session.document().model_assets().len(), 1);
    assert!(session.undo());
    assert!(session.document().model_assets().is_empty());
}

#[test]
fn remove_takes_one_out_and_a_missing_one_is_refused() {
    let mut session = session();
    let (add, _) = import(session.document(), "hero", PYRAMID.as_bytes()).expect("add");
    session.apply([add]).expect("apply");
    assert_eq!(
        remove(session.document(), "nobody"),
        Err(ModelLibraryError::Missing("nobody".to_owned()))
    );
    assert_eq!(
        load(session.document(), "nobody").expect_err("missing"),
        ModelLibraryError::Missing("nobody".to_owned())
    );
    let gone = remove(session.document(), "hero").expect("remove");
    session.apply([gone]).expect("apply");
    assert!(list(session.document()).is_empty());
}

#[test]
fn bad_names_and_files_are_refused_before_anything_is_stored() {
    let session = session();
    for name in ["", "  ", "a\nb"] {
        assert_eq!(
            import(session.document(), name, PYRAMID.as_bytes()).expect_err("name"),
            ModelLibraryError::Model(ModelError::Name)
        );
    }
    let error = import(session.document(), "x", b"v 1 2 3\n").expect_err("no triangles");
    assert_eq!(error, ModelLibraryError::Model(ModelError::Empty));
    assert!(session.document().model_assets().is_empty());
}

#[test]
fn a_ninth_model_is_refused_when_the_command_is_applied() {
    let mut session = session();
    for n in 0..MAX_MODEL_ASSETS {
        let (add, _) =
            import(session.document(), &format!("m{n}"), PYRAMID.as_bytes()).expect("add");
        session.apply([add]).expect("apply");
    }
    let (ninth, _) = import(session.document(), "one more", PYRAMID.as_bytes()).expect("add");
    assert!(session.apply([ninth]).is_err());
    assert_eq!(session.document().model_assets().len(), MAX_MODEL_ASSETS);
}

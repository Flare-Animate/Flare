#![allow(clippy::expect_used)]

use super::*;
use flare_core::{DocumentId, FrameRate, LayerId, SceneId};
use flare_document::{Layer, Scene, Symbol, Timeline};
use flare_history::EditorSession;

fn library(names: &[&str]) -> (EditorSession, Vec<SymbolId>) {
    let symbols: Vec<Symbol> = names
        .iter()
        .map(|name| {
            let layer = Layer::new(LayerId::new(), "Layer 1", vec![]).expect("layer");
            Symbol::new(SymbolId::new(), *name, Timeline::new(vec![layer]))
        })
        .collect();
    let ids = symbols.iter().map(Symbol::id).collect();
    let scene = Scene::new(SceneId::new(), "Scene 1", Timeline::new(vec![]));
    let rate = FrameRate::new(24, 1).expect("rate");
    let document = Document::new(DocumentId::new(), rate, vec![scene], symbols).expect("doc");
    (EditorSession::new(document), ids)
}

fn names(session: &EditorSession) -> Vec<String> {
    session
        .document()
        .symbols()
        .iter()
        .map(|s| s.name().to_owned())
        .collect()
}

#[test]
fn a_path_is_split_into_its_folders_and_its_name() {
    assert_eq!(folder_of("MICOTUCO/_partes/HEAD"), "MICOTUCO/_partes");
    assert_eq!(leaf_of("MICOTUCO/_partes/HEAD"), "HEAD");
    assert_eq!((folder_of("HEAD"), leaf_of("HEAD")), ("", "HEAD"));
    assert_eq!(folders_of(["A/B/c", "A/d", "e", "F/g"]), ["A", "A/B", "F"]);
    assert!(is_within("A/B/c", "A/B") && is_within("A/B", "A/B"));
    assert!(!is_within("A/Bc", "A/B"));
}

#[test]
fn symbols_move_into_and_out_of_folders_as_one_step() {
    let (mut session, ids) = library(&["HEAD", "Parts/EYES", "TAIL"]);
    let commands =
        move_to_folder(session.document(), &[ids[0], ids[2]], "Hero/Parts").expect("moves");
    session.apply(commands).expect("applies");
    assert_eq!(
        names(&session),
        ["Hero/Parts/HEAD", "Parts/EYES", "Hero/Parts/TAIL"]
    );
    let commands = move_to_folder(session.document(), &[ids[1]], "").expect("to the top");
    session.apply(commands).expect("applies");
    assert_eq!(names(&session)[1], "EYES");
    session.undo();
    assert_eq!(names(&session)[1], "Parts/EYES", "one undo step");
    // A name the folder already has is refused, and nothing changes.
    let (session, ids) = library(&["HEAD", "A/HEAD"]);
    assert_eq!(
        move_to_folder(session.document(), &[ids[0]], "A"),
        Err(SymbolError::NameTaken)
    );
}

#[test]
fn a_folder_is_renamed_or_taken_away_with_what_is_in_it() {
    let (mut session, _) = library(&["A/B/c", "A/B/D/e", "A/Bc", "f"]);
    let commands = rename_folder(session.document(), "A/B", "A/Z").expect("renames");
    session.apply(commands).expect("applies");
    assert_eq!(names(&session), ["A/Z/c", "A/Z/D/e", "A/Bc", "f"]);
    let commands = remove_folder(session.document(), "A/Z").expect("removes");
    session.apply(commands).expect("applies");
    assert_eq!(names(&session), ["A/c", "A/D/e", "A/Bc", "f"]);
    assert_eq!(
        rename_folder(session.document(), "A", " / "),
        Err(SymbolError::NameEmpty)
    );
    // Taking the folder away would give two symbols one name.
    let (session, _) = library(&["A/x", "x"]);
    assert_eq!(
        remove_folder(session.document(), "A"),
        Err(SymbolError::NameTaken)
    );
}

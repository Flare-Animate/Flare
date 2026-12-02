#![allow(clippy::expect_used)]

use flare_core::{DocumentId, FrameRate, ShaderNode};
use flare_history::EditorSession;

use super::*;
use crate::shader_edit::{NodeKind, ShaderEdit};

fn graph(red: f32) -> ShaderGraph {
    ShaderGraph::new(
        vec![
            ShaderNode::Constant(red),
            ShaderNode::Constant(0.0),
            ShaderNode::Constant(1.0),
            ShaderNode::Color([0, 1, 1, 2]),
        ],
        3,
    )
    .expect("graph")
}

fn session() -> EditorSession {
    let rate = FrameRate::new(24, 1).expect("rate");
    EditorSession::new(Document::new(DocumentId::new(), rate, vec![], vec![]).expect("doc"))
}

#[test]
fn a_graph_is_added_then_replaced_by_name_and_one_undo_takes_each_back() {
    let mut session = session();
    let add = set_graph(session.document(), " glow ", graph(0.1)).expect("add");
    session.apply([add]).expect("apply");
    assert_eq!(session.document().shader_assets().len(), 1);
    assert!(
        find(session.document(), "glow").is_some(),
        "found by trimmed name"
    );
    let replace = set_graph(session.document(), "glow", graph(0.9)).expect("replace");
    session.apply([replace]).expect("apply");
    assert_eq!(
        session.document().shader_assets().len(),
        1,
        "same name, one graph"
    );
    assert_eq!(
        find(session.document(), "glow").expect("glow").graph(),
        &graph(0.9)
    );
    session.undo();
    assert_eq!(
        find(session.document(), "glow").expect("glow").graph(),
        &graph(0.1)
    );
}

#[test]
fn removing_takes_the_graph_out_and_refuses_one_that_is_not_there_or_a_blank_name() {
    let mut session = session();
    let add = set_graph(session.document(), "glow", graph(0.1)).expect("add");
    session.apply([add]).expect("apply");
    let remove = remove_graph(session.document(), "glow").expect("remove");
    session.apply([remove]).expect("apply");
    assert!(session.document().shader_assets().is_empty());
    assert_eq!(
        remove_graph(session.document(), "glow"),
        Err(ShaderLibraryError::Missing("glow".into()))
    );
    assert!(matches!(
        set_graph(session.document(), "  ", graph(0.1)),
        Err(ShaderLibraryError::Asset(_))
    ));
}

#[test]
fn a_new_graph_is_edited_as_one_undo_step_for_the_whole_batch_and_a_bad_batch_changes_nothing() {
    let mut session = session();
    let new = create_graph(session.document(), "tint").expect("create");
    session.apply([new]).expect("apply");
    assert_eq!(
        create_graph(session.document(), " tint "),
        Err(ShaderLibraryError::Taken("tint".to_owned()))
    );
    let before = find(session.document(), "tint")
        .expect("tint")
        .graph()
        .clone();
    let batch = [
        ShaderEdit::AddNode {
            op: NodeKind::Constant,
            inputs: vec![],
            value: Some(0.5),
            channel: None,
        },
        ShaderEdit::Connect {
            node: 5,
            slot: 2,
            source: 6,
        },
    ];
    let (command, edited) = edit_graph(session.document(), "tint", &batch).expect("edit");
    assert_eq!(edited.added.len(), 1);
    session.apply([command]).expect("apply");
    assert_ne!(
        find(session.document(), "tint").expect("tint").graph(),
        &before
    );
    assert!(session.undo(), "one undo for both edits");
    assert_eq!(
        find(session.document(), "tint").expect("tint").graph(),
        &before
    );

    let bad = [ShaderEdit::Connect {
        node: 5,
        slot: 0,
        source: 6,
    }];
    assert!(matches!(
        edit_graph(session.document(), "tint", &bad),
        Err(ShaderLibraryError::Edit(_))
    ));
    assert_eq!(
        edit_graph(session.document(), "nothing", &batch).expect_err("missing"),
        ShaderLibraryError::Missing("nothing".to_owned())
    );
    assert_eq!(
        find(session.document(), "tint").expect("tint").graph(),
        &before
    );
}

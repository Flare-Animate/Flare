#![allow(clippy::expect_used)]

use flare_core::ShaderNode;

use super::*;

fn add(op: NodeKind) -> ShaderEdit {
    ShaderEdit::AddNode {
        op,
        inputs: vec![],
        value: None,
        channel: None,
    }
}

fn edit(graph: &ShaderGraph, edits: &[ShaderEdit]) -> Edited {
    apply(graph, edits).expect("applies")
}

#[test]
fn the_starter_is_a_valid_pass_through() {
    let graph = starter().expect("valid");
    assert_eq!(graph.nodes().len(), 6);
    let out = graph
        .evaluate_with_source([0.5, 0.5], 0.0, [0.2, 0.4, 0.6, 0.8])
        .expect("evaluates");
    assert_eq!(out, [0.2, 0.4, 0.6, 0.8]);
}

#[test]
fn a_node_added_without_inputs_reads_fresh_constants_and_the_source_color() {
    let graph = starter().expect("valid");
    let made = edit(&graph, &[add(NodeKind::Add), add(NodeKind::Channel)]);
    assert_eq!(made.added.len(), 2);
    let nodes = made.graph.nodes();
    let add_at = made.added[0];
    let ShaderNode::Add(a, b) = nodes[add_at] else {
        panic!("an add node");
    };
    assert_eq!(
        (&nodes[a], &nodes[b]),
        (&ShaderNode::Constant(0.0), &ShaderNode::Constant(0.0))
    );
    let ShaderNode::Channel(c, 0) = nodes[made.added[1]] else {
        panic!("a channel node");
    };
    assert_eq!(nodes[c], ShaderNode::SourceColor);
    assert_eq!(
        made.map[..6],
        [Some(0), Some(1), Some(2), Some(3), Some(4), Some(5)],
        "the old ones keep their numbers"
    );
}

#[test]
fn connecting_a_later_node_to_an_earlier_input_renumbers_to_keep_the_order_valid() {
    let graph = starter().expect("valid");
    // A constant 0.25 is added at 6; the red channel (node 1) is moved to read... a number cannot
    // feed a channel, so feed the color's red input (node 5, slot 0) from a later sine node.
    let made = edit(
        &graph,
        &[
            ShaderEdit::AddNode {
                op: NodeKind::Constant,
                inputs: vec![],
                value: Some(0.25),
                channel: None,
            },
            ShaderEdit::AddNode {
                op: NodeKind::Sin,
                inputs: vec![6],
                value: None,
                channel: None,
            },
            ShaderEdit::Connect {
                node: 5,
                slot: 0,
                source: 7,
            },
        ],
    );
    // The sine and its constant now come before the color they feed.
    let out = made.graph.output();
    assert_eq!(made.map[5], Some(out));
    let ShaderNode::Color([red, ..]) = made.graph.nodes()[out] else {
        panic!("a color");
    };
    assert!(matches!(made.graph.nodes()[red], ShaderNode::Sin(_)));
    assert!(red < out);
    let value = made
        .graph
        .evaluate_with_source([0.0, 0.0], 0.0, [0.0; 4])
        .expect("evaluates")[0];
    assert!((value - 0.25_f32.sin()).abs() < 1e-6, "{value}");
}

#[test]
fn a_loop_and_a_connection_of_the_wrong_type_are_refused() {
    let graph = starter().expect("valid");
    let looped = apply(
        &graph,
        &[
            // Each sine is added after the constant it reads: the sines are 7 and 9.
            add(NodeKind::Sin),
            add(NodeKind::Sin),
            ShaderEdit::Connect {
                node: 7,
                slot: 0,
                source: 9,
            },
            ShaderEdit::Connect {
                node: 9,
                slot: 0,
                source: 7,
            },
        ],
    );
    assert!(
        matches!(looped, Err(ShaderEditError::Loop { .. })),
        "{looped:?}"
    );
    let itself = apply(
        &graph,
        &[
            add(NodeKind::Sin),
            ShaderEdit::Connect {
                node: 7,
                slot: 0,
                source: 7,
            },
        ],
    );
    assert_eq!(itself, Err(ShaderEditError::Loop { node: 7, given: 7 }));
    // A color into a number input, and a number into a channel's color input.
    let wrong = apply(
        &graph,
        &[ShaderEdit::Connect {
            node: 5,
            slot: 0,
            source: 0,
        }],
    );
    assert_eq!(
        wrong,
        Err(ShaderEditError::WrongType {
            node: 5,
            slot: 0,
            given: 0,
            wants: "number",
            gives: "color"
        })
    );
    let wrong = apply(
        &graph,
        &[ShaderEdit::Connect {
            node: 1,
            slot: 0,
            source: 2,
        }],
    );
    assert!(
        matches!(
            wrong,
            Err(ShaderEditError::WrongType { wants: "color", .. })
        ),
        "{wrong:?}"
    );
}

#[test]
fn removing_a_node_rewires_what_read_it_and_the_output_cannot_go() {
    let graph = starter().expect("valid");
    let made = edit(&graph, &[ShaderEdit::RemoveNode { node: 3 }]);
    assert_eq!(
        made.graph.nodes().len(),
        6,
        "one out, one fresh constant in"
    );
    assert_eq!(made.map[3], None);
    let ShaderNode::Color(c) = made.graph.nodes()[made.graph.output()] else {
        panic!("a color");
    };
    assert!(
        matches!(made.graph.nodes()[c[2]], ShaderNode::Constant(v) if v == 0.0),
        "blue reads 0 now"
    );
    assert_eq!(
        apply(&graph, &[ShaderEdit::RemoveNode { node: 5 }]),
        Err(ShaderEditError::RemoveOutput)
    );
    // A removed node is gone for the rest of the batch.
    assert_eq!(
        apply(
            &graph,
            &[
                ShaderEdit::RemoveNode { node: 3 },
                ShaderEdit::SetValue {
                    node: 3,
                    value: 1.0
                }
            ]
        ),
        Err(ShaderEditError::NoSuchNode(3))
    );
}

#[test]
fn values_channels_and_the_output_are_set_and_checked() {
    let graph = starter().expect("valid");
    let made = edit(
        &graph,
        &[
            ShaderEdit::SetChannel {
                node: 1,
                channel: 2,
            },
            add(NodeKind::Constant),
            ShaderEdit::SetValue {
                node: 6,
                value: 0.75,
            },
        ],
    );
    assert!(matches!(made.graph.nodes()[1], ShaderNode::Channel(0, 2)));
    assert!(matches!(made.graph.nodes()[made.added[0]], ShaderNode::Constant(v) if v == 0.75));
    for (bad, expected) in [
        (
            ShaderEdit::SetChannel {
                node: 1,
                channel: 4,
            },
            ShaderEditError::BadChannel(4),
        ),
        (
            ShaderEdit::SetChannel {
                node: 0,
                channel: 1,
            },
            ShaderEditError::NotAChannel(0),
        ),
        (
            ShaderEdit::SetValue {
                node: 0,
                value: 1.0,
            },
            ShaderEditError::NotAConstant(0),
        ),
        (
            ShaderEdit::SetValue {
                node: 99,
                value: 1.0,
            },
            ShaderEditError::NoSuchNode(99),
        ),
        (
            ShaderEdit::SetOutput { node: 1 },
            ShaderEditError::OutputNotColor(1),
        ),
        (
            ShaderEdit::Connect {
                node: 5,
                slot: 4,
                source: 1,
            },
            ShaderEditError::NoSuchInput {
                op: "color",
                count: 4,
                slot: 4,
            },
        ),
    ] {
        assert_eq!(
            apply(&graph, std::slice::from_ref(&bad)),
            Err(expected),
            "{bad:?}"
        );
    }
    for value in [f32::NAN, f32::INFINITY] {
        assert_eq!(
            apply(&graph, &[ShaderEdit::SetValue { node: 0, value }]),
            Err(ShaderEditError::NotFinite)
        );
        assert_eq!(
            apply(
                &graph,
                &[ShaderEdit::AddNode {
                    op: NodeKind::Constant,
                    inputs: vec![],
                    value: Some(value),
                    channel: None
                }]
            ),
            Err(ShaderEditError::NotFinite)
        );
    }
    let other = edit(
        &graph,
        &[
            add(NodeKind::SourceColor),
            ShaderEdit::SetOutput { node: 6 },
        ],
    );
    assert_eq!(other.graph.output(), other.map[6].expect("kept"));
}

#[test]
fn input_counts_are_checked_when_a_node_is_added() {
    let graph = starter().expect("valid");
    assert_eq!(
        apply(
            &graph,
            &[ShaderEdit::AddNode {
                op: NodeKind::Sin,
                inputs: vec![1, 2],
                value: None,
                channel: None
            }]
        ),
        Err(ShaderEditError::WrongInputCount {
            op: "sin",
            count: 1,
            given: 2
        })
    );
    assert!(matches!(
        apply(
            &graph,
            &[ShaderEdit::AddNode {
                op: NodeKind::Sin,
                inputs: vec![0],
                value: None,
                channel: None
            }]
        ),
        Err(ShaderEditError::WrongType { .. })
    ));
    assert_eq!(
        apply(
            &graph,
            &[ShaderEdit::AddNode {
                op: NodeKind::Sin,
                inputs: vec![40],
                value: None,
                channel: None
            }]
        ),
        Err(ShaderEditError::NoSuchNode(40))
    );
}

#[test]
fn prune_takes_out_what_does_not_lead_to_the_output() {
    let graph = starter().expect("valid");
    let made = edit(
        &graph,
        &[
            add(NodeKind::Noise2D),
            add(NodeKind::Time),
            ShaderEdit::Prune,
        ],
    );
    assert_eq!(
        made.graph.nodes().len(),
        6,
        "only the starter's nodes lead to the output"
    );
    assert!(made.added.is_empty(), "the nodes added were pruned too");
    assert_eq!(made.graph, graph);
}

#[test]
fn a_graph_cannot_grow_past_the_node_limit_and_a_failed_batch_changes_nothing() {
    let graph = starter().expect("valid");
    let many: Vec<ShaderEdit> = (0..MAX_SHADER_NODES).map(|_| add(NodeKind::Time)).collect();
    assert_eq!(apply(&graph, &many), Err(ShaderEditError::TooManyNodes));
    let batch = [
        add(NodeKind::Sin),
        ShaderEdit::SetValue {
            node: 0,
            value: 1.0,
        },
    ];
    assert!(apply(&graph, &batch).is_err());
    assert_eq!(graph, starter().expect("valid"));
}

#[test]
fn kinds_have_names_inputs_and_json_forms() {
    for kind in NodeKind::ALL {
        assert_eq!(NodeKind::from_name(kind.name()), Some(kind));
    }
    assert_eq!(NodeKind::from_name("noise2d"), Some(NodeKind::Noise2D));
    assert_eq!(NodeKind::from_name("blur"), None);
    assert_eq!(NodeKind::Color.inputs().len(), 4);
    assert_eq!(NodeKind::Channel.inputs(), [ValueKind::Color]);
    assert_eq!(NodeKind::SourceColor.output(), ValueKind::Color);
    let edits: Vec<ShaderEdit> = serde_json::from_str(
        r#"[{"edit":"add_node","op":"noise2d"},
            {"edit":"connect","node":5,"slot":0,"source":1},
            {"edit":"set_value","node":0,"value":0.5},
            {"edit":"prune"}]"#,
    )
    .expect("edits");
    assert_eq!(edits.len(), 4);
    assert!(serde_json::from_str::<ShaderEdit>(r#"{"edit":"explode"}"#).is_err());
    assert!(serde_json::from_str::<ShaderEdit>(r#"{"edit":"add_node","op":"blur"}"#).is_err());
}

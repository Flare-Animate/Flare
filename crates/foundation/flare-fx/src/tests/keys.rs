//! Keyframed settings: a value at chosen frames, straight between them, held outside them.

use flare_core::Rgba8;

use super::{square, total_alpha, whole};
use crate::{EffectGraph, EffectKind, FxError, MAX_KEYS, Node, Value, run};

#[test]
fn a_keyed_setting_runs_straight_between_its_keys_and_holds_outside_them() {
    let (graph, blur) = EffectGraph::new().append(EffectKind::Blur).expect("add");
    assert!(!graph.is_animated());
    let graph = graph
        .set_key(blur, "radius", 10, Value::Number(0.0))
        .and_then(|g| g.set_key(blur, "radius", 20, Value::Number(20.0)))
        .expect("keys");
    assert!(graph.is_animated(), "a keyed graph changes every frame");
    let node = graph.node(blur).expect("node");
    let at = |frame| node.value_at(0, frame);
    assert_eq!(at(0), Some(Value::Number(0.0)));
    assert_eq!(at(15), Some(Value::Number(10.0)));
    assert_eq!(at(20), Some(Value::Number(20.0)));
    assert_eq!(at(99), Some(Value::Number(20.0)));
    // Its reach is its largest key's, so a picture takes in enough around it at every frame.
    assert!(graph.reach() >= 30.0);
    let p = square(40, 40, [15, 15, 25, 25], [255, 0, 0, 255]);
    let sharp = run(&graph, p.clone(), &whole(40, 40), 0).expect("run");
    let soft = run(&graph, p.clone(), &whole(40, 40), 20).expect("run");
    assert_eq!(sharp, p, "no blur before the first key");
    assert_ne!(soft, p, "blurred at the last key");
    assert!(total_alpha(&soft) > 0);
}

#[test]
fn colors_mix_between_keys_and_a_key_set_twice_is_replaced() {
    let (graph, tint) = EffectGraph::new().append(EffectKind::Tint).expect("add");
    let black = Value::Color(Rgba8::opaque(0, 0, 0));
    let graph = graph
        .set_key(tint, "color", 0, black)
        .and_then(|g| g.set_key(tint, "color", 10, Value::Color(Rgba8::opaque(100, 0, 0))))
        .and_then(|g| g.set_key(tint, "color", 10, Value::Color(Rgba8::opaque(200, 0, 0))))
        .expect("keys");
    let node = graph.node(tint).expect("node");
    let (index, _) = EffectKind::Tint.param("color").expect("param");
    assert_eq!(node.keys(index).len(), 2);
    assert_eq!(
        node.value_at(index, 5),
        Some(Value::Color(Rgba8::opaque(100, 0, 0)))
    );
}

#[test]
fn a_change_at_a_frame_keys_an_animated_setting_and_sets_a_plain_one() {
    let (graph, blur) = EffectGraph::new().append(EffectKind::Blur).expect("add");
    let plain = graph
        .set_value_at(blur, "radius", 7, Value::Number(3.0))
        .expect("set");
    assert!(!plain.is_animated());
    assert_eq!(plain.node(blur).expect("n").values()[0], Value::Number(3.0));
    let keyed = graph
        .set_key(blur, "radius", 0, Value::Number(1.0))
        .and_then(|g| g.set_value_at(blur, "radius", 7, Value::Number(3.0)))
        .expect("set");
    assert_eq!(keyed.node(blur).expect("n").keys(0).len(), 2);
}

#[test]
fn the_last_key_taken_away_leaves_its_value_and_a_missing_key_is_an_error() {
    let (graph, blur) = EffectGraph::new().append(EffectKind::Blur).expect("add");
    let graph = graph
        .set_key(blur, "radius", 4, Value::Number(9.0))
        .expect("key");
    assert_eq!(
        graph.remove_key(blur, "radius", 5),
        Err(FxError::NoSuchKey {
            name: "radius".into(),
            frame: 5
        })
    );
    let plain = graph.remove_key(blur, "radius", 4).expect("remove");
    assert!(!plain.is_animated());
    assert_eq!(plain.node(blur).expect("n").values()[0], Value::Number(9.0));
    // Out of range is refused as a plain value is.
    assert!(
        graph
            .set_key(blur, "radius", 1, Value::Number(-1.0))
            .is_err()
    );
}

#[test]
fn keys_out_of_order_too_many_or_for_the_wrong_settings_make_no_graph() {
    let (graph, blur) = EffectGraph::new().append(EffectKind::Blur).expect("add");
    let key = |frame| crate::Key {
        frame,
        value: Value::Number(1.0),
    };
    let rebuilt = |keys: Vec<Vec<crate::Key>>| {
        let nodes: Vec<Node> = graph
            .nodes()
            .iter()
            .map(|n| {
                if n.id() == blur {
                    n.clone().with_keys(keys.clone())
                } else {
                    n.clone()
                }
            })
            .collect();
        EffectGraph::from_nodes(nodes)
    };
    assert!(rebuilt(vec![vec![key(1), key(2)]]).is_ok());
    assert!(rebuilt(vec![vec![key(2), key(1)]]).is_err(), "out of order");
    assert!(
        rebuilt(vec![vec![key(1)], vec![key(1)]]).is_err(),
        "one list too many"
    );
    let many = (0..=MAX_KEYS as u32).map(key).collect();
    assert_eq!(rebuilt(vec![many]), Err(FxError::TooManyKeys(MAX_KEYS)));
}

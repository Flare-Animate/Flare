#![allow(clippy::expect_used)]
//! What a selection can line up with: the art on the frame, on layers that show, minus itself.

use flare_commands::{Command, LayerChange};
use flare_core::LayerId;

use super::align_targets;
use crate::common::SpanRef;
use crate::test_support::{add, add_on_new_layer, at, fixture, rect_span};

#[test]
fn the_selection_is_not_its_own_target_and_the_other_art_is_found() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 6, 0.0, 0.0, 10.0, 10.0));
    let other = add_on_new_layer(&mut f, rect_span(0, 6, 50.0, 0.0, 10.0, 10.0));
    let mine = at(&f, 0);
    let targets = align_targets(f.session.document(), f.scene, 0, &[mine]);
    assert_eq!(targets.len(), 1, "only the other rectangle: {targets:?}");
    assert_eq!(targets[0], bounds_of(&f, other));
}

#[test]
fn a_hidden_layer_is_not_a_target() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 6, 0.0, 0.0, 10.0, 10.0));
    let _ = add_on_new_layer(&mut f, rect_span(0, 6, 50.0, 0.0, 10.0, 10.0));
    let layer = other_layer(&f);
    f.session
        .apply([Command::UpdateLayer {
            scene: f.scene,
            layer,
            change: LayerChange::Visible(false),
        }])
        .expect("hide");
    assert!(align_targets(f.session.document(), f.scene, 0, &[at(&f, 0)]).is_empty());
}

#[test]
fn only_what_is_on_the_frame_counts() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 6, 0.0, 0.0, 10.0, 10.0));
    let _ = add_on_new_layer(&mut f, rect_span(10, 6, 50.0, 0.0, 10.0, 10.0));
    assert!(align_targets(f.session.document(), f.scene, 0, &[at(&f, 0)]).is_empty());
    assert_eq!(
        align_targets(f.session.document(), f.scene, 12, &[]).len(),
        1
    );
}

fn bounds_of(f: &crate::test_support::Fixture, at: SpanRef) -> emath::Rect {
    crate::common::span_bounds(f.session.document(), f.scene, at).expect("bounds")
}

fn other_layer(f: &crate::test_support::Fixture) -> LayerId {
    f.session
        .document()
        .scenes()
        .iter()
        .find(|s| s.id() == f.scene)
        .expect("scene")
        .timeline()
        .layers()
        .iter()
        .map(|l| l.id())
        .find(|id| *id != f.layer)
        .expect("a second layer")
}

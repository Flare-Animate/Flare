#![allow(clippy::expect_used)]

use crate::deformer::*;
use crate::test_support::*;
use flare_document::VertexKind;
use glamx::DVec2;

#[test]
fn a_grid_points_handles_are_given_dragged_and_taken_away() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 1, 0.0, 0.0, 40.0, 40.0));
    let target = Target::Keyframe(at(&f, 0));
    let grid = new_grid(f.session.document(), f.scene, target, 3, 3).expect("grid");
    let commands = set_deformer(f.session.document(), f.scene, target, Some(grid))
        .expect("valid")
        .expect("change");
    f.session.apply(commands).expect("apply");
    let grid_now = |f: &Fixture| match deformer_at(f.session.document(), f.scene, target) {
        Ok(Some(Deformer::Grid(grid))) => grid,
        other => panic!("a grid, not {other:?}"),
    };
    // A bend line's handle names do not fit a grid.
    assert_eq!(
        move_handle(
            f.session.document(),
            f.scene,
            target,
            4,
            HandleSide::In,
            DVec2::ZERO
        ),
        Err(DeformerEditError::WrongHandle)
    );
    // Dragging the middle point's right handle up gives the point handles of its own, and the
    // left one turns to stay in line.
    let middle = grid_now(&f).points()[4];
    let commands = move_handle(
        f.session.document(),
        f.scene,
        target,
        4,
        HandleSide::Right,
        middle + DVec2::new(5.0, -5.0),
    )
    .expect("valid")
    .expect("change");
    f.session.apply(commands).expect("apply");
    let own = grid_now(&f).handles()[4].expect("own handles");
    assert_eq!(own.right, DVec2::new(5.0, -5.0));
    assert!(own.left.x < 0.0 && own.left.y > 0.0, "{own:?}");
    assert!(
        grid_now(&f).handles()[0].is_none(),
        "only the dragged point"
    );
    // Auto takes them away again.
    let commands = set_vertex_kind(f.session.document(), f.scene, target, 4, VertexKind::Auto)
        .expect("valid")
        .expect("change");
    f.session.apply(commands).expect("apply");
    assert!(grid_now(&f).handles().iter().all(Option::is_none));
    assert_eq!(handle_side_named("down"), Ok(HandleSide::Down));
}

#[test]
fn the_selection_box_goes_around_the_bent_artwork() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 1, 0.0, 0.0, 40.0, 40.0));
    let target = Target::Keyframe(at(&f, 0));
    let before = crate::common::span_bounds(f.session.document(), f.scene, at(&f, 0)).expect("box");
    let grid = new_grid(f.session.document(), f.scene, target, 3, 3).expect("grid");
    let commands = set_deformer(f.session.document(), f.scene, target, Some(grid))
        .expect("valid")
        .expect("change");
    f.session.apply(commands).expect("apply");
    // The top middle point pulled 30 up.
    let top = match deformer_at(f.session.document(), f.scene, target) {
        Ok(Some(d)) => d.points()[1],
        other => panic!("a grid, not {other:?}"),
    };
    let commands = move_point(
        f.session.document(),
        f.scene,
        target,
        1,
        top + DVec2::new(0.0, -30.0),
    )
    .expect("valid")
    .expect("change");
    f.session.apply(commands).expect("apply");
    let after = crate::common::span_bounds(f.session.document(), f.scene, at(&f, 0)).expect("box");
    assert!(after.top() < before.top() - 20.0, "{before:?} {after:?}");
    let many = crate::common::spans_bounds(f.session.document(), f.scene, &[at(&f, 0)]);
    assert_eq!(many, vec![after]);
}

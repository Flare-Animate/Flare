#![allow(clippy::expect_used)]

use super::*;
use crate::test_support::*;
use flare_core::DocumentPoint;
use flare_document::{Content, Warp, WarpError};
use glamx::DVec2;

fn p(x: f64, y: f64) -> DocumentPoint {
    DocumentPoint::new(x, y).expect("point")
}

/// The warp of the rectangle fixture's element, or `None` when it is straight.
fn warp_of(f: &Fixture) -> Option<Warp> {
    let span = crate::ops::find_span(f.session.document(), f.scene, at(f, 0)).expect("span");
    match span.content() {
        Content::Shape(shape) => shape.warp().cloned(),
        _ => panic!("shape"),
    }
}

#[test]
fn a_pin_is_placed_where_it_stands_on_the_shape() {
    let mut f = rect_fixture();
    let commands = add_pin(f.session.document(), f.scene, &[at(&f, 0)], p(5.0, 5.0));
    run(&mut f, Some(commands.expect("pin")));
    let warp = warp_of(&f).expect("warped");
    assert_eq!(warp.pins().len(), 1);
    assert_eq!(warp.pins()[0].rest(), p(5.0, 5.0));
    assert_eq!(warp.pins()[0].at(), p(5.0, 5.0));
}

#[test]
fn a_pin_may_sit_a_little_past_the_edge_but_not_far() {
    let f = rect_fixture();
    // The rectangle is 10 across, so one of its sizes past the edge is still allowed.
    assert!(add_pin(f.session.document(), f.scene, &[at(&f, 0)], p(19.0, 5.0)).is_ok());
    assert_eq!(
        add_pin(f.session.document(), f.scene, &[at(&f, 0)], p(50.0, 5.0)),
        Err(WarpToolError::OutsideElement { x: 50.0, y: 5.0 })
    );
}

#[test]
fn dragging_a_pin_moves_it_and_keeps_its_rest() {
    let mut f = rect_fixture();
    let placed = add_pin(f.session.document(), f.scene, &[at(&f, 0)], p(5.0, 5.0)).expect("pin");
    run(&mut f, Some(placed));
    let moved =
        move_pin(f.session.document(), f.scene, &[at(&f, 0)], 0, p(8.0, 2.0)).expect("move");
    run(&mut f, Some(moved));
    let pin = warp_of(&f).expect("warped").pins()[0];
    assert_eq!(pin.rest(), p(5.0, 5.0));
    assert_eq!(pin.at(), p(8.0, 2.0));
}

#[test]
fn moving_or_removing_a_pin_that_is_not_there_is_refused() {
    let f = rect_fixture();
    assert_eq!(
        move_pin(f.session.document(), f.scene, &[at(&f, 0)], 0, p(1.0, 1.0)),
        Err(WarpToolError::Warp(WarpError::NoSuchPin(0)))
    );
    assert_eq!(
        remove_pin(f.session.document(), f.scene, &[at(&f, 0)], 2),
        Err(WarpToolError::Warp(WarpError::NoSuchPin(2)))
    );
}

#[test]
fn removing_the_last_pin_takes_the_warp_away() {
    let mut f = rect_fixture();
    let placed = add_pin(f.session.document(), f.scene, &[at(&f, 0)], p(5.0, 5.0)).expect("pin");
    run(&mut f, Some(placed));
    let removed = remove_pin(f.session.document(), f.scene, &[at(&f, 0)], 0).expect("remove");
    run(&mut f, Some(removed));
    assert!(warp_of(&f).is_none());
}

#[test]
fn an_empty_selection_is_refused_and_the_undo_is_one_step() {
    let mut f = rect_fixture();
    assert_eq!(
        add_pin(f.session.document(), f.scene, &[], p(1.0, 1.0)),
        Err(WarpToolError::NothingSelected)
    );
    let placed = add_pin(f.session.document(), f.scene, &[at(&f, 0)], p(5.0, 5.0)).expect("pin");
    assert!(placed.len() <= 2, "one replacement of the span");
    run(&mut f, Some(placed));
    assert!(f.session.undo());
    assert!(warp_of(&f).is_none());
}

#[test]
fn a_full_warp_refuses_the_65th_pin() {
    let mut f = rect_fixture();
    for i in 0..flare_document::MAX_WARP_PINS {
        let x = (i % 10) as f64;
        let y = (i / 10) as f64 * 0.1;
        let commands = add_pin(f.session.document(), f.scene, &[at(&f, 0)], p(x, y)).expect("pin");
        run(&mut f, Some(commands));
    }
    assert_eq!(
        add_pin(f.session.document(), f.scene, &[at(&f, 0)], p(1.0, 1.0)),
        Err(WarpToolError::Warp(WarpError::TooManyPins(65)))
    );
}

#[test]
fn a_drag_on_empty_stage_places_a_pin_and_moves_it_in_one_batch() {
    let mut f = rect_fixture();
    let (commands, index) = drag_pin(
        f.session.document(),
        f.scene,
        at(&f, 0),
        p(5.0, 5.0),
        p(7.0, 3.0),
        4.0,
    )
    .expect("drag");
    assert_eq!(index, 0);
    run(&mut f, Some(commands));
    let pin = warp_of(&f).expect("warped").pins()[0];
    assert_eq!((pin.rest(), pin.at()), (p(5.0, 5.0), p(7.0, 3.0)));
    assert!(f.session.undo());
    assert!(
        warp_of(&f).is_none(),
        "the placing and the drag were one step"
    );
}

#[test]
fn a_drag_that_starts_on_a_pin_moves_that_pin_and_keeps_the_others() {
    let mut f = rect_fixture();
    for (from, to) in [((2.0, 2.0), (2.0, 2.0)), ((8.0, 8.0), (8.0, 8.0))] {
        let (commands, _) = drag_pin(
            f.session.document(),
            f.scene,
            at(&f, 0),
            p(from.0, from.1),
            p(to.0, to.1),
            4.0,
        )
        .expect("place");
        run(&mut f, Some(commands));
    }
    // Pin 0 is at (2, 2), pin 1 at (8, 8): a drag from near pin 1 moves pin 1 only.
    let (commands, index) = drag_pin(
        f.session.document(),
        f.scene,
        at(&f, 0),
        p(8.5, 7.5),
        p(6.0, 6.0),
        4.0,
    )
    .expect("drag");
    assert_eq!(index, 1);
    run(&mut f, Some(commands));
    let pins = warp_of(&f).expect("warped").pins().to_vec();
    assert_eq!(pins.len(), 2);
    assert_eq!(pins[0].at(), p(2.0, 2.0));
    assert_eq!(pins[1].rest(), p(8.0, 8.0));
    assert_eq!(pins[1].at(), p(6.0, 6.0));
}

#[test]
fn the_pins_of_an_element_are_listed_on_the_stage_and_a_near_one_is_found() {
    let mut f = rect_fixture();
    let placed = add_pin(f.session.document(), f.scene, &[at(&f, 0)], p(4.0, 4.0)).expect("pin");
    run(&mut f, Some(placed));
    let pins = stage_pins(f.session.document(), f.scene, at(&f, 0));
    assert_eq!(pins.len(), 1);
    assert_eq!(pins[0].1, DVec2::new(4.0, 4.0));
    assert_eq!(
        nearest_pin(f.session.document(), f.scene, at(&f, 0), p(4.5, 4.0), 1.0),
        Some(0)
    );
    assert_eq!(
        nearest_pin(f.session.document(), f.scene, at(&f, 0), p(9.0, 9.0), 1.0),
        None
    );
}

#[test]
fn the_element_under_a_frame_is_the_warpable_one_on_the_layer() {
    let f = rect_fixture();
    let layer = f.layer;
    assert_eq!(
        element_at(f.session.document(), f.scene, layer, 0),
        Some(at(&f, 0))
    );
    assert_eq!(element_at(f.session.document(), f.scene, layer, 40), None);
}

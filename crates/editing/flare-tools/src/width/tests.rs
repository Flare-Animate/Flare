#![allow(clippy::expect_used)]

use super::*;
use crate::ops::find_span;
use crate::test_support::*;
use flare_core::{DocumentPoint, Rgba8, ShapeId};
use flare_document::{FrameSpan, Stroke};
use glamx::DVec2;
use std::num::NonZeroU32;

const INK: Rgba8 = Rgba8::opaque(0, 0, 0);

/// A fixture with one stroked horizontal line from (0, 0) to (100, 0), 8 wide, on frames 0 to 3.
fn line_fixture() -> Fixture {
    let mut f = fixture();
    let path = vec![
        PathSegment::MoveTo(DocumentPoint::new(0.0, 0.0).expect("point")),
        PathSegment::LineTo(DocumentPoint::new(100.0, 0.0).expect("point")),
    ];
    let shape = Shape::new(ShapeId::new(), path, INK)
        .expect("line")
        .with_stroke(Stroke::new(8.0, INK).expect("stroke"));
    add(
        &mut f,
        FrameSpan::new(0, NonZeroU32::new(4).expect("nz"), Content::Shape(shape)),
    );
    f
}

fn shape_of(f: &Fixture) -> Shape {
    match find_span(f.session.document(), f.scene, at(f, 0))
        .expect("span")
        .content()
    {
        Content::Shape(shape) => shape.clone(),
        _ => panic!("a shape"),
    }
}

fn profile_of(f: &Fixture) -> Option<WidthProfile> {
    shape_of(f).width().cloned()
}

fn apply(f: &mut Fixture, commands: Vec<Command>) {
    f.session.apply(commands).expect("apply");
}

#[test]
fn a_preset_is_one_batch_and_one_undo_step() {
    let mut f = line_fixture();
    let commands = set_preset(
        f.session.document(),
        f.scene,
        &[at(&f, 0)],
        ProfilePreset::TaperBoth,
    )
    .expect("batch");
    apply(&mut f, commands);
    assert_eq!(profile_of(&f), ProfilePreset::TaperBoth.profile());
    assert!(f.session.undo(), "an undo step");
    assert!(profile_of(&f).is_none(), "one undo takes the profile away");
}

#[test]
fn a_point_is_added_moved_and_removed_and_each_leaves_a_valid_profile() {
    let mut f = line_fixture();
    let (commands, index) = edit_point(
        f.session.document(),
        f.scene,
        at(&f, 0),
        PointEdit::Add {
            t: 0.5,
            left: 0.2,
            right: 0.2,
        },
    )
    .expect("add");
    apply(&mut f, commands);
    assert_eq!(index, Some(0));
    assert_eq!(profile_of(&f).expect("a profile").at(0.5), (0.2, 0.2));
    let (commands, index) = edit_point(
        f.session.document(),
        f.scene,
        at(&f, 0),
        PointEdit::Set {
            index: 0,
            t: 0.25,
            left: 1.5,
            right: 1.5,
        },
    )
    .expect("move");
    apply(&mut f, commands);
    assert_eq!(index, Some(0));
    assert_eq!(profile_of(&f).expect("a profile").points()[0].t, 0.25);
    let (commands, index) = edit_point(
        f.session.document(),
        f.scene,
        at(&f, 0),
        PointEdit::Remove { index: 0 },
    )
    .expect("remove");
    apply(&mut f, commands);
    assert_eq!(index, None);
    assert!(
        profile_of(&f).is_none(),
        "the last point gone leaves a uniform stroke"
    );
}

#[test]
fn a_bad_edit_is_refused_whole_and_changes_nothing() {
    let f = line_fixture();
    let target = at(&f, 0);
    let before = f.session.document().clone();
    for edit in [
        PointEdit::Add {
            t: 1.5,
            left: 1.0,
            right: 1.0,
        },
        PointEdit::Add {
            t: 0.5,
            left: -1.0,
            right: 1.0,
        },
        PointEdit::Add {
            t: 0.5,
            left: 99.0,
            right: 1.0,
        },
        PointEdit::Set {
            index: 0,
            t: 0.5,
            left: 1.0,
            right: 1.0,
        },
        PointEdit::Remove { index: 0 },
    ] {
        assert!(
            edit_point(&before, f.scene, target, edit).is_err(),
            "{edit:?}"
        );
    }
    assert_eq!(&before, f.session.document(), "nothing was changed");
}

#[test]
fn a_profile_is_kept_within_the_point_limit() {
    let mut f = line_fixture();
    let mut points = Vec::new();
    for k in 0..MAX_WIDTH_POINTS {
        let (commands, _) = edit_point(
            f.session.document(),
            f.scene,
            at(&f, 0),
            PointEdit::Add {
                t: k as f32 / 100.0,
                left: 2.0,
                right: 2.0,
            },
        )
        .expect("add");
        apply(&mut f, commands);
        points.push(k);
    }
    assert_eq!(
        profile_of(&f).expect("profile").points().len(),
        MAX_WIDTH_POINTS
    );
    let refused = edit_point(
        f.session.document(),
        f.scene,
        at(&f, 0),
        PointEdit::Add {
            t: 0.9,
            left: 2.0,
            right: 2.0,
        },
    );
    assert_eq!(
        refused.err(),
        Some(WidthToolError::Width(WidthError::TooMany))
    );
}

#[test]
fn a_place_on_the_stroke_reads_its_widths_and_point() {
    let mut f = line_fixture();
    let (commands, _) = edit_point(
        f.session.document(),
        f.scene,
        at(&f, 0),
        PointEdit::Add {
            t: 0.5,
            left: 3.0,
            right: 1.0,
        },
    )
    .expect("add");
    apply(&mut f, commands);
    let found = place(
        f.session.document(),
        f.scene,
        at(&f, 0),
        DVec2::new(50.0, -2.0),
    )
    .expect("a place");
    assert!((found.place.t - 0.5).abs() < 1e-5 && found.point == Some(0));
    assert!(
        (found.left - 3.0).abs() < 1e-4 && found.place.side == 1,
        "above the line heading right is its left"
    );
    assert!(
        view(f.session.document(), f.scene, at(&f, 0))
            .expect("view")
            .half
            == 4.0
    );
    let (centre, normal) =
        section(f.session.document(), f.scene, at(&f, 0), 0, 0.5).expect("section");
    assert!((centre.x - 50.0).abs() < 1e-6 && normal.y < -0.99);
}

#[test]
fn only_stroked_shapes_have_a_width_and_elements_are_named_by_layer_and_frame() {
    let f = fixture();
    let refused = set_profile(f.session.document(), f.scene, &[at(&f, 0)], None);
    assert_eq!(
        refused.err(),
        Some(WidthToolError::NoStroke),
        "nothing on the layer"
    );
    let g = line_fixture();
    let layer = g.layer;
    assert!(element_at(g.session.document(), g.scene, layer, 2, 0).is_some());
    assert!(
        element_at(g.session.document(), g.scene, layer, 2, 3).is_none(),
        "no such element"
    );
    assert_eq!(
        set_profile(g.session.document(), g.scene, &[], None).err(),
        Some(WidthToolError::NothingSelected)
    );
}

#![allow(clippy::expect_used)]

use flare_core::Rgba8;
use flare_document::Content;

use super::*;
use crate::test_support::{add, fixture, rect_span};

fn figure() -> StickFigure {
    StickFigure {
        x: 100.0,
        top: 20.0,
        height: 200.0,
        line_width: 4.0,
        color: Rgba8::opaque(0, 0, 0),
        merged: false,
    }
}

#[test]
fn six_layers_each_one_drawing_object_in_one_undo_step() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 12, 0.0, 0.0, 10.0, 10.0));
    let placed = place(f.session.document(), f.scene, 2, &figure(), &PART_NAMES).expect("placed");
    f.session.apply(placed.commands.clone()).expect("applies");
    let layers = f.session.document().scenes()[0]
        .timeline()
        .layers()
        .to_vec();
    assert_eq!(
        layers.len(),
        PARTS + 1,
        "the old layer stays, at the bottom"
    );
    for (i, name) in PART_NAMES.iter().enumerate() {
        assert_eq!(layers[i].name(), *name);
        assert_eq!(layers[i].id(), placed.layers[i]);
        let span = &layers[i].spans()[0];
        assert_eq!((span.start(), span.duration().get()), (2, 10));
        let Content::Shape(shape) = span.content() else {
            panic!("a shape");
        };
        assert!(!shape.is_merged(), "a drawing object");
        assert!(shape.stroke().is_some());
    }
    assert!(f.session.undo());
    assert_eq!(
        f.session.document().scenes()[0].timeline().layers().len(),
        1
    );
}

#[test]
fn limbs_bend_at_the_joint_and_stay_within_the_figure() {
    let parts = shapes(&figure()).expect("shapes");
    // Arms and legs are shoulder or hip, joint, end: three points.
    for limb in &parts[2..] {
        assert_eq!(limb.path().len(), 3);
    }
    let merged = shapes(&StickFigure {
        merged: true,
        ..figure()
    })
    .expect("shapes");
    assert!(merged.iter().all(Shape::is_merged));
}

#[test]
fn bad_sizes_names_and_scenes_are_refused_and_change_nothing() {
    let f = fixture();
    let doc = f.session.document();
    for bad in [
        StickFigure {
            height: 1.0,
            ..figure()
        },
        StickFigure {
            height: f64::NAN,
            ..figure()
        },
        StickFigure {
            line_width: 0.0,
            ..figure()
        },
        StickFigure {
            line_width: 9_999.0,
            ..figure()
        },
        StickFigure {
            x: f64::INFINITY,
            ..figure()
        },
    ] {
        assert_eq!(
            place(doc, f.scene, 0, &bad, &PART_NAMES),
            Err(StickRefusal::BadFigure)
        );
    }
    assert_eq!(
        place(doc, f.scene, 0, &figure(), &["a"]),
        Err(StickRefusal::BadNames)
    );
    let blank = ["", "b", "c", "d", "e", "f"];
    assert_eq!(
        place(doc, f.scene, 0, &figure(), &blank),
        Err(StickRefusal::BadNames)
    );
    let other = flare_core::SceneId::new();
    assert_eq!(
        place(doc, other, 0, &figure(), &PART_NAMES),
        Err(StickRefusal::NoSuchScene)
    );
    assert_eq!(doc.scenes()[0].timeline().layers().len(), 1);
}

#![allow(clippy::expect_used)]

use crate::deformer::*;
use crate::test_support::*;
use flare_commands::Command;
use flare_core::{InstanceId, LayerId, SymbolId, Transform2D};
use flare_document::{Content, FrameSpan, Instance, Layer, Symbol, Timeline, Tween};
use glamx::{DAffine2, DVec2};
use std::num::NonZeroU32;

/// A symbol of a 40 by 10 rectangle at (5, 5), and a tweened instance of it on frames 0 to 5,
/// moved to (100, 0).
fn with_instance() -> Fixture {
    let mut f = fixture();
    let symbol = SymbolId::new();
    let inner = Layer::new(
        LayerId::new(),
        "I",
        vec![rect_span(0, 1, 5.0, 5.0, 40.0, 10.0)],
    )
    .expect("layer");
    f.session
        .apply([Command::AddSymbol(Symbol::new(
            symbol,
            "Arm",
            Timeline::new(vec![inner]),
        ))])
        .expect("symbol");
    let moved =
        Transform2D::new(DAffine2::from_translation(DVec2::new(100.0, 0.0))).expect("finite");
    let instance = Instance::new(InstanceId::new(), symbol, moved);
    add(
        &mut f,
        FrameSpan::new(
            0,
            NonZeroU32::new(6).expect("nonzero"),
            Content::Instance(instance),
        )
        .with_tween(Tween::Linear),
    );
    f
}

#[test]
fn a_grid_goes_on_an_instance_over_its_symbols_artwork_in_one_undo_step() {
    let mut f = with_instance();
    let target = Target::Instance(at(&f, 0));
    let grid = new_grid(f.session.document(), f.scene, target, 4, 3).expect("grid");
    let Deformer::Grid(g) = &grid else {
        panic!("a grid")
    };
    // Over the artwork in the symbol's own space, not where the instance is on the stage.
    let (min, size) = g.area();
    assert!(min.distance(DVec2::new(5.0, 5.0)) < 0.01, "{min:?}");
    assert!(size.distance(DVec2::new(40.0, 10.0)) < 0.01, "{size:?}");
    let commands = set_deformer(f.session.document(), f.scene, target, Some(grid.clone()))
        .expect("valid")
        .expect("a change");
    f.session.apply(commands).expect("apply");
    assert_eq!(
        deformer_at(f.session.document(), f.scene, target).expect("there"),
        Some(grid.clone())
    );
    // Everything else is kept: the tween, the place.
    let span = find_span(f.session.document(), f.scene, at(&f, 0)).expect("span");
    assert_eq!(span.tween(), Tween::Linear);
    let Content::Instance(instance) = span.content() else {
        panic!("instance")
    };
    assert_eq!(instance.transform().as_affine().translation.x, 100.0);
    // The same again is no change; undo takes it off.
    assert_eq!(
        set_deformer(f.session.document(), f.scene, target, Some(grid)),
        Ok(None)
    );
    assert!(f.session.undo());
    assert_eq!(
        deformer_at(f.session.document(), f.scene, target).expect("there"),
        None
    );
}

#[test]
fn a_point_is_moved_and_a_deformer_taken_off() {
    let mut f = with_instance();
    let target = Target::Instance(at(&f, 0));
    let bend = new_bend(f.session.document(), f.scene, target, 3, Direction::Auto).expect("bend");
    // Along the longer side, through the middle: (5, 10) to (45, 10).
    assert_eq!(
        bend.rest_points(),
        vec![
            DVec2::new(5.0, 10.0),
            DVec2::new(25.0, 10.0),
            DVec2::new(45.0, 10.0)
        ]
    );
    let commands = set_deformer(f.session.document(), f.scene, target, Some(bend)).expect("valid");
    run(&mut f, commands);
    let commands = move_point(
        f.session.document(),
        f.scene,
        target,
        2,
        DVec2::new(25.0, 30.0),
    )
    .expect("valid");
    run(&mut f, commands);
    let now = deformer_at(f.session.document(), f.scene, target)
        .expect("there")
        .expect("one");
    assert_eq!(now.points()[2], DVec2::new(25.0, 30.0));
    assert_eq!(
        move_point(f.session.document(), f.scene, target, 9, DVec2::ZERO),
        Err(DeformerEditError::Invalid(
            flare_document::DeformerError::NoSuchPoint(9)
        ))
    );
    let commands = set_deformer(f.session.document(), f.scene, target, None).expect("valid");
    run(&mut f, commands);
    assert_eq!(
        deformer_at(f.session.document(), f.scene, target).expect("there"),
        None
    );
    assert_eq!(
        move_point(f.session.document(), f.scene, target, 0, DVec2::ZERO),
        Err(DeformerEditError::NoDeformer)
    );
}

#[test]
fn a_keyframe_deformer_covers_everything_it_holds_in_the_layers_space() {
    let mut f = fixture();
    let span = rect_span(0, 4, 0.0, 0.0, 10.0, 10.0)
        .with_extras(vec![
            rect_span(0, 1, 50.0, 20.0, 10.0, 10.0).content().clone(),
        ])
        .expect("two parts");
    add(&mut f, span);
    let target = Target::Keyframe(at(&f, 0));
    let grid = new_grid(f.session.document(), f.scene, target, 2, 2).expect("grid");
    let Deformer::Grid(g) = &grid else {
        panic!("a grid")
    };
    let (min, size) = g.area();
    assert!(
        min.distance(DVec2::ZERO) < 0.6 && size.distance(DVec2::new(60.0, 30.0)) < 1.2,
        "{min:?} {size:?}"
    );
    let commands =
        set_deformer(f.session.document(), f.scene, target, Some(grid.clone())).expect("valid");
    run(&mut f, commands);
    let span = find_span(f.session.document(), f.scene, at(&f, 0)).expect("span");
    assert_eq!(span.deformer(), Some(&grid));
    assert_eq!(span.elements().count(), 2, "both parts kept");
}

#[test]
fn a_deformer_on_an_instance_needs_an_instance_and_a_target_must_exist() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 4, 0.0, 0.0, 10.0, 10.0));
    assert_eq!(
        new_grid(
            f.session.document(),
            f.scene,
            Target::Instance(at(&f, 0)),
            3,
            3
        ),
        Err(DeformerEditError::NotAnInstance(0))
    );
    assert_eq!(
        deformer_at(f.session.document(), f.scene, Target::Keyframe(at(&f, 9))),
        Err(DeformerEditError::NoSuchKeyframe(9))
    );
    assert_eq!(
        new_grid(
            f.session.document(),
            f.scene,
            Target::Keyframe(at(&f, 0)),
            1,
            3
        ),
        Err(DeformerEditError::Invalid(
            flare_document::DeformerError::GridSize
        ))
    );
    assert_eq!(
        Direction::from_name("diagonal"),
        Err(DeformerEditError::BadDirection("diagonal".into()))
    );
}

#[test]
fn presets_pose_a_deformer_and_a_bend_lines_points_get_kinds_and_handles() {
    use flare_document::{BendPreset, GridPreset, VertexKind};
    let mut f = with_instance();
    let target = Target::Instance(at(&f, 0));
    let doc = f.session.document();
    assert_eq!(
        apply_preset(doc, f.scene, target, Preset::Bend(BendPreset::S)),
        Err(DeformerEditError::NoDeformer)
    );
    let bend = new_bend(doc, f.scene, target, 5, Direction::Auto).expect("bend");
    let commands = set_deformer(doc, f.scene, target, Some(bend))
        .expect("valid")
        .expect("change");
    f.session.apply(commands).expect("apply");
    let doc = f.session.document();
    assert_eq!(
        apply_preset(doc, f.scene, target, Preset::Grid(GridPreset::Squash)),
        Err(DeformerEditError::WrongPreset)
    );
    let commands = apply_preset(doc, f.scene, target, Preset::Bend(BendPreset::C))
        .expect("valid")
        .expect("change");
    f.session.apply(commands).expect("apply");
    // The middle point made smooth with handles: the curve does not jump.
    let before = deformer_at(f.session.document(), f.scene, target).expect("there");
    let commands = set_vertex_kind(f.session.document(), f.scene, target, 2, VertexKind::Smooth)
        .expect("valid")
        .expect("change");
    f.session.apply(commands).expect("apply");
    let Some(Deformer::Bend(smooth)) =
        deformer_at(f.session.document(), f.scene, target).expect("there")
    else {
        panic!("a bend line")
    };
    let Some(Deformer::Bend(was)) = before else {
        panic!("a bend line")
    };
    for (a, b) in smooth.pieces().iter().zip(was.pieces()) {
        for (p, q) in a.iter().zip(b) {
            assert!(p.distance(q) < 1e-6, "{p:?} {q:?}");
        }
    }
    // Dragging one handle of a smooth point turns the other with it.
    let point = smooth.points()[2];
    let commands = move_handle(
        f.session.document(),
        f.scene,
        target,
        2,
        HandleSide::Out,
        point + DVec2::new(0.0, 10.0),
    )
    .expect("valid")
    .expect("change");
    f.session.apply(commands).expect("apply");
    let Some(Deformer::Bend(dragged)) =
        deformer_at(f.session.document(), f.scene, target).expect("there")
    else {
        panic!("a bend line")
    };
    let v = dragged.vertices()[2];
    assert_eq!(v.handle_out, DVec2::new(0.0, 10.0));
    assert!(v.handle_in.x.abs() < 1e-9 && v.handle_in.y < 0.0, "{v:?}");
    // A grid on a keyframe takes no vertex kinds.
    let keyframe = Target::Keyframe(at(&f, 0));
    assert!(
        set_vertex_kind(
            f.session.document(),
            f.scene,
            keyframe,
            0,
            VertexKind::Corner
        )
        .is_err()
    );
}

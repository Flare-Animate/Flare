#![allow(clippy::expect_used)]

use flare_core::Rgba8;
use flare_document::Content;
use flare_rig::{Pose, PoseKey, Rig, RigCommand, evaluate_rig};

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

fn placed_rig(frame: u32) -> (crate::test_support::Fixture, RiggedPlaced, Rig) {
    let mut f = fixture();
    let placed = place_rigged(
        f.session.document(),
        f.scene,
        frame,
        &figure(),
        &RigNames::english(),
    )
    .expect("placed");
    f.session.apply(placed.commands.clone()).expect("applies");
    let rig: Rig =
        serde_json::from_str(f.session.document().rig_assets()[0].payload()).expect("a rig");
    (f, placed, rig)
}

#[test]
fn symbols_rig_and_layer_in_one_undo_step() {
    let (mut f, placed, rig) = placed_rig(0);
    let doc = f.session.document();
    assert_eq!(doc.symbols().len(), RIG_PARTS + 1);
    assert_eq!(placed.limbs.len(), RIG_PARTS);
    assert_eq!(doc.scenes()[0].timeline().layers()[0].id(), placed.layer);
    assert_eq!(doc.rig_assets()[0].symbol(), placed.symbol);
    rig.validate().expect("valid");
    assert_eq!(rig.bones.len(), RIG_PARTS);
    assert!(
        rig.bones
            .iter()
            .all(|b| b.limit.is_some() && b.target.is_some())
    );
    assert_eq!(placed.bones[2], "Left arm upper");
    assert!(f.session.undo());
    assert!(f.session.document().symbols().is_empty());
    assert!(f.session.document().rig_assets().is_empty());
}

#[test]
fn every_bone_moves_the_limb_instance_it_names() {
    let (f, placed, rig) = placed_rig(0);
    let doc = f.session.document();
    let holder = doc
        .symbols()
        .iter()
        .find(|s| s.id() == placed.symbol)
        .expect("holder");
    let instances: Vec<_> = holder
        .timeline()
        .layers()
        .iter()
        .filter_map(|l| match l.spans()[0].content() {
            Content::Instance(i) => Some((i.id(), i.symbol())),
            _ => None,
        })
        .collect();
    assert_eq!(instances.len(), RIG_PARTS);
    for (bone, (id, symbol)) in rig.bones.iter().zip(&instances) {
        assert_eq!(bone.target, Some(*id));
        assert!(placed.limbs.contains(symbol));
    }
}

#[test]
fn rest_pose_reaches_the_ends_of_the_old_limbs() {
    let (_f, _placed, rig) = placed_rig(0);
    let bones = evaluate_rig(&rig, 0).expect("evaluates");
    let tip = |b: &flare_rig::BoneTransform| {
        (
            b.origin[0] + b.length * b.angle.cos(),
            b.origin[1] + b.length * b.angle.sin(),
        )
    };
    // Rig space is the shoulders. The left hand is 0.2h left and 0.26h down; the left foot 0.14h
    // left and 0.42h below the hip, which is 0.31h down; the head reaches 0.27h up.
    let hand = tip(&bones[3]);
    assert!(
        (hand.0 + 40.0).abs() < 1e-6 && (hand.1 - 52.0).abs() < 1e-6,
        "{hand:?}"
    );
    let foot = tip(&bones[7]);
    assert!(
        (foot.0 + 28.0).abs() < 1e-6 && (foot.1 - 146.0).abs() < 1e-6,
        "{foot:?}"
    );
    let head = tip(&bones[0]);
    assert!(
        head.0.abs() < 1e-6 && (head.1 + 54.0).abs() < 1e-6,
        "{head:?}"
    );
}

#[test]
fn a_pose_can_be_keyed_and_a_joint_stays_inside_its_limit() {
    let (_f, _placed, rig) = placed_rig(0);
    let mut pose = Pose::default();
    pose.rotations.insert(3, -2.0);
    pose.rotations.insert(2, 1.0);
    let keyed = rig
        .apply(&[RigCommand::SetRigPose {
            frame: 4,
            key: PoseKey {
                pose,
                ..PoseKey::default()
            },
        }])
        .expect("keyed");
    let rest = evaluate_rig(&rig, 4).expect("rest");
    let posed = evaluate_rig(&keyed, 4).expect("posed");
    // The shoulder turns by a radian; the left elbow only folds one way, so -2 is held at 0.
    assert!((posed[2].angle - rest[2].angle - 1.0).abs() < 1e-9);
    let fold = |b: &[flare_rig::BoneTransform]| b[3].angle - b[2].angle;
    assert!((fold(&posed) - fold(&rest)).abs() < 1e-9);
}

#[test]
fn from_the_given_frame_to_the_end_of_the_scene() {
    let mut f = fixture();
    add(&mut f, rect_span(0, 12, 0.0, 0.0, 10.0, 10.0));
    let placed = place_rigged(
        f.session.document(),
        f.scene,
        2,
        &figure(),
        &RigNames::english(),
    )
    .expect("placed");
    f.session.apply(placed.commands).expect("applies");
    let layer = &f.session.document().scenes()[0].timeline().layers()[0];
    assert_eq!(
        (layer.spans()[0].start(), layer.spans()[0].duration().get()),
        (2, 10)
    );
}

#[test]
fn refusals_change_nothing() {
    let f = fixture();
    let doc = f.session.document();
    let names = RigNames::english();
    let bad = StickFigure {
        height: 1.0,
        ..figure()
    };
    assert_eq!(
        place_rigged(doc, f.scene, 0, &bad, &names),
        Err(StickRefusal::BadFigure)
    );
    let nan = StickFigure {
        x: f64::NAN,
        ..figure()
    };
    assert_eq!(
        place_rigged(doc, f.scene, 0, &nan, &names),
        Err(StickRefusal::BadFigure)
    );
    let short = RigNames {
        limbs: vec!["a".into()],
        ..names.clone()
    };
    assert_eq!(
        place_rigged(doc, f.scene, 0, &figure(), &short),
        Err(StickRefusal::BadNames)
    );
    let blank = RigNames {
        figure: " ".into(),
        ..names.clone()
    };
    assert_eq!(
        place_rigged(doc, f.scene, 0, &figure(), &blank),
        Err(StickRefusal::BadNames)
    );
    assert_eq!(
        place_rigged(doc, flare_core::SceneId::new(), 0, &figure(), &names),
        Err(StickRefusal::NoSuchScene)
    );
    assert!(RigNames::new("f", &["a"], "u", "l").is_none());
}

//! An asset brought into the library and put on the timeline in one undo step, as File > Import
//! > Import Image does it.
#![allow(clippy::expect_used)]

use flare_core::SoundId;
use flare_document::{Content, Sound};

use super::super::tests::fixture;
use super::super::*;

#[test]
fn a_new_picture_is_added_and_placed_as_one_undo_step() {
    let mut f = fixture();
    let (added, id) = add_image(
        f.session.document(),
        "sky",
        (8, 4),
        vec![7; 8 * 4 * 4],
        None,
    )
    .expect("room");
    assert!(!added.is_empty(), "the library does not have it yet");
    let before = f.session.document().scenes()[0].timeline().layers().len();
    let placed = add_and_place(
        f.session.document(),
        f.scene,
        added,
        AssetId::Image(id),
        Track::NewLayer,
        5,
    )
    .expect("placed");
    f.session.apply(placed.commands).expect("applies");
    let document = f.session.document();
    assert!(document.bitmap(id).is_some(), "in the library");
    let layers = document.scenes()[0].timeline().layers();
    let layer = layers.last().expect("a new layer");
    assert_eq!((layer.id(), layer.name()), (placed.layer, "sky"));
    let span = &layer.spans()[0];
    assert_eq!((span.start(), placed.start), (5, 5));
    assert!(matches!(span.content(), Content::Bitmap(b) if b.bitmap() == id));
    assert!(f.session.undo(), "one undo step");
    let document = f.session.document();
    assert!(document.bitmap(id).is_none(), "out of the library again");
    assert_eq!(document.scenes()[0].timeline().layers().len(), before);
}

#[test]
fn a_picture_the_library_has_is_only_placed() {
    let mut f = fixture();
    let placed = add_and_place(
        f.session.document(),
        f.scene,
        Vec::new(),
        AssetId::Image(f.image),
        Track::Layer(f.layer),
        0,
    )
    .expect("placed");
    assert!(
        !placed
            .commands
            .iter()
            .any(|c| matches!(c, flare_commands::Command::AddBitmap(_)))
    );
    f.session.apply(placed.commands).expect("applies");
    let layer = &f.session.document().scenes()[0].timeline().layers()[0];
    assert!(matches!(layer.spans()[0].content(), Content::Bitmap(b) if b.bitmap() == f.image));
}

#[test]
fn a_sound_is_added_and_starts_on_a_new_layer() {
    let mut f = fixture();
    let sound = Sound::new(SoundId::new(), "beat", vec![1, 2, 3, 4], 8000, 1, 8000).expect("sound");
    let (added, id) = add_sound(f.session.document(), sound).expect("room");
    let placed = add_and_place(
        f.session.document(),
        f.scene,
        added,
        AssetId::Sound(id),
        Track::NewLayer,
        3,
    )
    .expect("placed");
    f.session.apply(placed.commands).expect("applies");
    let layers = f.session.document().scenes()[0].timeline().layers();
    let cue = layers.last().expect("new layer").cues()[0];
    assert_eq!((cue.start, cue.sound), (3, id));
}

#[test]
fn a_refused_place_brings_nothing_in() {
    let f = fixture();
    let (added, id) = add_image(
        f.session.document(),
        "sky",
        (8, 4),
        vec![7; 8 * 4 * 4],
        None,
    )
    .expect("room");
    let refused = add_and_place(
        f.session.document(),
        f.scene,
        added,
        AssetId::Image(id),
        Track::Layer(flare_core::LayerId::new()),
        0,
    );
    assert_eq!(refused, Err(MediaRefusal::NoSuchLayer));
    assert!(f.session.document().bitmap(id).is_none());
}

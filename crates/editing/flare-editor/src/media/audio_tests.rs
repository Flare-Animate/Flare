//! Sounds in the Library: listed, placed as cues, moved freely along and across the rows, and
//! removed when nothing plays them.
#![allow(clippy::expect_used)]

use flare_commands::Command;
use flare_core::SoundId;
use flare_document::{Layer, Sound, SoundCue};

use super::super::tests::{Fixture, fixture};
use super::super::*;

/// A two-second sound called "beat" in the fixture's Library (24 fps: 48 frames).
fn beat(f: &mut Fixture) -> SoundId {
    let sound =
        Sound::new(SoundId::new(), "beat", vec![1, 2, 3, 4], 8000, 1, 16_000).expect("sound");
    let (commands, id) = add_sound(f.session.document(), sound).expect("room");
    f.session.apply(commands).expect("applies");
    id
}

fn layers(f: &Fixture) -> Vec<Layer> {
    f.session.document().scenes()[0]
        .timeline()
        .layers()
        .to_vec()
}

#[test]
fn a_sound_is_listed_with_its_length_in_frames() {
    let mut f = fixture();
    let id = beat(&mut f);
    let all = assets(f.session.document());
    let sound = all.last().expect("listed last");
    assert_eq!(sound.id, AssetId::Sound(id));
    assert_eq!((sound.name.as_str(), sound.frames), ("beat", 48));
    assert_eq!(sound.id.kind_name(), "audio");
    assert_eq!(
        find(f.session.document(), "BEAT").map(|a| a.id),
        Some(sound.id)
    );
}

#[test]
fn a_sound_goes_on_a_new_layer_or_starts_on_one_that_is_there() {
    let mut f = fixture();
    let id = beat(&mut f);
    let placed = place(
        f.session.document(),
        f.scene,
        AssetId::Sound(id),
        Track::NewLayer,
        6,
    )
    .expect("placed");
    assert_eq!((placed.start, placed.frames), (6, 48));
    f.session.apply(placed.commands).expect("applies");
    let new = layers(&f).last().expect("bottom").clone();
    assert_eq!((new.id(), new.name()), (placed.layer, "beat"));
    assert_eq!(new.cues(), &[SoundCue::new(6, id)]);

    // On the drawing's layer, beside its frames, which stay.
    let on = place(
        f.session.document(),
        f.scene,
        AssetId::Sound(id),
        Track::Layer(f.layer),
        2,
    )
    .expect("placed");
    f.session.apply(on.commands).expect("applies");
    let drawing = layers(&f)[0].clone();
    assert_eq!(drawing.cues(), &[SoundCue::new(2, id)]);
    assert_eq!(drawing.spans().len(), 1, "the drawing is untouched");
    // A second sound on the same frame of that layer is refused.
    assert_eq!(
        place(
            f.session.document(),
            f.scene,
            AssetId::Sound(id),
            Track::Layer(f.layer),
            2
        ),
        Err(MediaRefusal::SoundThere)
    );
}

#[test]
fn a_sound_moves_along_its_row_to_another_row_or_to_a_new_one_in_one_step() {
    let mut f = fixture();
    let id = beat(&mut f);
    let placed = place(
        f.session.document(),
        f.scene,
        AssetId::Sound(id),
        Track::NewLayer,
        0,
    )
    .expect("placed");
    f.session.apply(placed.commands).expect("applies");
    let own = placed.layer;
    // Along its own row.
    let (commands, onto) =
        move_cue(f.session.document(), f.scene, own, 0, Track::Layer(own), 10).expect("moved");
    assert_eq!(onto, own);
    f.session.apply(commands).expect("applies");
    let cues = |f: &Fixture, layer| {
        layers(f)
            .iter()
            .find(|l| l.id() == layer)
            .map(|l| l.cues().to_vec())
            .expect("layer")
    };
    assert_eq!(cues(&f, own), vec![SoundCue::new(10, id)]);
    // Onto the drawing's row.
    let (commands, onto) = move_cue(
        f.session.document(),
        f.scene,
        own,
        10,
        Track::Layer(f.layer),
        3,
    )
    .expect("moved");
    f.session.apply(commands).expect("applies");
    assert_eq!(onto, f.layer);
    assert!(cues(&f, own).is_empty(), "gone from where it was");
    assert_eq!(cues(&f, f.layer), vec![SoundCue::new(3, id)]);
    assert!(f.session.undo(), "one undo step");
    assert_eq!(cues(&f, own), vec![SoundCue::new(10, id)]);
    // Below the layers, onto a new one.
    let (commands, onto) =
        move_cue(f.session.document(), f.scene, own, 10, Track::NewLayer, 20).expect("moved");
    f.session.apply(commands).expect("applies");
    assert_ne!(onto, own);
    assert_eq!(cues(&f, onto), vec![SoundCue::new(20, id)]);
    assert!(cues(&f, own).is_empty());
}

#[test]
fn a_locked_layer_neither_gives_nor_takes_a_sound() {
    let mut f = fixture();
    let id = beat(&mut f);
    let placed = place(
        f.session.document(),
        f.scene,
        AssetId::Sound(id),
        Track::NewLayer,
        0,
    )
    .expect("placed");
    f.session.apply(placed.commands).expect("applies");
    f.session
        .apply(vec![Command::UpdateLayer {
            scene: f.scene,
            layer: f.layer,
            change: flare_commands::LayerChange::Locked(true),
        }])
        .expect("locked");
    let into_locked = move_cue(
        f.session.document(),
        f.scene,
        placed.layer,
        0,
        Track::Layer(f.layer),
        0,
    );
    assert_eq!(into_locked, Err(MediaRefusal::Locked));
}

#[test]
fn a_sound_on_the_timeline_cannot_be_removed_and_one_off_it_can() {
    let mut f = fixture();
    let id = beat(&mut f);
    let placed = place(
        f.session.document(),
        f.scene,
        AssetId::Sound(id),
        Track::NewLayer,
        0,
    )
    .expect("placed");
    f.session.apply(placed.commands).expect("applies");
    assert!(matches!(
        remove(f.session.document(), AssetId::Sound(id)),
        Err(MediaRefusal::InUse(_))
    ));
    assert!(f.session.undo());
    let commands = remove(f.session.document(), AssetId::Sound(id)).expect("removable");
    f.session.apply(commands).expect("applies");
    assert!(f.session.document().sounds().is_empty());
}

#[test]
fn a_cue_is_stretched_in_one_step_and_its_bar_grows_with_it() {
    let mut f = fixture();
    let id = beat(&mut f);
    let placed = place(
        f.session.document(),
        f.scene,
        AssetId::Sound(id),
        Track::NewLayer,
        0,
    )
    .expect("placed");
    f.session.apply(placed.commands).expect("applies");
    let twice = flare_document::Stretch::new(200).expect("stretch");
    let commands =
        stretch_cue(f.session.document(), f.scene, placed.layer, 0, twice).expect("stretched");
    f.session.apply(commands).expect("applies");
    let cue = layers(&f).last().expect("layer").cues()[0];
    assert_eq!(cue.stretch, twice);
    assert_eq!(cue.played_seconds(2.0), 4.0);
    // Heard at frame 70 now (past the two seconds it was), and asking again changes nothing.
    assert!(cue_at(f.session.document(), f.scene, placed.layer, 70).is_some());
    let again = stretch_cue(f.session.document(), f.scene, placed.layer, 0, twice).expect("same");
    assert!(again.is_empty());
    assert!(stretch_cue(f.session.document(), f.scene, placed.layer, 5, twice).is_err());
}

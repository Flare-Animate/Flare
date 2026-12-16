//! Splitting a sound at a frame and taking one off its layer.
#![allow(clippy::expect_used)]

use flare_core::SoundId;
use flare_document::{Sound, SoundCue, SoundTrim};

use super::super::tests::{Fixture, fixture};
use super::super::*;

/// A two-second sound (24 fps: 48 frames) placed at frame 10 on a new layer of the fixture.
fn placed_beat(f: &mut Fixture) -> (SoundId, flare_core::LayerId) {
    let sound =
        Sound::new(SoundId::new(), "beat", vec![1, 2, 3, 4], 8000, 1, 16_000).expect("sound");
    let (commands, id) = add_sound(f.session.document(), sound).expect("room");
    f.session.apply(commands).expect("applies");
    let placed = place(
        f.session.document(),
        f.scene,
        AssetId::Sound(id),
        Track::NewLayer,
        10,
    )
    .expect("placed");
    f.session.apply(placed.commands).expect("applies");
    (id, placed.layer)
}

fn cues(f: &Fixture, layer: flare_core::LayerId) -> Vec<SoundCue> {
    f.session.document().scenes()[0]
        .timeline()
        .layers()
        .iter()
        .find(|l| l.id() == layer)
        .expect("layer")
        .cues()
        .to_vec()
}

#[test]
fn f3_splits_the_sound_in_two_that_sound_as_the_whole_did() {
    let mut f = fixture();
    let (id, layer) = placed_beat(&mut f);
    // One second in (frame 34 is 24 frames after the start at 10).
    let commands = split_cue(f.session.document(), f.scene, layer, 34).expect("split");
    f.session.apply(commands).expect("applies");
    let both = cues(&f, layer);
    assert_eq!(both.len(), 2);
    assert_eq!((both[0].start, both[0].sound), (10, id));
    assert_eq!(
        both[0].trim,
        SoundTrim {
            skip_ms: 0,
            length_ms: Some(1000)
        }
    );
    assert_eq!((both[1].start, both[1].sound), (34, id));
    assert_eq!(
        both[1].trim,
        SoundTrim {
            skip_ms: 1000,
            length_ms: None
        }
    );
    // The first part's bar ends just before the second's.
    let doc = f.session.document();
    assert_eq!(cue_at(doc, f.scene, layer, 33).map(|c| c.start), Some(10));
    assert_eq!(cue_at(doc, f.scene, layer, 34).map(|c| c.start), Some(34));
    // Splitting the second part again keeps it a piece of the same stretch.
    let commands = split_cue(doc, f.scene, layer, 46).expect("split again");
    f.session.apply(commands).expect("applies");
    let three = cues(&f, layer);
    assert_eq!(
        three[1].trim,
        SoundTrim {
            skip_ms: 1000,
            length_ms: Some(500)
        }
    );
    assert_eq!(
        three[2].trim,
        SoundTrim {
            skip_ms: 1500,
            length_ms: None
        }
    );
}

#[test]
fn a_split_needs_a_sound_heard_past_its_first_frame() {
    let mut f = fixture();
    let (_, layer) = placed_beat(&mut f);
    let doc = f.session.document();
    assert_eq!(
        split_cue(doc, f.scene, layer, 10),
        Err(MediaRefusal::NoSoundHere)
    );
    assert_eq!(
        split_cue(doc, f.scene, layer, 5),
        Err(MediaRefusal::NoSoundHere)
    );
    assert_eq!(
        split_cue(doc, f.scene, layer, 58),
        Err(MediaRefusal::NoSoundHere)
    );
    assert!(
        split_cue(doc, f.scene, layer, 57).is_ok(),
        "the last frame it plays on"
    );
}

#[test]
fn a_sound_is_taken_off_its_layer_alone() {
    let mut f = fixture();
    let (_, layer) = placed_beat(&mut f);
    let commands = split_cue(f.session.document(), f.scene, layer, 20).expect("split");
    f.session.apply(commands).expect("applies");
    let commands = remove_cue(f.session.document(), f.scene, layer, 10).expect("removed");
    f.session.apply(commands).expect("applies");
    let left = cues(&f, layer);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].start, 20);
    assert_eq!(
        remove_cue(f.session.document(), f.scene, layer, 10),
        Err(MediaRefusal::NoSuchAsset)
    );
}

//! A video's sound in the Library: listed with it, placed with it, and taken out with it unless
//! something else plays it.
#![allow(clippy::expect_used)]

use flare_commands::Command;
use std::num::NonZeroU32;

use flare_core::{FrameRate, InstanceId, LayerId, SoundId, SymbolId, Transform2D};
use flare_document::{
    BitmapInstance, Content, FrameSpan, Layer, Sound, SoundCue, Symbol, Timeline, VideoSource,
};

use super::tests::{Fixture, fixture};
use super::*;

/// The fixture's video, again, as "talk" with a sound of its own: one second at 8 kHz.
fn talking(f: &mut Fixture) -> (SymbolId, SoundId) {
    // The document keeps a sound's file as it is; what it holds is not read here.
    let sound = Sound::new(SoundId::new(), "talk", vec![1, 2, 3, 4], 8000, 1, 8000).expect("sound");
    // Two frames of the fixture's first picture, on a layer of its own.
    let picture = f.session.document().bitmaps()[0].id();
    let shown = BitmapInstance::new(InstanceId::new(), picture, Transform2D::IDENTITY);
    let span = FrameSpan::new(0, NonZeroU32::new(2).expect("two"), Content::Bitmap(shown));
    let layer = Layer::new(LayerId::new(), "talk", vec![span]).expect("layer");
    let rate = FrameRate::new(24, 1).expect("rate");
    let mark = VideoSource::new("talk.mp4", rate)
        .expect("mark")
        .with_sound(Some(sound.id()));
    let talk =
        Symbol::new(SymbolId::new(), "talk", Timeline::new(vec![layer])).with_video(Some(mark));
    let ids = (talk.id(), sound.id());
    f.session
        .apply(vec![Command::AddSound(sound), Command::AddSymbol(talk)])
        .expect("applies");
    ids
}

#[test]
fn a_video_lists_how_long_its_sound_runs() {
    let mut f = fixture();
    let (talk, _) = talking(&mut f);
    let document = f.session.document();
    let with = asset(document, AssetId::Video(talk)).expect("talk");
    assert!((with.sound_seconds.expect("has sound") - 1.0).abs() < 1e-9);
    let without = asset(document, AssetId::Video(f.video)).expect("walk");
    assert_eq!(without.sound_seconds, None);
}

#[test]
fn a_placed_video_plays_its_sound_from_the_clip() {
    let mut f = fixture();
    let (talk, sound) = talking(&mut f);
    let placed = place(
        f.session.document(),
        f.scene,
        AssetId::Video(talk),
        Track::NewLayer,
        12,
    )
    .expect("placed");
    f.session.apply(placed.commands).expect("applies");
    let document = f.session.document();
    let clips = document.clip_sounds(document.scenes()[0].timeline());
    assert_eq!(clips.len(), 1);
    assert_eq!((clips[0].1.start, clips[0].1.sound), (12, sound));
    // Trimming the clip's start skips into the sound with the pictures.
    let layer = document.scenes()[0]
        .timeline()
        .layers()
        .iter()
        .find(|l| l.id() == placed.layer)
        .expect("layer")
        .clone();
    let trimmed = trim_start(f.scene, &layer, 12, 13).expect("trimmed");
    f.session.apply(trimmed).expect("applies");
    let document = f.session.document();
    let (_, clip) = document.clip_sounds(document.scenes()[0].timeline())[0];
    assert_eq!(clip.start, 13);
    assert!((clip.from_seconds - 1.0 / 24.0).abs() < 1e-9);
}

#[test]
fn removing_a_video_takes_its_sound_unless_a_cue_plays_it() {
    let mut f = fixture();
    let (talk, sound) = talking(&mut f);
    let commands = remove(f.session.document(), AssetId::Video(talk)).expect("removable");
    assert!(commands.contains(&Command::RemoveSound(sound)));
    let mut alone = fixture();
    let (talk_alone, _) = talking(&mut alone);
    let commands = remove(alone.session.document(), AssetId::Video(talk_alone)).expect("ok");
    alone.session.apply(commands).expect("applies");
    assert!(alone.session.document().sounds().is_empty(), "gone with it");

    let cue = SoundCue { start: 0, sound };
    f.session
        .apply(vec![Command::SetCues {
            scene: f.scene,
            layer: f.layer,
            cues: vec![cue],
        }])
        .expect("cued");
    let commands = remove(f.session.document(), AssetId::Video(talk)).expect("removable");
    assert!(
        !commands.contains(&Command::RemoveSound(sound)),
        "a cue still plays it"
    );
    f.session.apply(commands).expect("applies");
    assert_eq!(f.session.document().sounds().len(), 1);
}

#[test]
fn a_clip_dropped_below_the_layers_moves_onto_a_new_one_with_its_sound() {
    let mut f = fixture();
    let (talk, sound) = talking(&mut f);
    let placed = place(
        f.session.document(),
        f.scene,
        AssetId::Video(talk),
        Track::Layer(f.layer),
        12,
    )
    .expect("placed");
    f.session.apply(placed.commands).expect("applies");
    let (commands, new) =
        move_to_new_layer(f.session.document(), f.scene, f.layer, 12, 20).expect("moved");
    f.session.apply(commands).expect("applies");
    let document = f.session.document();
    let layers = document.scenes()[0].timeline().layers();
    let moved = layers.last().expect("at the bottom");
    assert_eq!((moved.id(), moved.name()), (new, "talk"));
    assert_eq!(moved.spans()[0].start(), 20);
    assert!(
        layers[0].spans().iter().all(|s| s.start() != 12),
        "gone from where it was"
    );
    let clips = document.clip_sounds(document.scenes()[0].timeline());
    assert_eq!(
        (clips[0].0.id(), clips[0].1.start, clips[0].1.sound),
        (new, 20, sound)
    );
    assert!(f.session.undo(), "one undo step");
}

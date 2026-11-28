#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{
    DocumentId, FrameRate, InstanceId, LayerId, SceneId, SoundId, SymbolId, Transform2D,
};

use crate::{
    Content, Diagnostic, Document, FrameSpan, Instance, Layer, PlayMode, Playback, Scene, Sound,
    Symbol, Timeline, VideoSource,
};

fn rate() -> FrameRate {
    FrameRate::new(24, 1).expect("rate")
}

fn sound(id: SoundId) -> Sound {
    Sound::new(id, "walk", vec![1, 2, 3, 4], 48_000, 2, 96_000).expect("sound")
}

/// A video read with its sound `sound`, and a scene with one layer per `(start, frames, first
/// frame, mode)` clip of it.
fn document(sound: SoundId, clips: &[(u32, u32, u32, PlayMode)]) -> Document {
    let video = SymbolId::new();
    let mark = VideoSource::new("walk.mp4", rate())
        .expect("mark")
        .with_sound(Some(sound));
    let symbol = Symbol::new(video, "walk", Timeline::default()).with_video(Some(mark));
    let layers = clips
        .iter()
        .map(|&(start, frames, first_frame, mode)| {
            let instance = Instance::new(InstanceId::new(), video, Transform2D::IDENTITY)
                .with_playback(Playback { mode, first_frame });
            let span = FrameSpan::new(
                start,
                NonZeroU32::new(frames).expect("frames"),
                Content::Instance(instance),
            );
            Layer::new(LayerId::new(), "clip", vec![span]).expect("layer")
        })
        .collect();
    let scene = Scene::new(SceneId::new(), "S", Timeline::new(layers));
    Document::new(DocumentId::new(), rate(), vec![scene], vec![symbol]).expect("document")
}

#[test]
fn a_clip_plays_its_videos_sound_from_its_first_picture() {
    let id = SoundId::new();
    let doc = document(
        id,
        &[
            (10, 48, 0, PlayMode::PlayOnce),
            (0, 24, 12, PlayMode::PlayOnce),
        ],
    )
    .with_sounds(vec![sound(id)])
    .expect("sounds");
    let found = doc.clip_sounds(doc.scenes()[0].timeline());
    let clips: Vec<_> = found.iter().map(|(_, c)| *c).collect();
    assert_eq!(clips.len(), 2);
    assert_eq!(
        (clips[0].start, clips[0].frames, clips[0].sound),
        (10, 48, id)
    );
    assert!(clips[0].from_seconds.abs() < 1e-9);
    // Trimmed to start 12 pictures in: half a second into the sound.
    assert!((clips[1].from_seconds - 0.5).abs() < 1e-9);
}

#[test]
fn a_still_or_backwards_clip_is_silent() {
    let id = SoundId::new();
    let doc = document(
        id,
        &[
            (0, 10, 0, PlayMode::SingleFrame),
            (0, 10, 5, PlayMode::PlayOnceReverse),
        ],
    )
    .with_sounds(vec![sound(id)])
    .expect("sounds");
    assert!(doc.clip_sounds(doc.scenes()[0].timeline()).is_empty());
}

#[test]
fn what_is_heard_from_a_frame() {
    let id = SoundId::new();
    let doc = document(id, &[(10, 48, 24, PlayMode::PlayOnce)])
        .with_sounds(vec![sound(id)])
        .expect("sounds");
    let (_, clip) = doc.clip_sounds(doc.scenes()[0].timeline())[0];
    // Before the clip: from its own start, for all of it.
    let (at, length) = clip.heard_from(0, 24.0).expect("ahead");
    assert!((at - 1.0).abs() < 1e-9 && (length - 2.0).abs() < 1e-9);
    // Half a second into the clip.
    let (at, length) = clip.heard_from(22, 24.0).expect("inside");
    assert!((at - 1.5).abs() < 1e-9 && (length - 1.5).abs() < 1e-9);
    assert_eq!(clip.heard_from(58, 24.0), None, "the clip has ended");
    assert_eq!(clip.heard_from(10, 0.0), None, "no rate");
}

#[test]
fn a_video_that_names_a_missing_sound_is_refused() {
    let id = SoundId::new();
    let errors = document(id, &[]).with_sounds(vec![]).expect_err("dangling");
    assert!(matches!(
        errors[0],
        Diagnostic::DanglingVideoSound { sound, .. } if sound == id
    ));
}

#[test]
fn removing_a_layer_never_takes_a_videos_sound() {
    let id = SoundId::new();
    let cue = crate::SoundCue {
        start: 0,
        sound: id,
    };
    let layer = Layer::new(LayerId::new(), "Sound", vec![])
        .expect("layer")
        .with_cues(vec![cue])
        .expect("cue");
    let layer_id = layer.id();
    let doc = document(id, &[]);
    let mut scenes = doc.scenes().to_vec();
    scenes[0] = Scene::new(scenes[0].id(), "S", Timeline::new(vec![layer]));
    let doc = Document::new(DocumentId::new(), rate(), scenes, doc.symbols().to_vec())
        .expect("document")
        .with_sounds(vec![sound(id)])
        .expect("sounds");
    assert!(doc.sounds_only_played_by(layer_id).is_empty());
}

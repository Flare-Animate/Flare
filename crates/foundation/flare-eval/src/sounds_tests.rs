use std::num::NonZeroU32;

use flare_core::{
    DocumentId, FrameRate, InstanceId, LayerId, SceneId, SoundId, SymbolId, Transform2D,
};
use flare_document::{
    Content, Document, FrameSpan, Instance, Layer, PlayMode, Playback, Scene, Sound, SoundCue,
    Symbol, Timeline,
};

use super::{SoundStart, sound_starts};

fn sound() -> Sound {
    Sound::new(SoundId::new(), "s", vec![1; 4], 8000, 1, 4).expect("sound")
}

fn cued(start: u32, sound: &Sound) -> Layer {
    Layer::new(LayerId::new(), "Sound", vec![])
        .expect("layer")
        .with_cues(vec![SoundCue::new(start, sound.id())])
        .expect("cues")
}

/// A layer that shows `symbol` from `start` for `duration` frames.
fn showing(symbol: SymbolId, start: u32, duration: u32, playback: Playback, silent: bool) -> Layer {
    let instance = Instance::new(InstanceId::new(), symbol, Transform2D::IDENTITY)
        .with_playback(playback)
        .with_silent(silent);
    let span = FrameSpan::new(
        start,
        NonZeroU32::new(duration).expect("nonzero"),
        Content::Instance(instance),
    );
    Layer::new(LayerId::new(), "Art", vec![span]).expect("layer")
}

/// A layer `frames` long with nothing on it, to give a symbol its length.
fn blank(frames: u32) -> Layer {
    let span = FrameSpan::new(0, NonZeroU32::new(frames).expect("nonzero"), Content::Empty);
    Layer::new(LayerId::new(), "Blank", vec![span]).expect("layer")
}

fn looping() -> Playback {
    Playback {
        mode: PlayMode::Loop,
        first_frame: 0,
    }
}

fn document(scene: Vec<Layer>, symbols: Vec<Symbol>, sounds: Vec<Sound>) -> (Document, SceneId) {
    let id = SceneId::new();
    let document = Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![Scene::new(id, "S", Timeline::new(scene))],
        symbols,
    )
    .expect("document")
    .with_sounds(sounds)
    .expect("sounds");
    (document, id)
}

fn frames(starts: &[SoundStart]) -> Vec<u32> {
    starts.iter().map(|s| s.frame).collect()
}

#[test]
fn a_cue_in_the_scene_starts_at_its_frame() {
    let s = sound();
    let (doc, scene) = document(vec![cued(7, &s)], vec![], vec![s.clone()]);
    assert_eq!(
        sound_starts(&doc, scene),
        vec![SoundStart {
            sound: s.id(),
            frame: 7,
            trim: flare_document::SoundTrim::WHOLE,
            stretch: flare_document::Stretch::NONE,
        }]
    );
    assert!(sound_starts(&doc, SceneId::new()).is_empty());
}

#[test]
fn a_cue_inside_a_looping_graphic_starts_each_time_round() {
    let s = sound();
    let id = SymbolId::new();
    let symbol = Symbol::new(id, "Walk", Timeline::new(vec![cued(1, &s), blank(4)]));
    // Shown from frame 10 for 10 frames: the symbol's frame 1 is at 11, 15 and 19.
    let scene = vec![showing(id, 10, 10, looping(), false)];
    let (doc, scene_id) = document(scene, vec![symbol], vec![s]);
    assert_eq!(frames(&sound_starts(&doc, scene_id)), vec![11, 15, 19]);
}

#[test]
fn a_graphic_played_once_starts_its_sound_once_and_one_held_does_not_repeat_it() {
    let s = sound();
    let id = SymbolId::new();
    let symbol = Symbol::new(id, "Walk", Timeline::new(vec![cued(0, &s), blank(3)]));
    let once = Playback {
        mode: PlayMode::PlayOnce,
        first_frame: 0,
    };
    let held = Playback {
        mode: PlayMode::SingleFrame,
        first_frame: 0,
    };
    let scene = vec![
        showing(id, 0, 9, once, false),
        showing(id, 20, 9, held, false),
    ];
    let (doc, scene_id) = document(scene, vec![symbol], vec![s]);
    assert_eq!(frames(&sound_starts(&doc, scene_id)), vec![0, 20]);
}

#[test]
fn a_silent_instance_and_a_hidden_layer_are_not_heard() {
    let s = sound();
    let id = SymbolId::new();
    let symbol = Symbol::new(id, "Walk", Timeline::new(vec![cued(0, &s), blank(4)]));
    let hidden = cued(3, &s).with_visible(false);
    let scene = vec![showing(id, 0, 4, looping(), true), hidden];
    let (doc, scene_id) = document(scene, vec![symbol], vec![s]);
    assert!(sound_starts(&doc, scene_id).is_empty());
}

#[test]
fn a_sound_two_symbols_deep_reaches_the_scene() {
    let s = sound();
    let (inner, outer) = (SymbolId::new(), SymbolId::new());
    let inner_symbol = Symbol::new(inner, "Mouth", Timeline::new(vec![cued(2, &s), blank(5)]));
    // The outer symbol shows the inner one from its frame 3.
    let outer_symbol = Symbol::new(
        outer,
        "Head",
        Timeline::new(vec![showing(inner, 3, 5, looping(), false)]),
    );
    let scene = vec![showing(outer, 100, 8, looping(), false)];
    let (doc, scene_id) = document(scene, vec![inner_symbol, outer_symbol], vec![s]);
    assert_eq!(frames(&sound_starts(&doc, scene_id)), vec![105]);
}

#[test]
fn a_trimmed_start_is_heard_for_its_part_only() {
    let start = SoundStart {
        sound: sound().id(),
        frame: 0,
        stretch: flare_document::Stretch::NONE,
        trim: flare_document::SoundTrim {
            skip_ms: 500,
            length_ms: Some(1000),
        },
    };
    assert_eq!(start.heard_after(0.0, 3.0), Some((0.5, Some(1.0))));
    assert_eq!(start.heard_after(0.25, 3.0), Some((0.75, Some(0.75))));
    assert_eq!(start.heard_after(1.0, 3.0), None, "the part is over");
    let whole = SoundStart {
        trim: flare_document::SoundTrim::WHOLE,
        ..start
    };
    assert_eq!(whole.heard_after(1.0, 3.0), Some((1.0, None)));
    assert_eq!(whole.heard_after(3.0, 3.0), None);
}

#[test]
fn a_muted_layer_and_one_in_a_muted_folder_play_nothing_not_even_their_symbols() {
    let s = sound();
    let id = SymbolId::new();
    let symbol = Symbol::new(id, "Walk", Timeline::new(vec![cued(0, &s), blank(4)]));
    let art = showing(id, 0, 4, looping(), false).with_muted(true);
    let folder = Layer::new(LayerId::new(), "Folder", vec![])
        .expect("folder")
        .with_folder(true)
        .with_muted(true);
    let inside = cued(2, &s).with_parent(Some(folder.id()));
    let heard = cued(5, &s);
    let scene = vec![art, folder, inside, heard];
    let (doc, scene_id) = document(scene, vec![symbol], vec![s]);
    assert_eq!(frames(&sound_starts(&doc, scene_id)), vec![5]);
}

#[test]
fn a_stretched_cue_plays_its_part_for_longer() {
    let s = sound();
    let stretch = flare_document::Stretch::new(200).expect("stretch");
    let layer = Layer::new(LayerId::new(), "Voice", vec![])
        .expect("layer")
        .with_cues(vec![SoundCue::new(2, s.id()).stretched(stretch)])
        .expect("cues");
    let (doc, scene) = document(vec![layer], vec![], vec![s]);
    let starts = sound_starts(&doc, scene);
    assert_eq!(starts[0].stretch, stretch);
    assert_eq!(starts[0].played_seconds(1.5), 3.0);
}

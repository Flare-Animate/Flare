//! The eighth list of the studio's fixes: F3 cuts the sound under the playhead in two, and the
//! sound editor drags where a sound starts and ends over its waveform.

use super::super::sound_editor::{Grip, dragged, grip_at, kept, on_frame, trim_of};
use super::*;
use flare_document::SoundTrim;

#[test]
fn f3_cuts_the_sound_under_the_playhead_even_from_the_drawing_layer() {
    use super::sound_helpers::wav_file;
    let dir = tempfile::tempdir().expect("dir");
    let path = wav_file(dir.path(), "a.wav"); // one second: 24 frames
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    rect(&mut ws);
    ws.set_frame(0);
    ws.import_sound(&path);
    let sound_layer = ws.document().scenes()[0].timeline().layers()[1].id();
    assert!(
        !ws.is_enabled(MenuAction::SplitSound),
        "nothing to cut on the sound's first frame"
    );
    ws.set_frame(12);
    assert!(ws.is_enabled(MenuAction::SplitSound));
    assert_eq!(MenuAction::SplitSound.shortcut(), Some("F3"));
    ws.perform(MenuAction::SplitSound);
    let cues = ws.layer(sound_layer).expect("layer").cues().to_vec();
    assert_eq!(cues.iter().map(|c| c.start).collect::<Vec<_>>(), [0, 12]);
    assert_eq!(cues[0].trim.length_ms, Some(500));
    assert_eq!(cues[1].trim.skip_ms, 500);
    // The editor opens on the second part, and draws.
    ws.toggle_sound_editor();
    run(&mut ws, &ctx, 0.0);
    run(&mut ws, &ctx, 0.1);
    assert!(ws.sound_editor_open());
    // One undo puts the sound back whole.
    ws.perform(MenuAction::Undo);
    assert_eq!(ws.layer(sound_layer).expect("layer").cues().len(), 1);
}

#[test]
fn dragging_in_the_sound_editor_cuts_and_slides_the_kept_stretch() {
    // A twenty-second sound heard from second 10 to the end.
    let whole = 20.0;
    let trim = trim_of(10.0, 20.0, whole);
    assert_eq!(
        trim,
        SoundTrim {
            skip_ms: 10_000,
            length_ms: None
        }
    );
    assert_eq!(kept(trim, whole), (10.0, 20.0));
    let held = (10.0, 20.0);
    // Near an edge takes it; between them takes the stretch; outside, the nearer side's edge.
    assert_eq!(grip_at(10.1, held, 0.2), Grip::Start);
    assert_eq!(grip_at(19.9, held, 0.2), Grip::End);
    assert_eq!(grip_at(15.0, held, 0.2), Grip::Stretch(5.0));
    assert_eq!(grip_at(2.0, held, 0.2), Grip::Start);
    // The start dragged to 12 s; the end to 16 s: four seconds heard from 12.
    let moved = dragged(Grip::Start, held, 12.0, whole);
    let moved = dragged(Grip::End, moved, 16.0, whole);
    assert_eq!(moved, (12.0, 16.0));
    assert_eq!(
        trim_of(moved.0, moved.1, whole),
        SoundTrim {
            skip_ms: 12_000,
            length_ms: Some(4_000)
        }
    );
    // Slid past the end, the stretch stops at it, as long as it was.
    assert_eq!(
        dragged(Grip::Stretch(1.0), moved, 30.0, whole),
        (16.0, 20.0)
    );
    // An edge cannot pass the other.
    assert!(dragged(Grip::Start, moved, 18.0, whole).0 < 16.0);
    // Cuts fall on whole frames.
    assert!((on_frame(1.02, 24.0) - 1.0).abs() < 1e-9);
}

//! Moving things freely on the timeline with the pointer, as in a video editor: a sound's bar
//! along its row, onto the empty row under the layers and onto another layer's row; a clip onto
//! the empty row; and sounds brought into the Library to be dragged out of it.

use egui::{Modifiers, PointerButton};
use flare_document::SoundCue;
use flare_editor::media::{self, AssetId, Track};

use super::*;

/// Presses on frame `from.1` of row `from.0`, drags to `to` over a few passes, and lets go.
fn drag(ws: &mut Workspace, ctx: &egui::Context, time: f64, from: (usize, f32), to: (usize, f32)) {
    let (from, to) = (at(ws, from.0, from.1), at(ws, to.0, to.1));
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let mid = from + (to - from) * 0.5;
    let steps = [
        vec![Event::PointerMoved(from)],
        vec![button(from, true)],
        vec![Event::PointerMoved(from + egui::vec2(0.0, 1.0))],
        vec![Event::PointerMoved(mid)],
        vec![Event::PointerMoved(to)],
        vec![button(to, false)],
    ];
    for (i, events) in steps.into_iter().enumerate() {
        pass(ws, ctx, input(time + i as f64 * 0.05, events));
    }
}

/// The middle of frame `frame` on row `row` of the timeline as last drawn.
fn at(ws: &Workspace, row: usize, frame: f32) -> Pos2 {
    let layout = ws.timeline_layout.expect("the timeline is drawn");
    Pos2::new(
        layout.frame_x(frame + 0.5),
        layout.row_top(row) + timeline::ROW / 2.0,
    )
}

fn cues(ws: &Workspace, row: usize) -> Vec<SoundCue> {
    ws.document().scenes()[0].timeline().layers()[row]
        .cues()
        .to_vec()
}

#[test]
fn a_sounds_bar_is_dragged_along_its_row_below_the_layers_and_onto_another_row() {
    let dir = tempfile::tempdir().expect("dir");
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    rect(&mut ws); // a drawing on frames 0 to 23 of the first layer
    ws.set_frame(10);
    ws.import_sound(&wav_file(dir.path(), "beat.wav")); // one second, on a new layer at 10
    let sound = ws.document().sounds()[0].id();
    run(&mut ws, &ctx, 0.0);
    // Along its own row: grabbed four frames in, let go eight frames on.
    drag(&mut ws, &ctx, 0.1, (1, 14.0), (1, 22.0));
    assert_eq!(cues(&ws, 1), vec![SoundCue { start: 18, sound }]);
    // Onto the empty row under the layers: a layer of its own.
    drag(&mut ws, &ctx, 1.0, (1, 20.0), (2, 30.0));
    assert_eq!(layer_count(&ws), 3);
    assert!(cues(&ws, 1).is_empty(), "gone from where it was");
    assert_eq!(cues(&ws, 2), vec![SoundCue { start: 28, sound }]);
    // Onto the drawing's row, past its drawing, which stays.
    drag(&mut ws, &ctx, 2.0, (2, 28.0), (0, 30.0));
    assert_eq!(cues(&ws, 0), vec![SoundCue { start: 30, sound }]);
    assert!(cues(&ws, 2).is_empty());
    assert_eq!(
        ws.document().scenes()[0].timeline().layers()[0]
            .spans()
            .len(),
        1
    );
    // Each move was one step.
    assert!(ws.session.undo());
    assert_eq!(cues(&ws, 2), vec![SoundCue { start: 28, sound }]);
}

#[test]
fn a_clip_dragged_onto_the_empty_row_moves_onto_a_new_layer() {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    rect(&mut ws);
    let picture = flare_runtime::rgba_png(8, 8, &[200; 256]).expect("png");
    ws.import_image_bytes("sky.png", picture, false);
    let asset = ws.library.selected_media.expect("in the Library");
    ws.place_media(asset, Track::NewLayer, 4);
    run(&mut ws, &ctx, 0.0);
    assert_eq!(layer_count(&ws), 2);
    drag(&mut ws, &ctx, 0.1, (1, 10.0), (2, 12.0));
    let layers = ws.document().scenes()[0].timeline().layers();
    assert_eq!(layers.len(), 3);
    assert!(layers[1].spans().is_empty(), "it left its old layer");
    assert_eq!(layers[2].spans()[0].start(), 6);
    assert_eq!(layers[2].name(), "sky.png");
}

#[test]
fn a_sound_comes_into_the_library_or_onto_the_stage_and_is_placed_from_the_library() {
    let dir = tempfile::tempdir().expect("dir");
    let path = wav_file(dir.path(), "beat.wav");
    let mut ws = workspace();
    rect(&mut ws);
    ws.import_file(&path, false);
    assert_eq!(layer_count(&ws), 1, "into the Library only");
    let listed = media::assets(ws.document());
    let sound = listed
        .iter()
        .find(|a| a.id.kind_name() == "audio")
        .expect("listed");
    assert_eq!((sound.name.as_str(), sound.frames), ("beat", 24));
    assert_eq!(ws.library.selected_media, Some(sound.id));
    let AssetId::Sound(id) = sound.id else {
        panic!("a sound")
    };
    // Dragged out onto the timeline, it starts there on a new layer.
    ws.place_media(sound.id, Track::NewLayer, 5);
    assert_eq!(
        cues(&ws, 1),
        vec![SoundCue {
            start: 5,
            sound: id
        }]
    );
    // Import to Stage puts it at the playhead on a layer of its own.
    ws.set_frame(9);
    ws.import_file(&path, true);
    assert_eq!(layer_count(&ws), 3);
    assert_eq!(cues(&ws, 2)[0].start, 9);
}

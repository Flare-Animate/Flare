//! The seventh list of the studio's fixes: the Subselection tool on a long brushed drawing keeps
//! what the window sends to the graphics card small.

use super::*;

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// How many indices the frame `input` draws come to once tessellated.
fn indices_drawn(ws: &mut Workspace, ctx: &egui::Context, input: RawInput) -> usize {
    let mut output = ctx.run_ui(input, |ui| ws.show(ui));
    output.textures_delta.clear();
    ctx.tessellate(std::mem::take(&mut output.shapes), output.pixels_per_point)
        .iter()
        .map(|p| match &p.primitive {
            egui::epaint::Primitive::Mesh(mesh) => mesh.indices.len(),
            _ => 0,
        })
        .sum()
}

#[test]
fn the_points_of_a_long_brushed_drawing_are_drawn_lightly() {
    let mut ws = workspace();
    ws.paint.object_drawing = false;
    let ctx = egui::Context::default();
    run(&mut ws, &ctx, 0.0);
    run(&mut ws, &ctx, 0.1);
    ws.set_tool(Tool::Brush);
    // A long scribble, round and round with a wobble, as a hand draws.
    let centre = Pos2::new(600.0, 350.0);
    let points: Vec<Pos2> = (0..=800u16)
        .map(|i| {
            let i = f32::from(i);
            let turn = i / 800.0 * 40.0;
            centre
                + egui::vec2(
                    80.0 * turn.cos() + (i * 0.37).sin() * 25.0,
                    60.0 * turn.sin(),
                )
        })
        .collect();
    let mut time = 0.2;
    pass(
        &mut ws,
        &ctx,
        input(time, vec![Event::PointerMoved(points[0])]),
    );
    time += 0.05;
    pass(&mut ws, &ctx, input(time, vec![button(points[0], true)]));
    for p in &points[1..] {
        time += 0.016;
        pass(&mut ws, &ctx, input(time, vec![Event::PointerMoved(*p)]));
    }
    time += 0.02;
    pass(&mut ws, &ctx, input(time, vec![button(points[800], false)]));
    ws.set_tool(Tool::Select);
    let on_line = points[10];
    for (pressed, step) in [(true, 0.1), (false, 0.15)] {
        pass(
            &mut ws,
            &ctx,
            input(time + step, vec![button(on_line, pressed)]),
        );
    }
    time += 0.3;
    ws.set_tool(Tool::Subselection);
    let anchors = ws.anchor_points().len();
    assert!(anchors > 5_000, "a drawing with many points: {anchors}");
    let indices = indices_drawn(&mut ws, &ctx, input(time, vec![]));
    // Two plain quads a point: twelve indices each, and the rest of the window.
    assert!(
        indices < anchors * 12 + 60_000,
        "{indices} indices for {anchors} points"
    );
}

#[test]
fn a_trimmed_sound_plays_only_its_part_and_its_bar_is_that_long() {
    use super::sound_helpers::wav_file;
    let dir = tempfile::tempdir().expect("dir");
    let path = wav_file(dir.path(), "a.wav"); // one second
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    rect(&mut ws);
    ws.set_frame(0);
    ws.import_sound(&path);
    let scene = ws.scene_id().expect("scene");
    let layer = ws.document().scenes()[0].timeline().layers()[1].id();
    let trim = flare_document::SoundTrim {
        skip_ms: 250,
        length_ms: Some(500),
    };
    let commands =
        flare_editor::media::trim_cue(ws.document(), scene, layer, 0, trim).expect("trimmed");
    ws.run_batch(commands, "trim");
    let excerpt = |ws: &mut Workspace| {
        ws.take_audio_events()
            .into_iter()
            .find_map(|e| match e {
                AudioEvent::Play { excerpt, .. } => Some(excerpt),
                AudioEvent::Stop => None,
            })
            .map(|e| (e.offset_seconds, e.length_seconds))
    };
    ws.playing = true;
    run(&mut ws, &ctx, 0.0);
    assert_eq!(excerpt(&mut ws), Some((0.25, Some(0.5))));
    // From inside the part, the rest of it is heard.
    ws.playing = false;
    run(&mut ws, &ctx, 0.1);
    ws.take_audio_events();
    ws.set_frame(6);
    ws.playing = true;
    run(&mut ws, &ctx, 0.2);
    let (offset, length) = excerpt(&mut ws).expect("still heard");
    // However far in playing begins, the part heard ends three quarters into the sound.
    let length = length.expect("a part");
    assert!(
        offset > 0.25 && (offset + length - 0.75).abs() < 1e-6,
        "{offset} {length}"
    );
    // Past the part, nothing.
    ws.playing = false;
    run(&mut ws, &ctx, 0.3);
    ws.take_audio_events();
    ws.set_frame(20);
    ws.playing = true;
    run(&mut ws, &ctx, 0.4);
    assert_eq!(excerpt(&mut ws), None);
    // It is saved and read back.
    let file = dir.path().join("trim.flare");
    flare_storage::save(ws.document(), &file).expect("saved");
    let back = flare_storage::load(&file).expect("read");
    assert_eq!(back.scenes()[0].timeline().layers()[1].cues()[0].trim, trim);
}

#[test]
fn the_frame_picker_offers_keyframes_or_every_frame() {
    let mut ws = workspace();
    rect(&mut ws);
    ws.set_frame(5);
    ws.perform(MenuAction::InsertKeyframe);
    let timeline = ws.document().scenes()[0].timeline().clone();
    let keys = super::super::graphic_frames::offered_frames(&timeline, true);
    assert_eq!(keys, vec![0, 5]);
    let all = super::super::graphic_frames::offered_frames(&timeline, false);
    let count = u32::try_from(timeline.frame_count()).expect("frames");
    assert_eq!(all, (0..count).collect::<Vec<_>>());
}

#[test]
fn the_frame_picker_draws_the_frames_of_the_selected_graphic() {
    let mut ws = workspace();
    ws.library.new_kind = flare_document::SymbolKind::Graphic;
    draw_and_select(&mut ws);
    ws.convert_selection_to_symbol();
    ws.toggle_graphic_frames();
    let ctx = egui::Context::default();
    // The pictures are drawn over the first frames of the window.
    for step in 0..3 {
        run(&mut ws, &ctx, f64::from(step) * 0.1);
    }
    assert!(ws.graphic_frames.open);
    assert!(
        !ws.graphic_frames.pictures.is_empty(),
        "the graphic's frame is drawn"
    );
    assert!(
        ws.selected_playback().is_some(),
        "the graphic is still selected"
    );
}

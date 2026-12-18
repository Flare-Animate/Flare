use super::*;

#[test]
fn stage_size_and_background_drive_export_defaults() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    let out = dir.path().join("f.png").to_string_lossy().into_owned();
    json(&[
        "new",
        &file,
        "--width",
        "32",
        "--height",
        "16",
        "--background",
        "102030",
    ]);
    let info = json(&["info", &file]);
    assert_eq!(
        (
            info["stage"]["width"].as_u64(),
            info["stage"]["height"].as_u64()
        ),
        (Some(32), Some(16))
    );

    // No size flags: the PNG matches the stage and uses its background color.
    json(&["export", &file, &out]);
    let image = read_png(&out);
    assert_eq!((image.1, image.2), (32, 16));
    assert_eq!(pixel(&image, 5, 5), [0x10, 0x20, 0x30, 255]);

    // The stage can be changed later, and only the given fields change.
    json(&["set-stage", &file, "--width", "8"]);
    json(&["export", &file, &out]);
    let image = read_png(&out);
    assert_eq!((image.1, image.2), (8, 16));
    assert_eq!(pixel(&image, 1, 1), [0x10, 0x20, 0x30, 255]);
}

#[test]
fn invalid_stages_are_rejected_without_touching_the_file() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    assert!(!run(&["new", &file, "--width", "0"]).status.success());
    assert!(!std::path::Path::new(&file).exists());
    json(&["new", &file]);
    let before = std::fs::read(&file).expect("read");
    assert!(
        !run(&["set-stage", &file, "--height", "99999"])
            .status
            .success()
    );
    assert!(
        !run(&["set-stage", &file, "--background", "nope"])
            .status
            .success()
    );
    assert_eq!(std::fs::read(&file).expect("read"), before);
}

#[test]
fn outlined_rectangles_render_with_their_stroke() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    let out = dir.path().join("f.png").to_string_lossy().into_owned();
    json(&["new", &file, "--width", "30", "--height", "30"]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "10",
        "10",
        "10",
        "10",
        "--color",
        "FF0000",
        "--stroke",
        "0000FF",
        "--stroke-width",
        "4",
    ]);
    json(&["export", &file, &out]);
    let image = read_png(&out);
    assert_eq!(pixel(&image, 15, 15), [255, 0, 0, 255], "fill inside");
    assert_eq!(
        pixel(&image, 10, 15),
        [0, 0, 255, 255],
        "stroke on the edge"
    );
    assert_eq!(
        pixel(&image, 8, 15),
        [0, 0, 255, 255],
        "stroke reaches 2px outside"
    );
    assert_eq!(
        pixel(&image, 5, 15),
        [255, 255, 255, 255],
        "background beyond"
    );

    let before = std::fs::read(&file).expect("read");
    assert!(
        !run(&[
            "draw-rect",
            &file,
            "--rect",
            "0",
            "0",
            "5",
            "5",
            "--stroke",
            "000000",
            "--stroke-width",
            "0"
        ])
        .status
        .success()
    );
    assert_eq!(std::fs::read(&file).expect("read"), before);
}

#[test]
fn frame_operations_edit_the_timeline_and_reject_what_does_not_apply() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    let spans = |file: &str| json(&["info", file])["scenes"][0]["layers"][0]["spans"].as_u64();
    json(&["new", &file, "--width", "20", "--height", "20"]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "0",
        "0",
        "5",
        "5",
        "--duration",
        "10",
    ]);

    json(&["frame", "insert-keyframe", &file, "--at", "4"]);
    assert_eq!(spans(&file), Some(2));
    json(&["frame", "insert-blank-keyframe", &file, "--at", "7"]);
    assert_eq!(spans(&file), Some(3));

    // Frame 7 onward is now empty, so a render there shows only the background.
    let out = dir.path().join("f.png").to_string_lossy().into_owned();
    json(&["export", &file, &out, "--frame", "8"]);
    assert_eq!(pixel(&read_png(&out), 2, 2), [255, 255, 255, 255]);
    json(&["export", &file, &out, "--frame", "5"]);
    assert_eq!(pixel(&read_png(&out), 2, 2), [0, 0, 0, 255]);

    json(&["frame", "clear-keyframe", &file, "--at", "7"]);
    assert_eq!(
        spans(&file),
        Some(2),
        "the blank keyframe merges into the previous span"
    );
    // With --to, every frame of the range becomes a keyframe, and every keyframe that starts in
    // the range is cleared at once.
    json(&["frame", "insert-keyframe", &file, "--at", "6", "--to", "8"]);
    assert_eq!(spans(&file), Some(5), "frames 6, 7 and 8 are keyframes");
    json(&["frame", "clear-keyframe", &file, "--at", "5", "--to", "8"]);
    assert_eq!(
        spans(&file),
        Some(2),
        "the keyframes at 6, 7 and 8 are cleared"
    );
    json(&["frame", "remove-frame", &file, "--at", "0"]);

    let before = std::fs::read(&file).expect("read");
    assert!(
        !run(&["frame", "insert-keyframe", &file, "--at", "0"])
            .status
            .success()
    );
    assert!(
        !run(&["frame", "remove-frame", &file, "--at", "500"])
            .status
            .success()
    );
    assert_eq!(std::fs::read(&file).expect("read"), before);
}

#[test]
fn export_frames_writes_a_numbered_animation_sequence() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    let frames = dir.path().join("out").to_string_lossy().into_owned();
    json(&["new", &file, "--width", "40", "--height", "10"]);
    let symbol = json(&[
        "add-symbol",
        &file,
        "Dot",
        "--rect",
        "0",
        "0",
        "4",
        "4",
        "--color",
        "FF0000",
    ])["symbol"]
        .as_str()
        .expect("id")
        .to_owned();
    json(&[
        "place",
        &file,
        &symbol,
        "--duration",
        "4",
        "--x",
        "0",
        "--y",
        "2",
        "--tween",
    ]);
    json(&[
        "place",
        &file,
        &symbol,
        "--start",
        "4",
        "--duration",
        "1",
        "--x",
        "32",
        "--y",
        "2",
    ]);

    let summary = json(&["export-frames", &file, &frames]);
    assert_eq!(
        (summary["frames"].as_u64(), summary["last"].as_u64()),
        (Some(5), Some(4))
    );
    for (frame, x) in [(0, 1), (2, 17), (4, 33)] {
        let image = read_png(&format!("{frames}/frame_{frame:05}.png"));
        assert_eq!(pixel(&image, x, 3), [255, 0, 0, 255], "frame {frame}");
        assert_eq!(
            pixel(&image, (x + 20) % 40, 3),
            [255, 255, 255, 255],
            "frame {frame} elsewhere"
        );
    }

    let range = json(&[
        "export-frames",
        &file,
        &frames,
        "--start",
        "1",
        "--end",
        "2",
    ]);
    assert_eq!(range["frames"], 2);
    assert!(
        !run(&[
            "export-frames",
            &file,
            &frames,
            "--start",
            "5",
            "--end",
            "2"
        ])
        .status
        .success()
    );
    assert!(
        !run(&["export-frames", &file, &frames, "--end", "999999"])
            .status
            .success()
    );
}

#[test]
fn rename_scene_trims_saves_and_refuses_bad_names_without_writing() {
    let dir = tempfile::tempdir().expect("dir");
    let p = path(dir.path());
    json(&["new", &p]);
    let named = json(&["rename-scene", &p, "  Opening  "]);
    assert_eq!(named["scene"], "Opening");
    let info = json(&["info", &p]);
    assert!(info.to_string().contains("Opening"), "{info}");

    let before = std::fs::read(&p).expect("read");
    for bad in ["", "   ", &"x".repeat(300)] {
        let out = run(&["rename-scene", &p, bad]);
        assert!(!out.status.success(), "{bad:?} must be refused");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("scene's name"),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    assert_eq!(
        std::fs::read(&p).expect("read"),
        before,
        "nothing was written"
    );
}

#[test]
fn frame_ranges_are_taken_out_and_reversed_and_what_cannot_be_is_refused_without_writing() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    let spans = |file: &str| json(&["info", file])["scenes"][0]["layers"][0]["spans"].as_u64();
    json(&["new", &file, "--width", "20", "--height", "20"]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "0",
        "0",
        "5",
        "5",
        "--duration",
        "10",
    ]);
    json(&["frame", "insert-keyframe", &file, "--at", "4"]);
    assert_eq!(spans(&file), Some(2));
    // Frames 0..=3 are all of the first keyframe: it goes, and the second moves to the start.
    json(&["frame", "remove-frames", &file, "--at", "0", "--to", "3"]);
    assert_eq!(spans(&file), Some(1));
    json(&["frame", "insert-keyframe", &file, "--at", "3"]);
    assert_eq!(spans(&file), Some(2));

    let before = std::fs::read(&file).expect("read");
    // A range that cuts a keyframe is refused, with its reason, and nothing is written.
    let cut = run(&["frame", "reverse-frames", &file, "--at", "1", "--to", "4"]);
    assert!(!cut.status.success());
    assert!(String::from_utf8_lossy(&cut.stderr).contains("whole keyframes"));
    // A missing end is refused naming the option, a range with nothing in it is refused.
    let open = run(&["frame", "reverse-frames", &file, "--at", "0"]);
    assert!(!open.status.success());
    assert!(String::from_utf8_lossy(&open.stderr).contains("--to"));
    let empty = run(&[
        "frame",
        "remove-frames",
        &file,
        "--at",
        "100",
        "--to",
        "120",
    ]);
    assert!(!empty.status.success());
    assert_eq!(
        std::fs::read(&file).expect("read"),
        before,
        "nothing was written"
    );

    // Whole keyframes (0..3 and 3..6) reverse, and the file changes.
    json(&["frame", "reverse-frames", &file, "--at", "0", "--to", "5"]);
    assert_ne!(std::fs::read(&file).expect("read"), before);
    assert_eq!(spans(&file), Some(2));
}

#[test]
fn a_layer_moves_above_any_other_or_to_the_bottom() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file, "--width", "10", "--height", "10"]);
    let add = |name: &str| {
        json(&["add-layer", &file, name])["layer"]
            .as_str()
            .expect("id")
            .to_owned()
    };
    let (b, c) = (add("B"), add("C"));
    let names = || {
        json(&["info", &file])["scenes"][0]["layers"]
            .as_array()
            .expect("layers")
            .iter()
            .map(|l| l["name"].as_str().expect("name").to_owned())
            .collect::<Vec<_>>()
    };
    let first = names()[0].clone();
    json(&["layer", "move", &file, "--layer", &c, "--before", &b]);
    assert_eq!(names(), [first.as_str(), "C", "B"]);
    json(&["layer", "move", &file, "--layer", &c]);
    assert_eq!(names(), [first.as_str(), "B", "C"], "to the bottom");

    let before = std::fs::read(&file).expect("read");
    assert!(
        !run(&["layer", "move", &file, "--layer", &c])
            .status
            .success(),
        "already there"
    );
    assert!(
        !run(&["layer", "move", &file, "--layer", &c, "--folder", &b])
            .status
            .success(),
        "a plain layer is no folder"
    );
    assert_eq!(std::fs::read(&file).expect("read"), before);
}

#[test]
fn move_keyframe_replaces_the_frames_it_lands_on_and_can_go_to_another_layer() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    let out = dir.path().join("f.png").to_string_lossy().into_owned();
    let spans =
        |layer: usize| json(&["info", &file])["scenes"][0]["layers"][layer]["spans"].as_u64();
    json(&["new", &file, "--width", "20", "--height", "20"]);
    json(&[
        "draw-rect",
        &file,
        "--rect",
        "0",
        "0",
        "5",
        "5",
        "--duration",
        "10",
    ]);
    json(&["frame", "insert-blank-keyframe", &file, "--at", "4"]);

    // The drawing (frames 0 to 3) dropped over the blank frames from 6.
    json(&["frame", "move-keyframe", &file, "--at", "1", "--to", "6"]);
    assert_eq!(spans(0), Some(2), "blank 4-5, then the drawing");
    json(&["export", &file, &out, "--frame", "8"]);
    assert_eq!(pixel(&read_png(&out), 2, 2), [0, 0, 0, 255]);
    json(&["export", &file, &out, "--frame", "2"]);
    assert_eq!(
        pixel(&read_png(&out), 2, 2),
        [255, 255, 255, 255],
        "left empty"
    );

    let second = json(&["add-layer", &file, "Second"])["layer"]
        .as_str()
        .expect("id")
        .to_owned();
    json(&[
        "frame",
        "move-keyframe",
        &file,
        "--at",
        "6",
        "--to",
        "0",
        "--onto",
        &second,
    ]);
    assert_eq!((spans(0), spans(1)), (Some(1), Some(1)));

    let before = std::fs::read(&file).expect("read");
    for refused in [
        vec!["frame", "move-keyframe", &file, "--at", "0"],
        vec!["frame", "move-keyframe", &file, "--at", "30", "--to", "2"],
    ] {
        assert!(!run(&refused).status.success(), "{refused:?}");
    }
    assert_eq!(std::fs::read(&file).expect("read"), before);
}

#[test]
fn set_stage_changes_the_frame_rate_of_an_existing_project() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file, "--width", "20", "--height", "20"]);
    let rate = || json(&["info", &file])["frame_rate"].clone();
    let out = json(&["set-stage", &file, "--fps", "12.5"]);
    assert_eq!(out["fps"], 12.5);
    assert_eq!(
        rate(),
        serde_json::json!({ "numerator": 25, "denominator": 2 })
    );
    json(&["set-stage", &file, "--fps", "30"]);
    assert_eq!(
        rate(),
        serde_json::json!({ "numerator": 30, "denominator": 1 })
    );

    let before = std::fs::read(&file).expect("read");
    for bad in ["0", "-5", "500", "nan"] {
        assert!(
            !run(&["set-stage", &file, "--fps", bad]).status.success(),
            "{bad}"
        );
    }
    assert_eq!(std::fs::read(&file).expect("read"), before);
}

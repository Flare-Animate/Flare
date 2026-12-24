//! `flare media`: the wiring of `flare_editor::media` to the command line. What an asset is and
//! where a clip goes are tested in the library; here the commands, the saved project and the
//! refusals.

use super::*;

fn write_png(path: &Path, width: u32, height: u32, level: u8) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("create"));
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().expect("header");
    writer
        .write_image_data(&vec![level; (width * height * 4) as usize])
        .expect("data");
}

#[test]
fn a_picture_is_imported_listed_placed_and_removed() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    let picture = dir.path().join("sky.png");
    write_png(&picture, 64, 32, 120);
    let out = json(&["media", "import", &file, &picture.to_string_lossy()]);
    assert_eq!(out["imported"]["kind"], "image");
    assert_eq!(out["imported"]["name"], "sky.png");
    assert_eq!(
        (
            out["imported"]["width"].as_u64(),
            out["imported"]["height"].as_u64()
        ),
        (Some(64), Some(32))
    );
    let listed = json(&["media", "list", &file]);
    assert_eq!(listed["media"].as_array().map(Vec::len), Some(1));

    let placed = json(&["media", "place", &file, "sky.png", "--frame", "2"]);
    assert_eq!(placed["start"], 2);
    assert_eq!(placed["frames"], 24, "at least a second");
    let doc = flare_storage::load(Path::new(&file)).expect("load");
    let layers = doc.scenes()[0].timeline().layers();
    let new = layers.last().expect("a new layer at the bottom");
    assert_eq!(new.name(), "sky.png");
    assert!(matches!(
        new.spans()[0].content(),
        flare_document::Content::Bitmap(_)
    ));

    let refused = run(&["media", "remove", &file, "sky.png"]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("still on the timeline"));
}

#[test]
fn unknown_files_assets_and_trims_are_refused_by_name() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    let notes = dir.path().join("notes.txt");
    std::fs::write(&notes, "hello").expect("write");
    let out = run(&["media", "import", &file, &notes.to_string_lossy()]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("not a picture, a video or a sound"));
    let out = run(&["media", "place", &file, "nothing"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("no picture, video or sound called"));
    let layer = flare_storage::load(Path::new(&file))
        .expect("load")
        .scenes()[0]
        .timeline()
        .layers()[0]
        .id()
        .as_uuid()
        .to_string();
    let out = run(&["media", "trim", &file, "--layer", &layer, "--start", "0"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("--to"));
    let out = run(&[
        "media", "trim", &file, "--layer", &layer, "--start", "40", "--to", "41",
    ]);
    assert!(!out.status.success(), "no keyframe there");
}

#[test]
fn a_sound_is_imported_placed_and_moved_along_and_off_its_layer() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    let wav = dir.path().join("beat.wav");
    let samples = vec![0_i16; 8000];
    std::fs::write(
        &wav,
        flare_audio::wav_pcm16(&samples, 8000, 1).expect("wav"),
    )
    .expect("wav");
    let out = json(&["media", "import", &file, &wav.to_string_lossy()]);
    assert_eq!(out["imported"]["kind"], "audio");
    assert_eq!(out["imported"]["name"], "beat");
    let placed = json(&["media", "place", &file, "beat", "--frame", "3"]);
    let layer = placed["layer"].as_str().expect("layer").to_owned();
    let moved = json(&[
        "media", "move", &file, "--layer", &layer, "--start", "3", "--to", "9",
    ]);
    assert_eq!(moved["layer"].as_str(), Some(layer.as_str()));
    let below = json(&[
        "media",
        "move",
        &file,
        "--layer",
        &layer,
        "--start",
        "9",
        "--to",
        "0",
        "--new-layer",
    ]);
    assert_ne!(below["layer"].as_str(), Some(layer.as_str()));
    let doc = flare_storage::load(Path::new(&file)).expect("load");
    let layers = doc.scenes()[0].timeline().layers();
    let last = layers.last().expect("the new layer");
    assert_eq!(last.cues()[0].start, 0);
    assert!(
        layers
            .iter()
            .find(|l| l.id().as_uuid().to_string() == layer)
            .expect("old")
            .cues()
            .is_empty()
    );
}

#[test]
fn a_picture_imported_with_a_frame_goes_straight_onto_the_timeline() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    let picture = dir.path().join("sky.png");
    write_png(&picture, 16, 16, 60);
    let shown = picture.to_string_lossy();
    let out = json(&["media", "import", &file, &shown, "--frame", "3"]);
    assert_eq!(out["imported"]["kind"], "image");
    assert_eq!(out["start"], 3);
    let doc = flare_storage::load(Path::new(&file)).expect("load");
    let layers = doc.scenes()[0].timeline().layers();
    let new = layers.last().expect("a new layer at the bottom");
    assert_eq!(
        new.id().as_uuid().to_string(),
        out["layer"].as_str().expect("id")
    );
    assert_eq!((new.name(), new.spans()[0].start()), ("sky.png", 3));

    // A layer without a frame is a mistake; one that is not there brings nothing in.
    let layer = layers[0].id().as_uuid().to_string();
    let out = run(&["media", "import", &file, &shown, "--layer", &layer]);
    assert!(!out.status.success());
    let other = dir.path().join("sea.png");
    write_png(&other, 16, 16, 200);
    let missing = flare_core::LayerId::new().as_uuid().to_string();
    let out = run(&[
        "media",
        "import",
        &file,
        &other.to_string_lossy(),
        "--frame",
        "0",
        "--layer",
        &missing,
    ]);
    assert!(!out.status.success());
    let listed = json(&["media", "list", &file]);
    assert_eq!(
        listed["media"].as_array().map(Vec::len),
        Some(1),
        "sea.png stays out"
    );
}

#[test]
fn a_shared_picture_can_be_updated_and_reopened() {
    let dir = tempfile::tempdir().expect("dir");
    let file = path(dir.path());
    json(&["new", &file]);
    for (name, level) in [("old.png", 100), ("new.png", 200)] {
        let picture = dir.path().join(name);
        write_png(&picture, 8, 8, level);
        json(&["media", "import", &file, &picture.to_string_lossy()]);
    }
    json(&["media", "replace-image", &file, "old.png", "new.png"]);
    let doc = flare_storage::load(Path::new(&file)).expect("load");
    assert_eq!(doc.bitmaps()[0].pixels()[0], 200);
    assert!(
        !run(&["media", "replace-image", &file, "old.png", "old.png"])
            .status
            .success()
    );
}

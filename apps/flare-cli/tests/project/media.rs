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
    assert!(String::from_utf8_lossy(&out.stderr).contains("not a picture or a video"));
    let out = run(&["media", "place", &file, "nothing"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("no picture or video called"));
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

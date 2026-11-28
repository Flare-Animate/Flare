use super::*;

fn with_video() -> Document {
    let rate = FrameRate::new(12, 1).expect("rate");
    let source = flare_document::VideoSource::new("walk.mp4", rate).expect("source");
    let video = Symbol::new(SymbolId::new(), "walk", Timeline::default()).with_video(Some(source));
    let plain = Symbol::new(SymbolId::new(), "ball", Timeline::default());
    let layer = Layer::new(LayerId::new(), "L", vec![]).expect("layer");
    let scene = Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]));
    Document::new(
        DocumentId::new(),
        FrameRate::new(24, 1).expect("rate"),
        vec![scene],
        vec![video, plain],
    )
    .expect("document")
}

#[test]
fn a_videos_mark_survives_saving_and_opening() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("video.flare");
    let document = with_video();
    save(&document, &path).expect("save");
    let back = load(&path).expect("load");
    assert_eq!(back, document);
    let source = back.symbols()[0].video().expect("still a video");
    assert_eq!(source.file(), "walk.mp4");
    assert_eq!(source.rate(), FrameRate::new(12, 1).expect("rate"));
    assert!(back.symbols()[1].video().is_none());
}

#[test]
fn a_damaged_mark_is_refused_and_a_missing_one_is_a_plain_symbol() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("bad.flare");
    save(&with_video(), &path).expect("save");
    edit_values(&path, &["symbol"], |v| {
        if let Some(video) = v.get_mut("video").and_then(|v| v.as_object_mut()) {
            video.insert("file".to_owned(), serde_json::json!(""));
        }
    });
    assert!(matches!(load(&path), Err(StorageError::Corrupt(_))));
    save(&with_video(), &path).expect("save");
    edit_values(&path, &["symbol"], |v| strip_key(v, "video"));
    let back = load(&path).expect("load");
    assert!(back.symbols().iter().all(|s| s.video().is_none()));
}

#[test]
fn a_videos_sound_is_kept_and_a_missing_one_refused() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("sound.flare");
    let id = flare_core::SoundId::new();
    let sound = flare_document::Sound::new(id, "walk", vec![0, 1, 2, 254, 255], 44_100, 2, 3)
        .expect("sound");
    let plain = with_video();
    let symbols: Vec<Symbol> = plain
        .symbols()
        .iter()
        .map(|s| match s.video() {
            Some(mark) => s
                .clone()
                .with_video(Some(mark.clone().with_sound(Some(id)))),
            None => s.clone(),
        })
        .collect();
    let document = Document::new(
        DocumentId::new(),
        plain.frame_rate(),
        plain.scenes().to_vec(),
        symbols,
    )
    .expect("document")
    .with_sounds(vec![sound])
    .expect("sounds");
    save(&document, &path).expect("save");
    let back = load(&path).expect("load");
    assert_eq!(back, document);
    assert_eq!(back.symbols()[0].video().and_then(|v| v.sound()), Some(id));
    // A mark naming a sound the file does not hold is a damaged file.
    edit_values(&path, &["symbol"], |v| {
        if let Some(video) = v.get_mut("video").and_then(|v| v.as_object_mut()) {
            video.insert(
                "sound".to_owned(),
                serde_json::json!(flare_core::SoundId::new().as_uuid().to_string()),
            );
        }
    });
    assert!(load(&path).is_err());
}

#![allow(clippy::expect_used)]

use std::num::NonZeroU32;

use flare_core::{
    BitmapId, DocumentId, FrameRate, InstanceId, LayerId, Rgba8, SceneId, ShapeId, SymbolId,
    Transform2D,
};
use flare_document::{
    Bitmap, BitmapInstance, Content, Document, FrameSpan, Layer, PlayMode, Scene, Shape, Stage,
    Symbol, Timeline, VideoSource,
};
use flare_history::EditorSession;

use super::*;

pub(crate) struct Fixture {
    pub session: EditorSession,
    pub scene: SceneId,
    pub layer: LayerId,
    pub video: SymbolId,
    pub image: BitmapId,
}

fn picture(level: u8, w: u32, h: u32) -> Bitmap {
    let rgba = vec![level; (w * h * 4) as usize];
    Bitmap::new(BitmapId::new(), format!("p{level}"), w, h, rgba).expect("bitmap")
}

pub(crate) fn drawn(start: u32, duration: u32) -> FrameSpan {
    let shape = Shape::rect(ShapeId::new(), 0.0, 0.0, 5.0, 5.0, Rgba8::WHITE).expect("rect");
    FrameSpan::new(
        start,
        NonZeroU32::new(duration).expect("nonzero"),
        Content::Shape(shape),
    )
}

/// A 200x100 stage at 24 fps, one layer drawn on frames 0 to 9, a video of three 40x10
/// pictures (the first held two frames) and a 50x50 photo.
pub(crate) fn fixture() -> Fixture {
    let frames: Vec<Bitmap> = (1..=2).map(|n| picture(n * 10, 40, 10)).collect();
    let photo = picture(99, 50, 50);
    let shown = |start, length, b: &Bitmap| {
        FrameSpan::new(
            start,
            NonZeroU32::new(length).expect("nonzero"),
            Content::Bitmap(BitmapInstance::new(
                InstanceId::new(),
                b.id(),
                Transform2D::IDENTITY,
            )),
        )
    };
    let pictures = Layer::new(
        LayerId::new(),
        "walk",
        vec![shown(0, 2, &frames[0]), shown(2, 1, &frames[1])],
    )
    .expect("layer");
    let rate = FrameRate::new(24, 1).expect("rate");
    let video = Symbol::new(SymbolId::new(), "walk", Timeline::new(vec![pictures]))
        .with_video(Some(VideoSource::new("walk.mp4", rate).expect("source")));
    let plain = Symbol::new(SymbolId::new(), "ball", Timeline::default());
    let layer = LayerId::new();
    let scene = SceneId::new();
    let drawing = Layer::new(layer, "Layer 1", vec![drawn(0, 10)]).expect("layer");
    let (video_id, image) = (video.id(), photo.id());
    let document = Document::new(
        DocumentId::new(),
        rate,
        vec![Scene::new(scene, "S", Timeline::new(vec![drawing]))],
        vec![video, plain],
    )
    .expect("document")
    .with_stage(Stage::new(200, 100, Rgba8::WHITE).expect("stage"))
    .with_bitmaps(frames.into_iter().chain([photo]).collect())
    .expect("bitmaps");
    Fixture {
        session: EditorSession::new(document),
        scene,
        layer,
        video: video_id,
        image,
    }
}

pub(crate) fn layers(f: &Fixture) -> Vec<Layer> {
    f.session.document().scenes()[0]
        .timeline()
        .layers()
        .to_vec()
}

#[test]
fn the_library_lists_videos_and_the_images_no_video_shows() {
    let f = fixture();
    let all = assets(f.session.document());
    let ids: Vec<AssetId> = all.iter().map(|a| a.id).collect();
    assert_eq!(ids, vec![AssetId::Video(f.video), AssetId::Image(f.image)]);
    let video = &all[0];
    assert_eq!(
        (video.name.as_str(), video.size, video.frames),
        ("walk", (40, 10), 3)
    );
    assert_eq!(video.file.as_deref(), Some("walk.mp4"));
    assert_eq!(video.bytes, 2 * 40 * 10 * 4, "each picture once");
    let image = &all[1];
    assert_eq!(
        (image.size, image.frames, image.file.clone()),
        ((50, 50), 1, None)
    );
    assert_eq!(
        find(f.session.document(), "WALK").map(|a| a.id),
        Some(AssetId::Video(f.video))
    );
    assert_eq!(
        find(f.session.document(), &f.image.as_uuid().to_string()).map(|a| a.id),
        Some(AssetId::Image(f.image))
    );
    assert!(
        find(f.session.document(), "ball").is_none(),
        "a plain symbol is not media"
    );
}

#[test]
fn a_video_dropped_below_the_layers_plays_once_on_a_see_through_layer_of_its_own() {
    let mut f = fixture();
    let placed = place(
        f.session.document(),
        f.scene,
        AssetId::Video(f.video),
        Track::NewLayer,
        4,
    )
    .expect("placed");
    assert_eq!((placed.start, placed.frames), (4, 3));
    f.session.apply(placed.commands).expect("applies");
    let all = layers(&f);
    assert_eq!(all.len(), 2);
    let new = all.last().expect("at the bottom");
    assert_eq!((new.id(), new.name()), (placed.layer, "walk"));
    assert_eq!(new.view_opacity(), 100, "footage is shown whole");
    let [span] = new.spans() else {
        panic!("one clip")
    };
    assert_eq!((span.start(), span.duration().get()), (4, 3));
    let Content::Instance(instance) = span.content() else {
        panic!("an instance of the video")
    };
    assert_eq!(instance.symbol(), f.video);
    assert_eq!(instance.playback().mode, PlayMode::PlayOnce);
    // 40x10 fitted to 200x100: five times as large, 25 down.
    let m = instance.transform().as_affine();
    assert!((m.matrix2.x_axis.x - 5.0).abs() < 1e-9);
    assert!((m.translation.y - 25.0).abs() < 1e-9);
    assert!(f.session.undo(), "one undo step");
    assert_eq!(layers(&f).len(), 1);
}

#[test]
fn a_clip_dropped_on_a_layer_replaces_the_frames_it_covers() {
    let mut f = fixture();
    let placed = place(
        f.session.document(),
        f.scene,
        AssetId::Video(f.video),
        Track::Layer(f.layer),
        3,
    )
    .expect("placed");
    assert_eq!(placed.layer, f.layer);
    f.session.apply(placed.commands).expect("applies");
    let spans: Vec<(u32, u32, bool)> = layers(&f)[0]
        .spans()
        .iter()
        .map(|s| {
            let video = matches!(s.content(), Content::Instance(_));
            (s.start(), s.duration().get(), video)
        })
        .collect();
    assert_eq!(
        spans,
        vec![(0, 3, false), (3, 3, true), (6, 4, false)],
        "the drawing is cut either side of the clip"
    );
}

#[test]
fn a_picture_lasts_to_the_end_of_the_scene_and_at_least_a_second() {
    let mut f = fixture();
    let placed = place(
        f.session.document(),
        f.scene,
        AssetId::Image(f.image),
        Track::NewLayer,
        2,
    )
    .expect("placed");
    assert_eq!(
        placed.frames, 24,
        "the scene's 8 frames left are less than a second"
    );
    f.session.apply(placed.commands).expect("applies");
    let new = layers(&f).pop().expect("layer");
    assert_eq!(new.view_opacity(), 100, "a picture is drawn whole");
    assert!(matches!(new.spans()[0].content(), Content::Bitmap(b) if b.bitmap() == f.image));
}

#[test]
fn locked_and_unsuitable_layers_and_missing_things_are_refused() {
    let mut f = fixture();
    let document = f.session.document();
    let video = AssetId::Video(f.video);
    let refused = |track, id| place(document, f.scene, id, track, 0).map(|_| ());
    assert_eq!(
        refused(Track::Layer(LayerId::new()), video),
        Err(MediaRefusal::NoSuchLayer)
    );
    assert_eq!(
        refused(Track::NewLayer, AssetId::Image(BitmapId::new())),
        Err(MediaRefusal::NoSuchAsset)
    );
    let frame = document.bitmaps()[0].id();
    assert_eq!(
        refused(Track::NewLayer, AssetId::Image(frame)),
        Err(MediaRefusal::NoSuchAsset),
        "a video's own picture is not an image of the library"
    );
    assert_eq!(
        place(document, SceneId::new(), video, Track::NewLayer, 0).map(|_| ()),
        Err(MediaRefusal::NoSuchScene)
    );
    assert_eq!(
        place(document, f.scene, video, Track::NewLayer, u32::MAX - 1).map(|_| ()),
        Err(MediaRefusal::TooLong)
    );
    let lock = flare_commands::Command::UpdateLayer {
        scene: f.scene,
        layer: f.layer,
        change: flare_commands::LayerChange::Locked(true),
    };
    f.session.apply(vec![lock]).expect("locks");
    assert_eq!(
        place(
            f.session.document(),
            f.scene,
            video,
            Track::Layer(f.layer),
            0
        )
        .map(|_| ()),
        Err(MediaRefusal::Locked)
    );
}

#[test]
fn an_image_is_added_once_and_only_while_there_is_room() {
    let mut f = fixture();
    let rgba = vec![7; 8 * 8 * 4];
    let (commands, id) = add_image(
        f.session.document(),
        " dot.png ",
        (8, 8),
        rgba.clone(),
        None,
    )
    .expect("added");
    f.session.apply(commands).expect("applies");
    let added = f.session.document().bitmap(id).expect("in the library");
    assert_eq!(added.name(), "dot.png");
    let (again, same) =
        add_image(f.session.document(), "copy.png", (8, 8), rgba, None).expect("found");
    assert!(again.is_empty(), "the same picture is not added twice");
    assert_eq!(same, id);
    assert!(matches!(
        add_image(f.session.document(), "bad", (8, 8), vec![0; 3], None),
        Err(MediaRefusal::Build(_))
    ));
}

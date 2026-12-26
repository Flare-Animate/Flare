//! The Library's Media section: pictures brought in, placed on the timeline, dragged there out
//! of the Library and trimmed like a video editor's clips.

use egui::{PointerButton, RawInput};
use flare_editor::media::{self, AssetId, Track};

use super::*;
use crate::workspace::panels::library_media::MediaDrag;
use crate::workspace::symbols::LibrarySection;

fn png(width: u32, height: u32, level: u8) -> Vec<u8> {
    let rgba = vec![level; (width * height * 4) as usize];
    flare_runtime::rgba_png(width, height, &rgba).expect("png")
}

/// A workspace with a 40x20 picture called `photo.png` in its Library, and the picture.
fn with_picture() -> (Workspace, AssetId) {
    let mut ws = workspace();
    ws.import_image_bytes("photo.png", png(40, 20, 90), false);
    let asset = ws.library.selected_media.expect("chosen in the Library");
    (ws, asset)
}

fn spans(ws: &Workspace, layer: usize) -> Vec<(u32, u32)> {
    ws.document().scenes()[0].timeline().layers()[layer]
        .spans()
        .iter()
        .map(|s| (s.start(), s.duration().get()))
        .collect()
}

#[test]
fn a_picture_imported_to_the_library_is_listed_under_media_and_changes_no_layer() {
    let (ws, asset) = with_picture();
    assert!(matches!(asset, AssetId::Image(_)));
    let listed = media::assets(ws.document());
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].name.as_str(), listed[0].size),
        ("photo.png", (40, 20))
    );
    assert_eq!(layer_count(&ws), 1, "nothing placed yet");
    assert!(ws.status().is_some_and(|s| s.contains("photo.png")));
}

#[test]
fn import_to_library_takes_pictures_and_refuses_a_video_in_the_browser_by_name() {
    let mut ws = workspace();
    ws.perform(MenuAction::ImportToLibrary);
    assert_eq!(ws.take_dialog(), Some(DialogRequest::ImportToLibrary));
    for ending in ["png", "jpg", "mp4", "mov", "swf", "fla"] {
        assert!(
            crate::IMPORT_INTO_EXTENSIONS.contains(&ending),
            "{ending} is offered"
        );
    }
    ws.import_file_bytes("walk.mp4", vec![0; 16], false);
    assert!(ws.status().is_some_and(|s| s.contains("ffmpeg")));
    assert!(media::assets(ws.document()).is_empty());
    ws.import_file_bytes("bad.png", vec![1, 2, 3], false);
    assert!(
        ws.status().is_some_and(|s| s.contains("bad.png")),
        "a broken picture says so"
    );
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("sky.png");
    std::fs::write(&path, png(8, 8, 200)).expect("write");
    ws.import_file(&path, true);
    assert_eq!(media::assets(ws.document()).len(), 1);
    assert_eq!(layer_count(&ws), 2, "Import to Stage also places it");
}

#[test]
fn import_image_puts_a_picture_on_a_new_layer_at_the_playhead_as_one_undo_step() {
    let mut ws = workspace();
    assert!(ws.is_enabled(MenuAction::ImportImage));
    ws.perform(MenuAction::ImportImage);
    assert_eq!(ws.take_dialog(), Some(DialogRequest::ImportImage));
    for ending in ["png", "jpg", "jpeg", "gif", "webp"] {
        assert!(
            crate::PICTURE_EXTENSIONS.contains(&ending),
            "{ending} is offered"
        );
    }
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("sky.png");
    std::fs::write(&path, png(8, 8, 120)).expect("write");
    ws.frame = 4;
    ws.import_file(&path, true);
    assert_eq!(media::assets(ws.document()).len(), 1, "in the Library");
    assert_eq!(layer_count(&ws), 2, "on a new layer");
    assert_eq!(spans(&ws, 1)[0].0, 4, "from the playhead");
    assert_eq!(
        ws.active_layer_id(),
        Some(ws.document().scenes()[0].timeline().layers()[1].id())
    );
    ws.undo();
    assert_eq!(layer_count(&ws), 1, "one undo takes the layer back");
    assert!(
        media::assets(ws.document()).is_empty(),
        "and the picture with it"
    );

    let mut inside = workspace();
    let picture = png(4, 4, 9);
    inside.import_file_bytes("dot.png", picture, true);
    assert_eq!(
        layer_count(&inside),
        2,
        "a browser's picked picture is placed the same way"
    );
}

#[test]
fn a_picture_dropped_on_the_window_goes_into_the_library() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("dropped.png");
    std::fs::write(&path, png(8, 8, 30)).expect("write");
    let mut ws = workspace();
    let ctx = egui::Context::default();
    let mut raw = input(0.0, vec![]);
    raw.dropped_files = vec![std::sync::Arc::new(DroppedPath(path))];
    pass(&mut ws, &ctx, raw);
    assert_eq!(media::assets(ws.document())[0].name, "dropped.png");
    assert_eq!(ws.path(), None, "the document stays open");
}

#[derive(Debug)]
struct DroppedPath(PathBuf);

impl egui::DroppedFile for DroppedPath {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

#[test]
fn placing_puts_the_clip_on_the_active_layer_or_a_new_one_as_one_undo_step() {
    let (mut ws, asset) = with_picture();
    ws.frame = 5;
    ws.place_media(asset, Track::NewLayer, ws.frame);
    assert_eq!(layer_count(&ws), 2);
    assert_eq!(
        spans(&ws, 1),
        vec![(5, 24)],
        "a picture lasts at least a second"
    );
    let placed = ws.document().scenes()[0].timeline().layers()[1].id();
    assert_eq!(
        ws.active_layer_id(),
        Some(placed),
        "its layer is the active one"
    );
    assert!(ws.session.undo());
    assert_eq!(layer_count(&ws), 1);
    let first = ws.document().scenes()[0].timeline().layers()[0].id();
    ws.select_layer(first);
    assert_eq!(ws.media_track(), Track::Layer(first));
    ws.toggle_layer_locked(first);
    assert_eq!(
        ws.media_track(),
        Track::NewLayer,
        "a locked layer takes nothing"
    );
}

/// One pass with the pointer at `at`, let go when `release`.
fn pointer_pass(ws: &mut Workspace, ctx: &egui::Context, time: f64, at: Pos2, release: bool) {
    let mut events = vec![Event::PointerMoved(at)];
    if release {
        events.push(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        });
    }
    let raw: RawInput = input(time, events);
    pass(ws, ctx, raw);
}

#[test]
fn a_picture_dragged_from_the_library_lands_where_it_is_let_go_on_the_timeline() {
    let (mut ws, asset) = with_picture();
    let ctx = egui::Context::default();
    run(&mut ws, &ctx, 0.0);
    let layout = ws.timeline_layout.expect("the timeline is drawn");
    // Over the first layer's row, at frame 3.
    let on_row = Pos2::new(layout.frame_x(3.5), layout.row_top(0) + timeline::ROW / 2.0);
    egui::DragAndDrop::set_payload(&ctx, MediaDrag(asset));
    pointer_pass(&mut ws, &ctx, 0.1, on_row, false);
    assert_eq!(layer_count(&ws), 1, "held, not yet placed");
    pointer_pass(&mut ws, &ctx, 0.2, on_row, true);
    let layer = &ws.document().scenes()[0].timeline().layers()[0];
    let clip = layer.span_at(3).expect("a keyframe at 3");
    assert_eq!(clip.start(), 3);
    assert!(
        matches!(clip.content(), Content::Bitmap(_)),
        "the picture, cutting the blank keyframe"
    );

    // Let go on the empty row under the layers: a new layer.
    let layout = ws.timeline_layout.expect("drawn");
    let below = Pos2::new(layout.frame_x(0.5), layout.row_top(1) + timeline::ROW / 2.0);
    egui::DragAndDrop::set_payload(&ctx, MediaDrag(asset));
    pointer_pass(&mut ws, &ctx, 0.3, below, true);
    assert_eq!(layer_count(&ws), 2);
    assert_eq!(spans(&ws, 1)[0].0, 0);
}

#[test]
fn a_clip_is_drawn_named_and_its_left_edge_trims_its_start() {
    let (mut ws, asset) = with_picture();
    ws.place_media(asset, Track::NewLayer, 4);
    let layer = ws.document().scenes()[0].timeline().layers()[1].id();
    assert!(
        ws.begin_span_drag(layer, 4.1, 0.3),
        "grabbed by its left edge"
    );
    ws.update_span_drag(6, None);
    assert_eq!(
        ws.span_drag_preview(),
        Some((layer, 6, 22)),
        "the end stays"
    );
    ws.end_span_drag();
    assert_eq!(spans(&ws, 1), vec![(6, 22)]);
    // The body still moves it.
    assert!(ws.begin_span_drag(layer, 12.5, 0.3));
    ws.update_span_drag(14, None);
    ws.end_span_drag();
    assert_eq!(spans(&ws, 1), vec![(8, 22)]);
    // A drawing's first frame is where it is moved, not trimmed.
    let first = ws.document().scenes()[0].timeline().layers()[0].id();
    ws.select_frames(first, 0, 0);
    assert!(ws.begin_span_drag(first, 0.1, 0.3));
    ws.update_span_drag(2, None);
    assert_eq!(ws.span_drag_preview(), Some((first, 2, 24)));
}

#[test]
fn the_media_section_lists_what_is_there_and_a_used_asset_is_not_deleted() {
    let (mut ws, asset) = with_picture();
    ws.library.section = LibrarySection::Media;
    let ctx = egui::Context::default();
    ws.show_pane(Pane::Library);
    run(&mut ws, &ctx, 0.0);
    ws.place_media(asset, Track::NewLayer, 0);
    ws.delete_media(asset);
    assert_eq!(
        media::assets(ws.document()).len(),
        1,
        "it is on the timeline"
    );
    assert!(ws.status().is_some_and(|s| s.contains("photo.png")));
    assert!(ws.session.undo());
    ws.delete_media(asset);
    assert!(media::assets(ws.document()).is_empty());
    assert_eq!(ws.library.selected_media, None);
    run(&mut ws, &ctx, 0.1);
}

#[test]
fn updating_a_shared_image_preserves_placements_and_undo_restores_its_pixels() {
    let (mut ws, asset) = with_picture();
    ws.place_media(asset, Track::NewLayer, 0);
    ws.place_media(asset, Track::NewLayer, 2);
    ws.import_image_bytes("revision.png", png(40, 20, 200), false);
    let source = ws.library.selected_media.expect("revision");
    let before = ws.document().clone();
    ws.replace_library_image(asset, source);
    let AssetId::Image(id) = asset else {
        panic!("image")
    };
    assert_eq!(ws.document().bitmap(id).expect("same id").pixels()[0], 200);
    assert_eq!(ws.document().scenes(), before.scenes());
    ws.session.undo();
    assert_eq!(ws.document(), &before);
    ws.import_image_bytes("wrong.png", png(20, 20, 155), false);
    let wrong = ws.library.selected_media.expect("wrong dimensions");
    let before = ws.document().clone();
    ws.replace_library_image(asset, wrong);
    assert_eq!(ws.document(), &before);
    assert!(ws.status().is_some_and(|s| s.contains("dimensions")));
}

//! The onion cache: what it keeps, what it draws, and that its pictures are the uncached ones.
#![allow(clippy::expect_used)]

use std::num::NonZeroU32;
use std::sync::Arc;

use flare_core::{DocumentId, FrameRate, LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{Content, Document, FrameSpan, Layer, Scene, Shape, Timeline};
use flare_eval::Frame;

use crate::{Image, OnionCache, Viewport, render_onion_viewport, render_onion_viewport_cached};

const W: u32 = 40;
const H: u32 = 20;
const RED: Rgba8 = Rgba8::opaque(255, 0, 0);
const GREEN: Rgba8 = Rgba8::opaque(0, 200, 0);
const BLUE: Rgba8 = Rgba8::opaque(0, 0, 255);
const PALE: Rgba8 = Rgba8::opaque(250, 250, 90);
const TINT: Rgba8 = Rgba8::opaque(40, 110, 255);
/// Bytes of one picture at the test size.
const PICTURE: usize = (W * H * 4) as usize;

/// A document whose frame `f` draws one square of `colors[f]` at x = 10 * f. The squares keep
/// `ids`, so an edit that recolors a square leaves its id, as an edit to a shape does.
fn strip(colors: &[Rgba8], ids: &[ShapeId]) -> (Arc<Document>, SceneId) {
    let layers = colors
        .iter()
        .zip(ids)
        .enumerate()
        .map(|(f, (color, id))| {
            let square =
                Shape::rect(*id, 10.0 * f as f64, 0.0, 10.0, 10.0, *color).expect("square");
            let span = FrameSpan::new(f as u32, NonZeroU32::MIN, Content::Shape(square));
            Layer::new(LayerId::new(), format!("L{f}"), vec![span]).expect("layer")
        })
        .collect();
    let scene_id = SceneId::new();
    let scene = Scene::new(scene_id, "S", Timeline::new(layers));
    let rate = FrameRate::new(24, 1).expect("rate");
    let doc = Document::new(DocumentId::new(), rate, vec![scene], vec![]).expect("document");
    (Arc::new(doc), scene_id)
}

fn ids(count: usize) -> Vec<ShapeId> {
    (0..count).map(|_| ShapeId::new()).collect()
}

fn frames_of(doc: &Arc<Document>, scene: SceneId, count: u32) -> Vec<Frame<'_>> {
    (0..count)
        .map(|f| flare_eval::evaluate_frame(doc, scene, f).expect("frame"))
        .collect()
}

/// The ghosts as (frame index, opacity, tint) over `frames`, shown with frame `current`.
type Ghosts = Vec<(usize, f32, Option<Rgba8>)>;

fn list<'a, 'f>(
    frames: &'a [Frame<'f>],
    ghosts: &Ghosts,
) -> Vec<(&'a Frame<'f>, f32, Option<Rgba8>)> {
    ghosts
        .iter()
        .map(|(f, opacity, tint)| (&frames[*f], *opacity, *tint))
        .collect()
}

fn cached(
    cache: &mut OnionCache,
    doc: &Arc<Document>,
    frames: &[Frame<'_>],
    ghosts: &Ghosts,
    current: usize,
    view: &Viewport,
) -> Image {
    render_onion_viewport_cached(
        cache,
        doc,
        &list(frames, ghosts),
        &frames[current],
        view,
        [W, H],
        Rgba8::WHITE,
    )
    .expect("cached")
}

fn uncached(frames: &[Frame<'_>], ghosts: &Ghosts, current: usize, view: &Viewport) -> Image {
    render_onion_viewport(
        &list(frames, ghosts),
        &frames[current],
        view,
        W,
        H,
        Rgba8::WHITE,
    )
    .expect("uncached")
}

fn full() -> Viewport {
    Viewport::full(W, H)
}

#[test]
fn a_repeated_picture_is_taken_from_the_cache_and_is_the_uncached_one() {
    let (doc, scene) = strip(&[RED, GREEN, BLUE, PALE], &ids(4));
    let frames = frames_of(&doc, scene, 4);
    let ghosts = vec![(0, 0.3, None), (1, 0.5, Some(TINT))];
    let mut cache = OnionCache::default();
    let first = cached(&mut cache, &doc, &frames, &ghosts, 2, &full());
    assert_eq!(
        cache.stats().misses,
        2,
        "both ghosts are drawn the first time"
    );
    assert_eq!(cache.stats().hits, 0);
    let second = cached(&mut cache, &doc, &frames, &ghosts, 2, &full());
    assert_eq!(cache.stats().hits, 2, "both are taken the second time");
    assert_eq!(cache.stats().misses, 2, "none is drawn again");
    assert_eq!(
        first.rgba(),
        second.rgba(),
        "a taken picture is the same picture"
    );
    assert_eq!(
        second.rgba(),
        uncached(&frames, &ghosts, 2, &full()).rgba(),
        "and the same as drawing every ghost"
    );
    assert_eq!(cache.stats().kept, 2);
    assert_eq!(cache.stats().bytes, 2 * PICTURE);
}

#[test]
fn stepping_one_frame_draws_only_the_new_ghost() {
    let (doc, scene) = strip(&[RED, GREEN, BLUE, PALE], &ids(4));
    let frames = frames_of(&doc, scene, 4);
    let mut cache = OnionCache::default();
    let before = vec![(0, 0.3, None), (1, 0.3, None)];
    cached(&mut cache, &doc, &frames, &before, 3, &full());
    // One step on: frame 1 is still in the range, frame 2 has come into it.
    let after = vec![(1, 0.3, None), (2, 0.3, None)];
    let stepped = cached(&mut cache, &doc, &frames, &after, 3, &full());
    assert_eq!(cache.stats().misses, 3, "only frame 2 is drawn");
    assert_eq!(cache.stats().hits, 1, "frame 1 is taken");
    assert_eq!(
        stepped.rgba(),
        uncached(&frames, &after, 3, &full()).rgba(),
        "the stepped picture is the uncached one"
    );
}

#[test]
fn an_edit_draws_every_ghost_again() {
    let ids = ids(4);
    let (doc, scene) = strip(&[RED, GREEN, BLUE, PALE], &ids);
    let frames = frames_of(&doc, scene, 4);
    let ghosts = vec![(0, 0.3, None), (1, 0.3, None)];
    let mut cache = OnionCache::default();
    let before = cached(&mut cache, &doc, &frames, &ghosts, 2, &full());

    // The green square of frame 1 is recolored; the shape keeps its id.
    let (edited, edited_scene) = strip(&[RED, BLUE, BLUE, PALE], &ids);
    let edited_frames = frames_of(&edited, edited_scene, 4);
    let after = cached(&mut cache, &edited, &edited_frames, &ghosts, 2, &full());

    assert_eq!(
        cache.stats().misses,
        4,
        "both ghosts of the edit are drawn again"
    );
    assert_eq!(
        cache.stats().hits,
        0,
        "no ghost of the old document is taken"
    );
    assert_eq!(
        after.rgba(),
        uncached(&edited_frames, &ghosts, 2, &full()).rgba(),
        "the picture shows the edit"
    );
    assert_ne!(
        before.rgba(),
        after.rgba(),
        "and it is not the picture from before"
    );
}

#[test]
fn an_edit_lets_the_document_it_replaced_go() {
    let ids = ids(3);
    let (doc, scene) = strip(&[RED, GREEN, BLUE], &ids);
    let frames = frames_of(&doc, scene, 3);
    let ghosts = vec![(0, 0.3, None)];
    let mut cache = OnionCache::default();
    cached(&mut cache, &doc, &frames, &ghosts, 1, &full());
    drop(frames);
    assert_eq!(
        Arc::strong_count(&doc),
        2,
        "the cache holds the document it drew from"
    );

    let (edited, edited_scene) = strip(&[PALE, GREEN, BLUE], &ids);
    let edited_frames = frames_of(&edited, edited_scene, 3);
    cached(&mut cache, &edited, &edited_frames, &ghosts, 1, &full());
    assert_eq!(
        Arc::strong_count(&doc),
        1,
        "the old document is let go with its ghosts"
    );
    assert_eq!(
        cache.stats().kept,
        1,
        "only the ghosts of the new document are kept"
    );
}

#[test]
fn a_new_view_tint_or_opacity_is_a_new_picture() {
    let (doc, scene) = strip(&[RED, GREEN, BLUE, PALE], &ids(4));
    let frames = frames_of(&doc, scene, 4);
    let base: Ghosts = vec![(0, 0.3, None)];
    let mut cache = OnionCache::default();
    cached(&mut cache, &doc, &frames, &base, 2, &full());
    let moved = Viewport { x: 1.0, ..full() };
    let zoomed = Viewport {
        width: f64::from(W) / 2.0,
        height: f64::from(H) / 2.0,
        ..full()
    };
    let variants: [(&str, Ghosts, Viewport); 4] = [
        ("view moved", base.clone(), moved),
        ("view zoomed", base.clone(), zoomed),
        ("tinted", vec![(0, 0.3, Some(TINT))], full()),
        ("more opaque", vec![(0, 0.6, None)], full()),
    ];
    for (name, ghosts, view) in variants {
        let before = cache.stats().misses;
        let picture = cached(&mut cache, &doc, &frames, &ghosts, 2, &view);
        assert_eq!(
            cache.stats().misses,
            before + 1,
            "{name} draws the ghost again"
        );
        assert_eq!(
            picture.rgba(),
            uncached(&frames, &ghosts, 2, &view).rgba(),
            "{name} is the uncached picture"
        );
    }
    // The original view and ghost are still kept, so going back takes them.
    let hits = cache.stats().hits;
    cached(&mut cache, &doc, &frames, &base, 2, &full());
    assert_eq!(
        cache.stats().hits,
        hits + 1,
        "the first picture is still kept"
    );
}

#[test]
fn the_entry_limit_drops_the_least_recently_used_ghost() {
    let (doc, scene) = strip(&[RED, GREEN, BLUE, PALE], &ids(4));
    let frames = frames_of(&doc, scene, 4);
    let mut cache = OnionCache::with_limits(2, usize::MAX);
    let all = vec![
        (0, 0.3, None),
        (1, 0.3, None),
        (2, 0.3, None),
        (3, 0.3, None),
    ];
    cached(&mut cache, &doc, &frames, &all, 0, &full());
    assert_eq!(cache.stats().kept, 2, "only two ghosts are kept");
    assert_eq!(cache.stats().misses, 4);
    // Frames 2 and 3 were the last used, so 0 was dropped and is drawn again.
    let again = cached(&mut cache, &doc, &frames, &vec![(0, 0.3, None)], 0, &full());
    assert_eq!(cache.stats().misses, 5, "the dropped ghost is drawn again");
    assert_eq!(
        again.rgba(),
        uncached(&frames, &vec![(0, 0.3, None)], 0, &full()).rgba()
    );
    assert_eq!(cache.stats().kept, 2);
}

#[test]
fn the_byte_limit_holds_however_many_ghosts_come_in() {
    let (doc, scene) = strip(&[RED, GREEN, BLUE, PALE], &ids(4));
    let frames = frames_of(&doc, scene, 4);
    let mut cache = OnionCache::with_limits(usize::MAX, 2 * PICTURE);
    let all = vec![
        (0, 0.3, None),
        (1, 0.3, None),
        (2, 0.3, None),
        (3, 0.3, None),
    ];
    for step in 0..3 {
        let view = Viewport {
            x: step as f64,
            ..full()
        };
        cached(&mut cache, &doc, &frames, &all, 0, &view);
        assert!(
            cache.stats().bytes <= 2 * PICTURE,
            "kept {} bytes",
            cache.stats().bytes
        );
        assert_eq!(cache.stats().kept, 2);
    }
}

#[test]
fn a_ghost_larger_than_the_byte_limit_is_drawn_and_not_kept() {
    let (doc, scene) = strip(&[RED, GREEN, BLUE], &ids(3));
    let frames = frames_of(&doc, scene, 3);
    let ghosts = vec![(0, 0.3, None)];
    let mut cache = OnionCache::with_limits(8, PICTURE - 1);
    let picture = cached(&mut cache, &doc, &frames, &ghosts, 1, &full());
    assert_eq!(
        picture.rgba(),
        uncached(&frames, &ghosts, 1, &full()).rgba(),
        "the picture is drawn all the same"
    );
    assert_eq!(cache.stats().kept, 0);
    assert_eq!(cache.stats().bytes, 0);
    cached(&mut cache, &doc, &frames, &ghosts, 1, &full());
    assert_eq!(cache.stats().hits, 0, "and it is drawn again, not taken");
    assert_eq!(cache.stats().misses, 2);
}

#[test]
fn a_cache_with_no_entries_keeps_nothing() {
    let (doc, scene) = strip(&[RED, GREEN, BLUE], &ids(3));
    let frames = frames_of(&doc, scene, 3);
    let ghosts = vec![(0, 0.3, None)];
    let mut cache = OnionCache::with_limits(0, usize::MAX);
    let picture = cached(&mut cache, &doc, &frames, &ghosts, 1, &full());
    assert_eq!(
        picture.rgba(),
        uncached(&frames, &ghosts, 1, &full()).rgba()
    );
    assert_eq!(cache.stats().kept, 0);
}

#[test]
fn no_ghosts_draws_the_frame_alone_and_keeps_nothing() {
    let (doc, scene) = strip(&[RED, GREEN, BLUE], &ids(3));
    let frames = frames_of(&doc, scene, 3);
    let mut cache = OnionCache::default();
    let picture = cached(&mut cache, &doc, &frames, &Vec::new(), 1, &full());
    assert_eq!(
        picture.rgba(),
        uncached(&frames, &Vec::new(), 1, &full()).rgba()
    );
    assert_eq!(cache.stats(), Default::default());
}

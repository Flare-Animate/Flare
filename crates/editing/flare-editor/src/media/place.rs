//! An asset put on the timeline as a clip: a keyframe holding the video (an instance of its
//! symbol, played once) or the picture, fitted to the stage and centred, from the frame it was
//! dropped on. A video lasts one frame per picture; a picture lasts to the end of the scene, and
//! at least one second, so there is something to draw over straight away.

use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::{InstanceId, LayerId, SceneId, Transform2D};
use flare_document::{
    BitmapInstance, Content, Document, FrameSpan, Instance, Layer, PlayMode, Playback,
};
use glamx::{DAffine2, DVec2};

use super::{AssetId, MediaRefusal, asset, first_picture};
use crate::frames::{cleared, replace_spans};

/// Which row of the timeline the clip goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Track {
    /// That layer: the clip replaces the frames it covers there, as a dragged keyframe does.
    Layer(LayerId),
    /// A new layer at the bottom of the scene, named after the asset.
    NewLayer,
}

/// What [`place`] made.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub commands: Vec<Command>,
    /// The layer the clip is on.
    pub layer: LayerId,
    /// Its first frame and how many frames it lasts.
    pub start: u32,
    pub frames: u32,
}

/// The commands that put `id` on `track` of `scene` from `frame`, as one undo step.
pub fn place(
    document: &Document,
    scene: SceneId,
    id: AssetId,
    track: Track,
    frame: u32,
) -> Result<Placed, MediaRefusal> {
    let timeline = document
        .scenes()
        .iter()
        .find(|s| s.id() == scene)
        .map(flare_document::Scene::timeline)
        .ok_or(MediaRefusal::NoSuchScene)?;
    if let AssetId::Sound(sound) = id {
        return super::audio::place_sound(document, scene, sound, track, frame);
    }
    let found = asset(document, id).ok_or(MediaRefusal::NoSuchAsset)?;
    let (content, frames) = match id {
        AssetId::Sound(_) => return Err(MediaRefusal::NoSuchAsset),
        AssetId::Video(symbol) => {
            let size = document
                .symbol(symbol)
                .and_then(|s| first_picture(document, s))
                .map(|b| (b.width(), b.height()))
                .ok_or(MediaRefusal::Empty)?;
            let instance = Instance::new(InstanceId::new(), symbol, fit(document, size)?)
                .with_playback(Playback {
                    mode: PlayMode::PlayOnce,
                    first_frame: 0,
                });
            (Content::Instance(instance), found.frames)
        }
        AssetId::Image(bitmap) => {
            let shown = BitmapInstance::new(InstanceId::new(), bitmap, fit(document, found.size)?);
            (
                Content::Bitmap(shown),
                image_frames(document, timeline, frame),
            )
        }
    };
    let duration = NonZeroU32::new(frames).ok_or(MediaRefusal::Empty)?;
    let stop = u64::from(frame) + u64::from(duration.get());
    if stop > u64::from(u32::MAX) {
        return Err(MediaRefusal::TooLong);
    }
    let clip = FrameSpan::new(frame, duration, content);
    let (commands, layer) = match track {
        Track::NewLayer => {
            let layer_id = LayerId::new();
            // Footage is shown whole, as in a video editor; the layer's opacity is there to
            // trace over it.
            let layer = Layer::new(layer_id, &*found.name, vec![clip])
                .map_err(|e| MediaRefusal::Build(e.to_string()))?;
            (vec![Command::AddLayer { scene, layer }], layer_id)
        }
        Track::Layer(layer_id) => {
            let layer = timeline
                .layers()
                .iter()
                .find(|l| l.id() == layer_id)
                .ok_or(MediaRefusal::NoSuchLayer)?;
            refusal(layer)?;
            let mut spans = cleared(layer.spans(), frame, stop).ok_or(MediaRefusal::TooLong)?;
            spans.push(clip);
            spans.sort_by_key(FrameSpan::start);
            (replace_spans(scene, layer, spans), layer_id)
        }
    };
    Ok(Placed {
        commands,
        layer,
        start: frame,
        frames: duration.get(),
    })
}

/// The commands that bring an asset into the library and put it on the timeline together, as
/// one undo step: `added` brings it in (as [`super::add_image`], [`super::add_sound`] or a video
/// import gives them; none when the library has it already) and `id` is what it brings, put on
/// `track` of `scene` from `frame` as [`place`] puts it. File > Import > Import Image, and
/// Import to Stage, do this.
pub fn add_and_place(
    document: &Document,
    scene: SceneId,
    added: Vec<Command>,
    id: AssetId,
    track: Track,
    frame: u32,
) -> Result<Placed, MediaRefusal> {
    // Placing needs the asset in the library, so it is worked out on the document the import
    // makes; the batch applied is the import's commands and the placing's, so a refusal of
    // either changes nothing.
    let with = flare_commands::apply_all(document, added.iter().cloned())
        .map_err(|e| MediaRefusal::Build(e.to_string()))?;
    let placed = place(with.as_ref().unwrap_or(document), scene, id, track, frame)?;
    let mut commands = added;
    commands.extend(placed.commands);
    Ok(Placed { commands, ..placed })
}

/// How many frames `id` takes when dropped on `scene` at `frame`, as the timeline shows it
/// while it is dragged there.
pub fn clip_frames(document: &Document, scene: SceneId, id: AssetId, frame: u32) -> Option<u32> {
    let timeline = document
        .scenes()
        .iter()
        .find(|s| s.id() == scene)?
        .timeline();
    match id {
        AssetId::Video(_) | AssetId::Sound(_) => asset(document, id).map(|a| a.frames),
        AssetId::Image(_) => {
            asset(document, id)?;
            Some(image_frames(document, timeline, frame))
        }
    }
}

/// To the end of the scene, and at least a second.
fn image_frames(document: &Document, timeline: &flare_document::Timeline, frame: u32) -> u32 {
    let second = document.frame_rate().per_second().round().max(1.0) as u64;
    let to_end = timeline.frame_count().saturating_sub(u64::from(frame));
    u32::try_from(to_end.max(second)).unwrap_or(u32::MAX)
}

/// Whether a clip can go on `layer`; the timeline marks the rows that cannot take one.
pub fn takes_clips(layer: &Layer) -> bool {
    refusal(layer).is_ok()
}

/// Refuses a layer a clip cannot go on.
fn refusal(layer: &Layer) -> Result<(), MediaRefusal> {
    if layer.is_locked() {
        return Err(MediaRefusal::Locked);
    }
    let kind = if layer.is_folder() {
        "folder"
    } else if layer.is_camera() {
        "camera"
    } else if layer.is_reference() {
        "reference"
    } else if layer.is_raster() {
        "raster"
    } else {
        return Ok(());
    };
    Err(MediaRefusal::WrongLayer(kind))
}

/// Pictures `w` by `h` scaled to fit inside the stage, kept in proportion, and centred on it.
fn fit(document: &Document, (w, h): (u32, u32)) -> Result<Transform2D, MediaRefusal> {
    let stage = document.stage();
    let (sw, sh) = (f64::from(stage.width()), f64::from(stage.height()));
    let (pw, ph) = (f64::from(w.max(1)), f64::from(h.max(1)));
    let scale = (sw / pw).min(sh / ph);
    let matrix = DAffine2::from_scale_angle_translation(
        DVec2::splat(scale),
        0.0,
        DVec2::new((sw - pw * scale) / 2.0, (sh - ph * scale) / 2.0),
    );
    Transform2D::new(matrix).map_err(|e| MediaRefusal::Build(e.to_string()))
}

/// The commands that move the keyframe starting at `start` on `layer` of `scene` to start at
/// `to` on a new layer at the bottom of the scene, as one undo step, and that layer: a clip, or
/// any keyframe, dropped on the empty row under the layers. The new layer is named after the
/// clip (its layer's name for a drawing); the frames it left on its old layer are empty.
pub fn move_to_new_layer(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    start: u32,
    to: u32,
) -> Result<(Vec<Command>, LayerId), MediaRefusal> {
    let from = document
        .scenes()
        .iter()
        .find(|s| s.id() == scene)
        .ok_or(MediaRefusal::NoSuchScene)?
        .timeline()
        .layers()
        .iter()
        .find(|l| l.id() == layer)
        .ok_or(MediaRefusal::NoSuchLayer)?;
    if from.is_locked() {
        return Err(MediaRefusal::Locked);
    }
    let span = from
        .spans()
        .iter()
        .find(|s| s.start() == start)
        .ok_or(MediaRefusal::NoSuchAsset)?;
    if u64::from(to) + u64::from(span.duration().get()) > u64::from(u32::MAX) {
        return Err(MediaRefusal::TooLong);
    }
    let moved =
        crate::frames::retime(span, to, span.duration().get()).ok_or(MediaRefusal::Empty)?;
    let name = crate::timeline_view::clip_of(document, span)
        .map_or_else(|| from.name().to_owned(), |(_, name)| name);
    let rest: Vec<FrameSpan> = from
        .spans()
        .iter()
        .filter(|s| s.start() != start)
        .cloned()
        .collect();
    let id = LayerId::new();
    let new =
        Layer::new(id, &*name, vec![moved]).map_err(|e| MediaRefusal::Build(e.to_string()))?;
    // Out of the old layer first, so its elements are never in two places at once.
    let mut commands = replace_spans(scene, from, rest);
    commands.push(Command::AddLayer { scene, layer: new });
    Ok((commands, id))
}

/// The commands that move what starts at `start` on `layer`, a keyframe (a clip or a drawing)
/// or else a sound, to start at `to` on `track`: along its row, onto another layer's (a keyframe
/// replaces the frames it lands on there) or onto a new layer at the bottom. One undo step; the
/// layer it is then on comes back too. What the timeline does with a drag, for the command line
/// and the MCP server.
pub fn move_on_timeline(
    document: &Document,
    scene: SceneId,
    layer: LayerId,
    start: u32,
    track: Track,
    to: u32,
) -> Result<(Vec<Command>, LayerId), MediaRefusal> {
    let timeline = document
        .scenes()
        .iter()
        .find(|s| s.id() == scene)
        .ok_or(MediaRefusal::NoSuchScene)?
        .timeline();
    let find = |id: LayerId| timeline.layers().iter().find(|l| l.id() == id);
    let from = find(layer).ok_or(MediaRefusal::NoSuchLayer)?;
    if !from.spans().iter().any(|s| s.start() == start) {
        return super::audio::move_cue(document, scene, layer, start, track, to);
    }
    match track {
        Track::NewLayer => move_to_new_layer(document, scene, layer, start, to),
        Track::Layer(id) => {
            let onto = find(id).ok_or(MediaRefusal::NoSuchLayer)?;
            if from.is_locked() || onto.is_locked() {
                return Err(MediaRefusal::Locked);
            }
            crate::frames::drop_span(scene, from, start, onto, to)
                .map(|commands| (commands, id))
                .ok_or(MediaRefusal::Build(
                    "the keyframe cannot go there: it would run past the last frame, or the layer cannot hold it".to_owned(),
                ))
        }
    }
}

#[cfg(test)]
#[path = "add_place_tests.rs"]
mod add_place_tests;

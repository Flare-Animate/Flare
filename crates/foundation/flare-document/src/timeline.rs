use std::num::NonZeroU32;
use std::sync::Arc;

use flare_core::{DocumentPoint, InstanceId, LayerId, Rgba8, SymbolId, Transform2D};

use crate::{
    Armature, BitmapInstance, Camera, ColorEffect, ColorEffectError, Deformer, MAX_CUES_PER_LAYER,
    MAX_ELEMENTS, Shape, SoundCue, SoundError, SpanInterp,
};
use thiserror::Error;

mod depth;
mod layer;
mod link;
mod play;

pub use link::{LayerLink, MAX_LINK_DEPTH};

/// How a Graphic instance plays the frames of its symbol, as in Animate's Properties: round and
/// round, once and then holding the last frame, or one frame held; and the two reverse modes,
/// which count down from the first frame instead of up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayMode {
    #[default]
    Loop,
    PlayOnce,
    SingleFrame,
    /// Counts down from the first frame and wraps from the symbol's first frame to its last.
    LoopReverse,
    /// Counts down from the first frame to the symbol's first frame and holds it.
    PlayOnceReverse,
}

/// Where a Graphic instance starts in its symbol and how it goes on from there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Playback {
    pub mode: PlayMode,
    /// The symbol's frame (counting from 0) shown when the instance's span begins.
    pub first_frame: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    id: InstanceId,
    symbol: SymbolId,
    transform: Transform2D,
    playback: Playback,
    /// Brightness, tint, alpha or an advanced color change; always valid.
    color: ColorEffect,
    /// What bends the symbol's artwork, in the symbol's own space, so it follows the instance
    /// wherever it moves.
    deformer: Option<Box<Deformer>>,
    /// Whether the sounds inside its symbol are left unheard where this instance plays them.
    silent: bool,
    /// The point it turns and scales about (Animate's transformation point), in its symbol's
    /// space so it follows the instance; `None` is the middle of its artwork.
    pivot: Option<DocumentPoint>,
}

impl Instance {
    pub fn new(id: InstanceId, symbol: SymbolId, transform: Transform2D) -> Self {
        Self {
            id,
            symbol,
            transform,
            playback: Playback::default(),
            color: ColorEffect::None,
            deformer: None,
            silent: false,
            pivot: None,
        }
    }

    /// The same instance placed by `transform`, everything else kept.
    #[must_use]
    pub fn with_transform(mut self, transform: Transform2D) -> Self {
        self.transform = transform;
        self
    }

    /// The same instance turning and scaling about `pivot`, a point of its symbol (`None`: the
    /// middle of its artwork).
    #[must_use]
    pub fn with_pivot(mut self, pivot: Option<DocumentPoint>) -> Self {
        self.pivot = pivot;
        self
    }

    /// The point it turns and scales about, in its symbol's space, when one was set.
    pub fn pivot(&self) -> Option<DocumentPoint> {
        self.pivot
    }

    /// The same instance with the sounds inside its symbol heard or not where it plays them.
    #[must_use]
    pub fn with_silent(mut self, silent: bool) -> Self {
        self.silent = silent;
        self
    }

    /// Whether the sounds inside its symbol go unheard where this instance plays them.
    pub fn silent(&self) -> bool {
        self.silent
    }

    /// The same instance bent by `deformer` (`None` takes it off).
    #[must_use]
    pub fn with_deformer(mut self, deformer: Option<Deformer>) -> Self {
        self.deformer = deformer.map(Box::new);
        self
    }

    /// What bends the instance's artwork, in its symbol's space.
    pub fn deformer(&self) -> Option<&Deformer> {
        self.deformer.as_deref()
    }

    /// The same instance with another color effect.
    ///
    /// # Errors
    /// A value of the effect that is not finite or is out of its range.
    pub fn with_color_effect(mut self, color: ColorEffect) -> Result<Self, ColorEffectError> {
        color.validate()?;
        self.color = color;
        Ok(self)
    }

    pub fn color_effect(&self) -> ColorEffect {
        self.color
    }

    /// The same instance playing its symbol another way.
    #[must_use]
    pub fn with_playback(mut self, playback: Playback) -> Self {
        self.playback = playback;
        self
    }

    /// The same instance showing another symbol.
    #[must_use]
    pub fn with_symbol(mut self, symbol: SymbolId) -> Self {
        self.symbol = symbol;
        self
    }

    pub fn playback(&self) -> Playback {
        self.playback
    }

    pub fn id(&self) -> InstanceId {
        self.id
    }

    pub fn symbol(&self) -> SymbolId {
        self.symbol
    }

    pub fn transform(&self) -> Transform2D {
        self.transform
    }
}

/// What a span holds. An explicitly empty keyframe is not the same as no span at all.
#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Empty,
    Instance(Instance),
    Shape(Shape),
    /// A raster image from the document's bitmap library.
    Bitmap(BitmapInstance),
    /// Where the camera looks; only on a camera layer.
    Camera(Camera),
    /// Bones and the instances they carry, in one pose: a keyframe of an armature layer, which
    /// holds nothing else.
    Armature(Armature),
}

/// How a span's transform moves toward the next span on the same layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tween {
    /// Held for the whole span.
    #[default]
    None,
    /// Linear motion tween to the next adjacent span's instance transform.
    Linear,
    /// The shape changes into the next adjacent span's shape, point by point.
    Shape,
}

/// How far a tween's easing can go either way: Animate's Ease runs from -100 (starts slow) to
/// 100 (ends slow).
pub const MAX_EASE: i8 = 100;

/// A held exposure: `content` stays for `duration` frames starting at `start`.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameSpan {
    pub(crate) start: u32,
    pub(crate) duration: NonZeroU32,
    pub(crate) content: Content,
    /// More elements drawn above `content` in the same frames; see `span_elements`.
    pub(crate) extras: Vec<Content>,
    pub(crate) tween: Tween,
    /// Easing of the tween, from `-MAX_EASE` to `MAX_EASE`; 0 is even speed.
    pub(crate) ease: i8,
    /// An interpolation family and handles chosen with flare-tween; when set it replaces `ease`.
    pub(crate) interp: Option<SpanInterp>,
    /// Separate eases for the position, rotation, scale and color of a classic tween.
    pub(crate) eases: Option<Box<crate::PropertyEases>>,
    /// A color the keyframe is marked with in the timeline, to tell keys, breakdowns or passes
    /// apart at a glance; always opaque. It changes nothing in the picture.
    pub(crate) mark: Option<Rgba8>,
    /// What bends everything the keyframe holds, in the layer's space.
    pub(crate) deformer: Option<Box<Deformer>>,
    /// The shape hints steering the shape tween this keyframe starts; only ever set on one.
    pub(crate) hints: Vec<crate::ShapeHint>,
    /// The keyframes this one replaced when it was frozen for export; see `freeze`.
    pub(crate) frozen: Option<Box<crate::Frozen>>,
}

impl FrameSpan {
    pub fn new(start: u32, duration: NonZeroU32, content: Content) -> Self {
        Self {
            start,
            duration,
            content,
            extras: Vec::new(),
            tween: Tween::None,
            ease: 0,
            interp: None,
            eases: None,
            mark: None,
            deformer: None,
            hints: Vec::new(),
            frozen: None,
        }
    }

    /// The same span with everything it holds bent by `deformer` (`None` takes it off).
    #[must_use]
    pub fn with_deformer(mut self, deformer: Option<Deformer>) -> Self {
        self.deformer = deformer.map(Box::new);
        self
    }

    /// What bends everything the keyframe holds, in the layer's space.
    pub fn deformer(&self) -> Option<&Deformer> {
        self.deformer.as_deref()
    }

    /// The same span tweening: its first element, the others of a keyframe of several are held.
    /// A tween that is not a shape tween takes the span's shape hints with it, since they only
    /// steer a shape tween.
    pub fn with_tween(mut self, tween: Tween) -> Self {
        if tween != Tween::Shape {
            self.hints.clear();
        }
        self.tween = tween;
        self
    }

    /// The same span with its shape hints set, `a` first. Refused when there are more than
    /// [`MAX_SHAPE_HINTS`](crate::MAX_SHAPE_HINTS), or when hints are given to a span that is not
    /// a shape tween.
    pub fn with_hints(mut self, hints: Vec<crate::ShapeHint>) -> Result<Self, crate::HintError> {
        if hints.len() > crate::MAX_SHAPE_HINTS {
            return Err(crate::HintError::TooMany);
        }
        if !hints.is_empty() && self.tween != Tween::Shape {
            return Err(crate::HintError::NotShapeTween);
        }
        self.hints = hints;
        Ok(self)
    }

    /// The shape hints of the shape tween this span starts, `a` first; empty for any other span.
    pub fn hints(&self) -> &[crate::ShapeHint] {
        &self.hints
    }

    /// The same span with the easing set, kept within `-MAX_EASE..=MAX_EASE`.
    #[must_use]
    pub fn with_ease(mut self, ease: i8) -> Self {
        self.ease = ease.clamp(-MAX_EASE, MAX_EASE);
        self
    }

    /// The same span taking the tween, easing, mark, deformer and freeze of `other`, for a span rebuilt
    /// around new content or a new time range.
    #[must_use]
    pub fn with_motion_of(self, other: &FrameSpan) -> Self {
        let mut span = self
            .with_tween(other.tween)
            .with_ease(other.ease)
            .with_interp(other.interp)
            .with_property_eases(other.property_eases())
            .with_mark(other.mark)
            .with_deformer(other.deformer().cloned())
            .with_frozen(other.frozen().cloned());
        span.hints = other.hints.clone();
        span
    }

    /// The same span marked with `mark` in the timeline (`None` takes the mark off). The mark is
    /// made opaque: a see-through mark would read as a different color on every theme.
    #[must_use]
    pub fn with_mark(mut self, mark: Option<Rgba8>) -> Self {
        self.mark = mark.map(|c| Rgba8::opaque(c.r, c.g, c.b));
        self
    }

    /// The color the keyframe is marked with in the timeline, if any.
    pub fn mark(&self) -> Option<Rgba8> {
        self.mark
    }

    /// The same span with its interpolation set (`None` goes back to the plain `ease`).
    #[must_use]
    pub fn with_interp(mut self, interp: Option<SpanInterp>) -> Self {
        self.interp = interp;
        self
    }

    pub fn interp(&self) -> Option<SpanInterp> {
        self.interp
    }

    /// The same span with an ease per part of its classic tween (`None`: one for all).
    #[must_use]
    pub fn with_property_eases(mut self, eases: Option<crate::PropertyEases>) -> Self {
        self.eases = eases.map(Box::new);
        self
    }

    /// The eases of the parts of its classic tween, when they ease separately.
    pub fn property_eases(&self) -> Option<crate::PropertyEases> {
        self.eases.as_deref().copied()
    }

    pub fn ease(&self) -> i8 {
        self.ease
    }

    pub fn tween(&self) -> Tween {
        self.tween
    }

    pub fn start(&self) -> u32 {
        self.start
    }

    pub fn duration(&self) -> NonZeroU32 {
        self.duration
    }

    /// One past the last frame, widened so it cannot overflow.
    pub fn end(&self) -> u64 {
        u64::from(self.start) + u64::from(self.duration.get())
    }

    pub fn content(&self) -> &Content {
        &self.content
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TimelineError {
    #[error("frame spans in a layer overlap at frame {0}")]
    OverlappingSpans(u32),
    #[error("a frame span may hold at most {MAX_ELEMENTS} elements, this one has {0}")]
    TooManyElements(usize),
    #[error("only a shape or a symbol instance can be one of several elements in a frame span")]
    NotAnElement,
}

/// The colors layers without one of their own are marked with, by position.
pub const OUTLINE_PALETTE: [Rgba8; 8] = [
    Rgba8::opaque(0x4F, 0x80, 0xFF),
    Rgba8::opaque(0xFF, 0x4F, 0x4F),
    Rgba8::opaque(0x4F, 0xFF, 0x4F),
    Rgba8::opaque(0xFF, 0xE0, 0x4F),
    Rgba8::opaque(0xC0, 0x4F, 0xFF),
    Rgba8::opaque(0x4F, 0xE8, 0xE8),
    Rgba8::opaque(0xFF, 0x9A, 0x30),
    Rgba8::opaque(0xFF, 0x4F, 0xC0),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    id: LayerId,
    name: Arc<str>,
    /// Shared, so copying a layer copies neither its name nor its spans.
    spans: Arc<[FrameSpan]>,
    visible: bool,
    locked: bool,
    mask: bool,
    /// A folder holds no art of its own: it groups the layers below it that name it as parent.
    folder: bool,
    /// A motion guide is never drawn: its path steers the motion tween of the layer below it.
    guide: bool,
    /// A drawing stays on show past the layer's last keyframe (see `Layer::with_hold`).
    hold: bool,
    /// A picture to draw over: on the stage, in no export (see `Layer::with_reference`).
    reference: bool,
    /// The scene's camera: never drawn, and its spans say where the picture is taken from.
    camera: bool,
    /// The color the layer is drawn in by outline mode and marked with in the timeline.
    outline: Option<Rgba8>,
    /// How opaque the layer is drawn on the stage while it is edited, in percent: Animate's
    /// transparent layer, to draw over a rough. Exports always draw it whole.
    view_opacity: u8,
    /// The folder this layer sits in. It must be a folder layer above this one.
    parent: Option<LayerId>,
    /// The layer whose instance this one follows (layer parenting; see `timeline::link`).
    link: Option<link::LayerLink>,
    /// Sounds that start at frames of this layer, in order of frame. Shared like the spans.
    cues: Arc<[SoundCue]>,
    /// The layer's effects: a node graph its picture runs through before it is drawn. Shared,
    /// so an undo snapshot copies no graph.
    effects: Option<Arc<flare_fx::EffectGraph>>,
    /// How the layer's picture is mixed with the layers under it, in every picture made of it.
    blend: crate::LayerBlend,
    /// A raster layer is painted in pixels: the Brush paints and the Eraser rubs out pixels on
    /// it. A vector layer (the default) takes shapes.
    raster: bool,
    /// A muted layer plays none of its sounds, nor those inside the symbols on it.
    muted: bool,
    /// While any layer of a timeline is solo, the stage shows only the solo layers (and what
    /// is in a solo folder); exports draw every layer as before.
    solo: bool,
    /// The depth behind the stage in pixels, used when there are no keys (see `depth.rs`).
    depth: f64,
    depth_keys: Arc<[crate::DepthKey]>,
    /// Attached to the camera: it stays where it is drawn on screen.
    attached: bool,
}

/// Layers ordered top to bottom.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Timeline {
    /// Shared, so copying a timeline (every undo snapshot does) copies no layers.
    layers: Arc<Vec<Layer>>,
}

impl Timeline {
    pub fn new(layers: Vec<Layer>) -> Self {
        Self {
            layers: Arc::new(layers),
        }
    }

    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    /// The layers for editing. The list is copied first if another timeline shares it, so an
    /// edit never shows through a snapshot; layers themselves stay shared until replaced.
    pub fn layers_mut(&mut self) -> &mut Vec<Layer> {
        Arc::make_mut(&mut self.layers)
    }

    /// Number of frames up to the end of the last span on any layer.
    pub fn frame_count(&self) -> u64 {
        self.layers
            .iter()
            .filter_map(|layer| layer.spans().last())
            .map(FrameSpan::end)
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn shapes(&self) -> impl Iterator<Item = &Shape> {
        self.layers
            .iter()
            .flat_map(|layer| layer.spans())
            .flat_map(FrameSpan::elements)
            .filter_map(|content| match content {
                Content::Shape(shape) => Some(shape),
                Content::Empty
                | Content::Instance(_)
                | Content::Bitmap(_)
                | Content::Camera(_)
                | Content::Armature(_) => None,
            })
    }

    /// Every symbol this timeline places an instance of (with repeats).
    pub fn referenced_symbols(&self) -> impl Iterator<Item = SymbolId> + '_ {
        self.instances().map(Instance::symbol)
    }

    /// Every instance, those an armature carries included. An armature's instances are in
    /// each of its keyframes, so they repeat from one pose to the next.
    pub(crate) fn instances(&self) -> impl Iterator<Item = &Instance> {
        self.layers
            .iter()
            .flat_map(|layer| layer.spans())
            .flat_map(FrameSpan::elements)
            .flat_map(Content::instances)
    }
}

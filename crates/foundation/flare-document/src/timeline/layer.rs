//! The layer: its spans, flags and sounds, and the queries that read them. Split from
//! `timeline.rs` for size; the type itself is defined there.

use super::*;

impl Layer {
    /// Spans are sorted by start frame; overlapping spans are rejected.
    pub fn new(
        id: LayerId,
        name: impl Into<String>,
        mut spans: Vec<FrameSpan>,
    ) -> Result<Self, TimelineError> {
        spans.sort_by_key(FrameSpan::start);
        for pair in spans.windows(2) {
            if pair[0].end() > u64::from(pair[1].start()) {
                return Err(TimelineError::OverlappingSpans(pair[1].start()));
            }
        }
        Ok(Self {
            id,
            name: name.into().into(),
            spans: spans.into(),
            visible: true,
            locked: false,
            mask: false,
            folder: false,
            guide: false,
            hold: false,
            reference: false,
            camera: false,
            outline: None,
            view_opacity: 100,
            parent: None,
            link: None,
            cues: Arc::from([]),
            effects: None,
            blend: crate::LayerBlend::Normal,
            raster: false,
            muted: false,
            solo: false,
            depth: 0.0,
            depth_keys: Arc::from([]),
            attached: false,
        })
    }

    /// A copy with different spans and everything else (name, visibility, lock) kept.
    pub fn with_spans(&self, spans: Vec<FrameSpan>) -> Result<Self, TimelineError> {
        let mut layer = Self::new(self.id, &*self.name, spans)?;
        layer.visible = self.visible;
        layer.locked = self.locked;
        layer.mask = self.mask;
        layer.folder = self.folder;
        layer.guide = self.guide;
        layer.hold = self.hold;
        layer.reference = self.reference;
        layer.camera = self.camera;
        layer.outline = self.outline;
        layer.view_opacity = self.view_opacity;
        layer.parent = self.parent;
        layer.link = self.link;
        layer.cues = Arc::clone(&self.cues);
        layer.effects = self.effects.clone();
        layer.blend = self.blend;
        layer.raster = self.raster;
        layer.muted = self.muted;
        layer.solo = self.solo;
        layer.depth = self.depth;
        layer.depth_keys = Arc::clone(&self.depth_keys);
        layer.attached = self.attached;
        Ok(layer)
    }

    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into().into();
        self
    }

    /// Hidden layers are skipped by evaluation, so they neither render nor export.
    #[must_use]
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// A muted layer plays none of its sounds, nor those of the symbols on it: on the stage, in
    /// a video and in what is published.
    #[must_use]
    pub fn with_muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    /// Makes the layer solo, or not: while any layer of its timeline is solo, the stage shows
    /// only those. A view setting, as visibility on the stage is; exports draw every layer.
    #[must_use]
    pub fn with_solo(mut self, solo: bool) -> Self {
        self.solo = solo;
        self
    }

    /// Locked layers cannot be selected or edited through the stage.
    #[must_use]
    pub fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    /// A mask layer is never drawn itself: its shapes are the only place the layer directly
    /// below it shows through.
    #[must_use]
    pub fn with_mask(mut self, mask: bool) -> Self {
        self.mask = mask;
        self
    }

    /// Makes this layer the camera (or a plain layer again).
    #[must_use]
    pub fn with_camera(mut self, camera: bool) -> Self {
        self.camera = camera;
        self
    }

    /// Makes this layer a motion guide (or a plain layer again): not drawn, and the first shape
    /// on it at a frame is the path the layer below follows in a motion tween.
    #[must_use]
    pub fn with_guide(mut self, guide: bool) -> Self {
        self.guide = guide;
        self
    }

    /// Makes the layer hold its last drawing: past its last keyframe a still drawing stays on
    /// show until something new is drawn (or a blank keyframe ends it), where otherwise the
    /// layer shows nothing after its last span.
    #[must_use]
    pub fn with_hold(mut self, hold: bool) -> Self {
        self.hold = hold;
        self
    }

    /// Makes the layer a reference: a picture to draw over (a mannequin, a rough) that shows on
    /// the stage while the document is edited and is never in an export, a publish or a symbol.
    #[must_use]
    pub fn with_reference(mut self, reference: bool) -> Self {
        self.reference = reference;
        self
    }

    /// Sets the layer's outline color, or clears it so the timeline picks one by position.
    #[must_use]
    pub fn with_outline(mut self, outline: Option<Rgba8>) -> Self {
        self.outline = outline;
        self
    }

    /// How opaque the stage draws the layer while it is edited, in percent (held at 100). Below
    /// 100 the layer is transparent, as Animate's Layer Properties has it; exports ignore it.
    #[must_use]
    pub fn with_view_opacity(mut self, percent: u8) -> Self {
        self.view_opacity = percent.min(100);
        self
    }

    /// Sets how the layer's picture is mixed with the layers under it, on the stage and in
    /// every export.
    #[must_use]
    pub fn with_blend(mut self, blend: crate::LayerBlend) -> Self {
        self.blend = blend;
        self
    }

    /// Makes the layer a raster layer, painted in pixels, or a vector layer again. What it
    /// already holds stays as it is: only what the Brush and the Eraser do on it changes.
    #[must_use]
    pub fn with_raster(mut self, raster: bool) -> Self {
        self.raster = raster;
        self
    }

    /// Makes this layer a folder (or a plain layer again). Folders hold no spans.
    #[must_use]
    pub fn with_folder(mut self, folder: bool) -> Self {
        self.folder = folder;
        self
    }

    /// Puts this layer in the folder `parent`, or takes it out with `None`. A hidden folder
    /// hides everything in it and a locked one locks it.
    #[must_use]
    pub fn with_parent(mut self, parent: Option<LayerId>) -> Self {
        self.parent = parent;
        self
    }

    /// Sets the sound cues: sorted by frame, with at most one per frame.
    pub fn with_cues(mut self, mut cues: Vec<SoundCue>) -> Result<Self, SoundError> {
        if cues.len() > MAX_CUES_PER_LAYER {
            return Err(SoundError::TooManyCues);
        }
        cues.sort_by_key(|c| c.start);
        cues.dedup_by_key(|c| c.start);
        self.cues = cues.into();
        Ok(self)
    }

    /// Sets the layer's effects, or takes them away with `None`. The plain graph (the Layer
    /// straight into the Output and nothing else) is kept as none; one with nodes not connected
    /// yet is kept, as it is being built.
    #[must_use]
    pub fn with_effects(mut self, effects: Option<flare_fx::EffectGraph>) -> Self {
        self.effects = effects
            .filter(|g| !(g.is_identity() && g.nodes().len() == 2))
            .map(Arc::new);
        self
    }

    /// The layer's effects, if it has any.
    pub fn effects(&self) -> Option<&flare_fx::EffectGraph> {
        self.effects.as_deref()
    }

    pub fn cues(&self) -> &[SoundCue] {
        &self.cues
    }

    pub fn is_mask(&self) -> bool {
        self.mask
    }

    pub fn outline(&self) -> Option<Rgba8> {
        self.outline
    }

    /// The color to show for this layer, which sits at `index` in its timeline: its own, or one
    /// of the palette by position.
    pub fn outline_or_default(&self, index: usize) -> Rgba8 {
        self.outline
            .unwrap_or(OUTLINE_PALETTE[index % OUTLINE_PALETTE.len()])
    }

    /// How the layer is mixed with the layers under it.
    pub fn blend(&self) -> crate::LayerBlend {
        self.blend
    }

    /// Whether the layer is painted in pixels (see [`Layer::with_raster`]).
    pub fn is_raster(&self) -> bool {
        self.raster
    }

    /// How opaque the stage draws the layer, in percent; 100 unless it is transparent.
    pub fn view_opacity(&self) -> u8 {
        self.view_opacity
    }

    /// Whether the layer holds its last drawing past its last keyframe (see [`Layer::with_hold`]).
    pub fn is_hold(&self) -> bool {
        self.hold
    }

    /// Whether the layer is a reference, shown on the stage and kept out of every export.
    pub fn is_reference(&self) -> bool {
        self.reference
    }

    pub fn is_guide(&self) -> bool {
        self.guide
    }

    /// A camera layer is never drawn: it says where the scene is looked at from.
    pub fn is_camera(&self) -> bool {
        self.camera
    }

    pub fn is_folder(&self) -> bool {
        self.folder
    }

    pub fn parent(&self) -> Option<LayerId> {
        self.parent
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// Whether the layer's sounds, and those of the symbols on it, are silenced.
    pub fn is_muted(&self) -> bool {
        self.muted
    }

    /// Whether the layer is solo (see [`Layer::with_solo`]).
    pub fn is_solo(&self) -> bool {
        self.solo
    }

    pub fn id(&self) -> LayerId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn spans(&self) -> &[FrameSpan] {
        &self.spans
    }

    /// The span starting exactly at `frame`, if any.
    pub fn span_at_start(&self, frame: u64) -> Option<&FrameSpan> {
        u32::try_from(frame)
            .ok()
            .and_then(|f| self.span_at(f))
            .filter(|s| u64::from(s.start()) == frame)
    }

    /// The span exposing `frame`, if any. Spans are sorted and non-overlapping. Past the last
    /// span the last one is still on show when it is a still drawing (see
    /// [`Layer::span_covering`]): a drawing stays until something new is drawn, and is not
    /// gone at the next frame.
    pub fn span_at(&self, frame: u32) -> Option<&FrameSpan> {
        self.span_covering(frame)
            .or_else(|| self.held_past_the_end(frame))
    }

    /// The span that holds `frame` by its own length, with no holding past the end.
    pub fn span_covering(&self, frame: u32) -> Option<&FrameSpan> {
        let index = self
            .spans
            .partition_point(|span| span.end() <= u64::from(frame));
        self.spans.get(index).filter(|span| span.start() <= frame)
    }

    /// The layer with its hold written out: when the last drawing stays on show past its end, a
    /// copy whose last span reaches `frames`, for a file format that has no holding (a `.fla`
    /// shows nothing after a layer's last keyframe). `None` when there is nothing to write.
    #[must_use]
    pub fn with_hold_written(&self, frames: u64) -> Option<Layer> {
        let last = self.held_past_the_end(u32::try_from(self.spans.last()?.end()).ok()?)?;
        let duration = u32::try_from(frames.checked_sub(u64::from(last.start()))?)
            .ok()
            .and_then(std::num::NonZeroU32::new)?;
        if u64::from(duration.get()) <= u64::from(last.duration().get()) {
            return None;
        }
        let mut spans = self.spans.to_vec();
        *spans.last_mut()? = last.retimed(last.start(), duration);
        self.with_spans(spans).ok()
    }

    /// The last span, for a frame after it, when what it holds is a drawing that stays: shapes,
    /// instances and pictures that do not move by a tween. A blank keyframe, a camera, an
    /// armature or a tween ends where it ends, so a blank keyframe is how a drawing is made to
    /// stop.
    fn held_past_the_end(&self, frame: u32) -> Option<&FrameSpan> {
        if !self.hold || self.camera || self.folder || self.guide {
            return None;
        }
        let last = self.spans.last()?;
        let stays = last.tween() == Tween::None
            && last.elements().any(|element| {
                matches!(
                    element,
                    Content::Shape(_) | Content::Instance(_) | Content::Bitmap(_)
                )
            });
        (stays && u64::from(frame) >= last.end()).then_some(last)
    }
}

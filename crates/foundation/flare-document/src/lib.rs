//! Canonical authoring model: scenes, symbols, timelines, layers and frame spans.
//!
//! Values are immutable once built; constructors validate. Cross-entity invariants
//! (unique IDs, dangling references, symbol cycles) are checked by [`Document::new`].
//! Editing goes through transactions in a later crate, not through public fields.
#![forbid(unsafe_code)]

mod armature;
mod attachment;
mod bitmap;
mod bitmap_fill;
mod bitmap_photo;
mod blend;
mod camera;
mod clip_sound;
mod color_effect;
pub mod deform;
mod depth;
pub mod envelope;
mod freeze;
mod game;
mod gradient;
mod hints;
mod interp;
mod layer_queries;
mod mark;
mod model;
mod origin;
pub mod primitive;
mod property_eases;
mod rig;
mod shader;
mod shape;
mod sound;
mod span_elements;
mod stage;
mod stop_motion;
mod stroke;
mod stroke_style;
mod symbol;
mod text;
mod timeline;
mod validate;
mod validate_layers;
mod video_source;
mod warp;
mod width;

pub use armature::{Armature, ArmatureError, Joint, JointPose, MAX_JOINTS, RigEdit};
pub use attachment::{
    Anchor, Attachment, AttachmentError, MAX_ATTACHMENT_BYTES, MAX_ATTACHMENTS, Placement,
};
pub use bitmap::{
    Bitmap, BitmapError, BitmapInstance, MAX_BITMAP_PIXELS, MAX_BITMAP_SIDE, MAX_BITMAPS,
    MAX_TOTAL_BITMAP_BYTES,
};
pub use bitmap_photo::{DEFAULT_PHOTO_QUALITY, Photo};
pub use blend::LayerBlend;
pub use camera::{Camera, CameraError, MAX_ZOOM, MIN_ZOOM};
pub use clip_sound::ClipSound;
pub use depth::{
    DepthError, DepthKey, FOCAL, MAX_DEPTH, MAX_DEPTH_KEYS, MIN_DEPTH, NEAR, clamp_depth, parallax,
};
// Everything public there: the effect, its transform, its styles and its ranges.
pub use color_effect::*;
pub use deform::{
    Bend, BendPreset, BendVertex, Deformer, DeformerError, Grid, GridHandles, GridPreset,
    VertexKind,
};
pub use freeze::{FreezeError, Frozen, MAX_FROZEN_ORIGINALS};
pub use gradient::{MAX_GRADIENT_STOPS, MIN_GRADIENT_STOPS};
pub use hints::{HintError, MAX_SHAPE_HINTS, ShapeHint, hint_index, hint_letter};
pub use interp::{SpanInterp, SpanInterpError};
pub use mark::{KEYFRAME_MARKS, keyframe_mark_name, parse_keyframe_mark};
pub use model::{
    MAX_MODEL_ASSETS, MAX_MODEL_NAME_CHARS, MAX_MODEL_PAYLOAD_BYTES, ModelAsset, ModelAssetError,
};
pub use origin::{
    Baseline, MAX_ORIGIN_BYTES, MAX_ORIGIN_FILES, MAX_ORIGIN_NAME_BYTES, Origin, OriginData,
    OriginError, OriginFile, OriginKind, SharedOrigin, SymbolBaseline, is_safe_entry_name,
};
pub use primitive::{MAX_INNER as MAX_PRIMITIVE_INNER, MAX_SIDE as MAX_PRIMITIVE_SIDE, Primitive};
pub use property_eases::{PropertyEases, TweenProperty};
pub use rig::{MAX_RIG_ASSETS, MAX_RIG_PAYLOAD_BYTES, RigAsset, RigAssetError};
pub use shader::{MAX_SHADER_ASSETS, MAX_SHADER_NAME_CHARS, ShaderAsset, ShaderAssetError};
pub use shape::{
    BitmapFill, BitmapFillError, Cap, Gradient, GradientError, GradientKind, GradientStop, Join,
    MAX_SEGMENTS, MAX_STROKE_WIDTH, PathSegment, Shape, ShapeError, Spread, Stroke,
};
pub use sound::{
    MAX_CUES_PER_LAYER, MAX_SOUND_BYTES, MAX_SOUNDS, MAX_TOTAL_SOUND_BYTES, Sound, SoundCue,
    SoundError, SoundTrim, Stretch,
};
pub use span_elements::MAX_ELEMENTS;
pub use stage::{MAX_STAGE_SIDE, Stage, StageError};
pub use stop_motion::{
    MAX_STOP_MOTION_FPS, MAX_STOP_MOTION_FRAMES, MAX_STOP_MOTION_HOLD, StopFrame, StopMotion,
    StopMotionError,
};
pub use stroke_style::StrokeStyle;
pub(crate) use symbol::normalize_name;
pub use symbol::{Symbol, SymbolKind};
pub use text::{
    MAX_FAMILY_CHARS, MAX_TEXT_CHARS, MAX_TEXT_SIZE, MIN_TEXT_SIZE, TextSource, TextSourceError,
};
pub use timeline::{
    Content, FrameSpan, Instance, Layer, LayerLink, MAX_EASE, MAX_LINK_DEPTH, OUTLINE_PALETTE,
    PlayMode, Playback, Timeline, TimelineError, Tween,
};
pub use validate::Diagnostic;
pub use video_source::{MAX_VIDEO_FILE_CHARS, VideoSource, VideoSourceError};
pub use warp::{
    DEFAULT_WARP_GRID, MAX_WARP_GRID, MAX_WARP_PINS, MAX_WARP_POINTS, MIN_WARP_GRID, MeshCell,
    Polyline, Warp, WarpError, WarpPin, flatten as flatten_outline, mesh as warp_mesh, warp_path,
    warp_point, warp_points,
};
pub use width::{
    MAX_WIDTH_FACTOR, MAX_WIDTH_POINTS, ProfilePreset, StrokePlace, WidthError, WidthPoint,
    WidthProfile, place_on_stroke, section_at, sections_at, variable_outline,
};

use flare_core::{DocumentId, FrameRate, SceneId, SymbolId};

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    id: SceneId,
    name: String,
    timeline: Timeline,
}

impl Scene {
    pub fn new(id: SceneId, name: impl Into<String>, timeline: Timeline) -> Self {
        Self {
            id,
            name: name.into(),
            timeline,
        }
    }

    pub fn id(&self) -> SceneId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }

    /// The timeline for editing. A document built from the edited scenes is validated as a
    /// whole, so this does not check anything itself.
    pub fn timeline_mut(&mut self) -> &mut Timeline {
        &mut self.timeline
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    id: DocumentId,
    frame_rate: FrameRate,
    scenes: Vec<Scene>,
    symbols: Vec<Symbol>,
    stage: Stage,
    attachments: Vec<Attachment>,
    sounds: Vec<Sound>,
    bitmaps: Vec<Bitmap>,
    origin: Option<SharedOrigin>,
    game: Option<flare_game::GameSpec>,
    shader_assets: Vec<ShaderAsset>,
    rig_assets: Vec<RigAsset>,
    model_assets: Vec<ModelAsset>,
    stop_motion: Option<StopMotion>,
}

impl Document {
    /// Builds a document, or returns every invariant violation found.
    pub fn new(
        id: DocumentId,
        frame_rate: FrameRate,
        scenes: Vec<Scene>,
        symbols: Vec<Symbol>,
    ) -> Result<Self, Vec<Diagnostic>> {
        let document = Self {
            id,
            frame_rate,
            scenes,
            symbols,
            stage: Stage::default(),
            attachments: Vec::new(),
            sounds: Vec::new(),
            bitmaps: Vec::new(),
            origin: None,
            game: None,
            shader_assets: Vec::new(),
            rig_assets: Vec::new(),
            model_assets: Vec::new(),
            stop_motion: None,
        };
        let diagnostics = validate::validate(&document);
        if diagnostics.is_empty() {
            Ok(document)
        } else {
            Err(diagnostics)
        }
    }

    /// Replaces the stage. Stage values validate themselves, so this cannot fail.
    #[must_use]
    pub fn with_stage(mut self, stage: Stage) -> Self {
        self.stage = stage;
        self
    }

    /// The file this document was imported from, if it was kept.
    pub fn origin(&self) -> Option<&SharedOrigin> {
        self.origin.as_ref()
    }

    /// The same document with the file it came from. Edits carry it through; it is what lets an
    /// export of an unchanged import be the original.
    #[must_use]
    pub fn with_origin(mut self, origin: Option<SharedOrigin>) -> Self {
        self.origin = origin;
        self
    }

    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }

    /// Attaches source data, validating every anchor and the size limits. Replaces any
    /// attachments already present.
    pub fn with_attachments(
        mut self,
        attachments: Vec<Attachment>,
    ) -> Result<Self, Vec<Diagnostic>> {
        self.attachments = attachments;
        let diagnostics = validate::validate_attachments(&self);
        if diagnostics.is_empty() {
            Ok(self)
        } else {
            Err(diagnostics)
        }
    }

    /// Carries attachments over to a rebuilt document, dropping those whose anchor no
    /// longer exists. This is how deleting a layer removes what hung off it.
    #[must_use]
    pub fn with_attachments_retained(mut self, attachments: &[Attachment]) -> Self {
        if attachments.is_empty() {
            // Nothing to keep, so skip the walk that finds the live anchors.
            return self;
        }
        let live = validate::anchors(&self);
        self.attachments = attachments
            .iter()
            .filter(|a| live.contains(&a.anchor()))
            .cloned()
            .collect();
        self
    }

    /// Attaches the sound library, validating limits and that every cue names a sound in it.
    /// Replaces any sounds already present.
    pub fn with_sounds(mut self, sounds: Vec<Sound>) -> Result<Self, Vec<Diagnostic>> {
        self.sounds = sounds;
        let diagnostics = validate::validate_sounds(&self);
        if diagnostics.is_empty() {
            Ok(self)
        } else {
            Err(diagnostics)
        }
    }

    /// Attaches the bitmap library, validating limits and that every bitmap instance names one in
    /// it. Replaces any bitmaps already present.
    pub fn with_bitmaps(mut self, bitmaps: Vec<Bitmap>) -> Result<Self, Vec<Diagnostic>> {
        self.bitmaps = bitmaps;
        let diagnostics = validate::validate_bitmaps(&self);
        if diagnostics.is_empty() {
            Ok(self)
        } else {
            Err(diagnostics)
        }
    }

    /// The game description, if the project has one. A project with no game has none, and is
    /// saved without the game record.
    pub fn game(&self) -> Option<&flare_game::GameSpec> {
        self.game.as_ref()
    }

    pub fn shader_assets(&self) -> &[ShaderAsset] {
        &self.shader_assets
    }

    /// Replaces the shader graph library, enforcing its asset count and name uniqueness.
    pub fn with_shader_assets(
        mut self,
        shader_assets: Vec<ShaderAsset>,
    ) -> Result<Self, Vec<Diagnostic>> {
        self.shader_assets = shader_assets;
        let diagnostics = validate::validate_shader_assets(&self);
        if diagnostics.is_empty() {
            Ok(self)
        } else {
            Err(diagnostics)
        }
    }

    /// The rigs of the project's symbols.
    pub fn rig_assets(&self) -> &[RigAsset] {
        &self.rig_assets
    }

    /// Replaces the rigs, enforcing their count, one rig for a symbol and that the symbol exists.
    pub fn with_rig_assets(mut self, rig_assets: Vec<RigAsset>) -> Result<Self, Vec<Diagnostic>> {
        self.rig_assets = rig_assets;
        let diagnostics = validate::validate_rig_assets(&self);
        if diagnostics.is_empty() {
            Ok(self)
        } else {
            Err(diagnostics)
        }
    }

    /// The mannequin models the project holds.
    pub fn model_assets(&self) -> &[ModelAsset] {
        &self.model_assets
    }

    /// Replaces the models, enforcing their count and that each name is used once.
    pub fn with_model_assets(
        mut self,
        model_assets: Vec<ModelAsset>,
    ) -> Result<Self, Vec<Diagnostic>> {
        self.model_assets = model_assets;
        let diagnostics = validate::validate_model_assets(&self);
        if diagnostics.is_empty() {
            Ok(self)
        } else {
            Err(diagnostics)
        }
    }

    /// The stop-motion session, if the project has one.
    pub fn stop_motion(&self) -> Option<&StopMotion> {
        self.stop_motion.as_ref()
    }

    /// Attaches a stop-motion session, checking that every picture it names is in the library;
    /// `None` removes it.
    pub fn with_stop_motion(
        mut self,
        stop_motion: Option<StopMotion>,
    ) -> Result<Self, Vec<Diagnostic>> {
        self.stop_motion = stop_motion;
        let diagnostics = validate::validate_stop_motion(&self);
        if diagnostics.is_empty() {
            Ok(self)
        } else {
            Err(diagnostics)
        }
    }

    /// Attaches a game description, checking it and its references into this document's library:
    /// every entity's symbol and every audio component's sound must exist. Replaces any game
    /// already present; `None` removes it.
    pub fn with_game(
        mut self,
        game: Option<flare_game::GameSpec>,
    ) -> Result<Self, Vec<Diagnostic>> {
        self.game = game;
        let diagnostics = game::validate_game(&self);
        if diagnostics.is_empty() {
            Ok(self)
        } else {
            Err(diagnostics)
        }
    }

    pub fn bitmaps(&self) -> &[Bitmap] {
        &self.bitmaps
    }

    pub fn bitmap(&self, id: flare_core::BitmapId) -> Option<&Bitmap> {
        self.bitmaps.iter().find(|b| b.id() == id)
    }

    pub fn sounds(&self) -> &[Sound] {
        &self.sounds
    }

    pub fn sound(&self, id: flare_core::SoundId) -> Option<&Sound> {
        self.sounds.iter().find(|s| s.id() == id)
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    pub fn id(&self) -> DocumentId {
        self.id
    }

    pub fn frame_rate(&self) -> FrameRate {
        self.frame_rate
    }

    pub fn scenes(&self) -> &[Scene] {
        &self.scenes
    }

    pub fn symbols(&self) -> &[Symbol] {
        &self.symbols
    }

    pub fn symbol(&self, id: SymbolId) -> Option<&Symbol> {
        self.symbols.iter().find(|symbol| symbol.id == id)
    }
}

#[cfg(test)]
mod bitmap_tests;
#[cfg(test)]
mod blend_tests;
#[cfg(test)]
mod effects_tests;
#[cfg(test)]
mod freeze_tests;
#[cfg(test)]
mod hints_tests;
#[cfg(test)]
mod mark_tests;
#[cfg(test)]
mod origin_tests;
#[cfg(test)]
mod shader_tests;
#[cfg(test)]
mod tests;

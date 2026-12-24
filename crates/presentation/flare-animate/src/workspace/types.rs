//! The small types the workspace is made of.

use egui::{Key, Pos2, Rect, Vec2};
use flare_core::{LayerId, Rgba8, SymbolId};
use flare_history::EditorSession;
use flare_runtime::{Rendered, Runtime};
use flare_tools::free_transform::Frame;
use flare_tools::free_transform::handles::Handle;
use glamx::{DAffine2, DVec2};

/// How many frames before and after the current one onion skinning can show. Each ghost is drawn
/// in full on the render worker; 12 a side (24 ghosts) draws a 1280x720 stage of 100 shapes in
/// about 43 ms, less than the 16 ghosts of the old limit of 8 did before ghosts were tinted and
/// faded in place (see docs/PERFORMANCE.md).
pub const MAX_ONION_FRAMES: u32 = 12;

/// The color ghosts of earlier frames take when onion skin is tinted, as Animate's are: blue.
pub const ONION_BEFORE_COLOR: Rgba8 = Rgba8::opaque(40, 110, 255);
/// The color ghosts of later frames take: green.
pub const ONION_AFTER_COLOR: Rgba8 = Rgba8::opaque(40, 170, 70);

pub(super) const ONION_OPACITY: f32 = 0.4;

/// Onion-skin settings: faint copies of neighbouring frames drawn beneath the current one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnionSkin {
    pub enabled: bool,
    pub before: u32,
    pub after: u32,
    /// Earlier and later frames show as outlines rather than faded pictures.
    pub outlines: bool,
    /// Earlier frames show in `before_color` and later ones in `after_color`, rather than in
    /// their own colors.
    pub tinted: bool,
    pub before_color: Rgba8,
    pub after_color: Rgba8,
    /// Edit Multiple Frames' range while it is on: then the ghosts are every keyframe in it, at
    /// full strength and in their own colors, in place of onion skin's.
    pub multi: Option<flare_editor::loop_range::LoopRange>,
}

impl OnionSkin {
    pub(super) const OFF: Self = Self {
        enabled: false,
        before: 0,
        after: 0,
        outlines: false,
        tinted: false,
        before_color: ONION_BEFORE_COLOR,
        after_color: ONION_AFTER_COLOR,
        multi: None,
    };

    /// The colors the ghosts are drawn in, before and after, when tinted. The frames of Edit
    /// Multiple Frames are never tinted.
    pub(super) fn tints(&self) -> Option<[Rgba8; 2]> {
        (self.tinted && self.multi.is_none()).then_some([self.before_color, self.after_color])
    }

    /// Whether the ghosts are drawn as outlines: onion skin's choice, never Edit Multiple Frames'.
    pub(super) fn ghost_outlines(&self) -> bool {
        self.outlines && self.multi.is_none()
    }
}

/// The frames to show as ghosts around `frame` in a scene of `frames` frames, as
/// (frame, opacity) in drawing order: farthest first, so nearer frames sit on top and are
/// more opaque (opacity falls off with distance). Frames outside the scene are skipped.
pub fn onion_ghosts(frame: u32, frames: u32, before: u32, after: u32) -> Vec<(u32, f32)> {
    let (before, after) = (before.min(MAX_ONION_FRAMES), after.min(MAX_ONION_FRAMES));
    let opacity = |distance: u32| ONION_OPACITY / distance as f32;
    let mut out: Vec<(u32, f32, u32)> = Vec::new();
    for distance in 1..=before {
        if let Some(f) = frame.checked_sub(distance) {
            out.push((f, opacity(distance), distance));
        }
    }
    for distance in 1..=after {
        if let Some(f) = frame.checked_add(distance).filter(|f| *f < frames) {
            out.push((f, opacity(distance), distance));
        }
    }
    out.sort_by_key(|(_, _, distance)| std::cmp::Reverse(*distance));
    out.into_iter().map(|(f, o, _)| (f, o)).collect()
}

/// A file dialog the shell should show on the workspace's behalf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogRequest {
    Open,
    SaveAs,
    /// A picture to put on a new layer at the playhead (File > Import > Import Image).
    ImportImage,
    ImportSound,
    /// A movie to bring in to draw over (File > Import > Import Video).
    ImportVideo,
    /// A shader graph file (`.json`) to add to the project's graphs.
    ImportShader,
    /// Write the chosen shader graph out as a `.json` file.
    ExportShader,
    /// A model file (glTF, GLB or OBJ) for the mannequin to wear.
    ImportMannequinModel,
    /// Several pictures (PNG) to add as stop-motion frames.
    AddStopMotionFrames,
    /// Several numbered pictures (PNG) to make one layer of keyframes.
    ImportImageSequence,
    /// A Flash movie (`.swf`) whose ActionScript 3 the Movie Scripts window lists.
    MovieScripts,
    /// A picture of a person to pose the mannequin from (the Mannequin panel's Reference).
    ImportMannequinReference,
    /// A pen-profile file (Photoshop `.abr`, Krita `.kpp` or `.bundle`) for the brush list.
    ImportBrushProfiles,
    /// A Flash movie (or another file Flare imports) to bring into this document, onto a new
    /// layer at the playhead (`true` on [`super::Workspace::import_into_document`]).
    ImportToStage,
    /// The same, into the library only.
    ImportToLibrary,
    /// Read Animate's keyboard shortcut file onto the shortcuts in force.
    ImportAnimateShortcuts,
    ExportImage,
    ExportMovie,
    /// Write the project as a `.fla` Animate can open.
    ExportFla,
    /// Write the frame on show as an SVG picture.
    ExportSvg,
    /// Write every frame of the scene as a sprite sheet picture and its JSON atlas beside it.
    ExportSpriteSheet,
    Publish,
}

/// A request for the shell to move or zoom its window, from the integrated title bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowRequest {
    Drag,
    ToggleMaximize,
    Minimize,
}

pub(super) const MAX_LOG_LINES: usize = 200;

pub(super) use super::props_types::{PropsContext, PropsKey, ShapePaintEdit};

/// The numbers on the Transform panel: scale in percent, rotation and skew in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TransformEdit {
    pub(super) scale_x: f32,
    pub(super) scale_y: f32,
    pub(super) rotate: f32,
    pub(super) skew_x: f32,
    pub(super) skew_y: f32,
}

impl Default for TransformEdit {
    fn default() -> Self {
        Self {
            scale_x: 100.0,
            scale_y: 100.0,
            rotate: 0.0,
            skew_x: 0.0,
            skew_y: 0.0,
        }
    }
}

impl TransformEdit {
    /// The matrix these numbers describe, taken about `center`; `None` for the identity or a
    /// scale that would collapse the art.
    pub(super) fn matrix(self, center: Pos2) -> Option<DAffine2> {
        if self == Self::default() || self.scale_x.abs() < 0.01 || self.scale_y.abs() < 0.01 {
            return None;
        }
        let c = DVec2::new(f64::from(center.x), f64::from(center.y));
        let linear = DAffine2::from_angle(f64::from(self.rotate.to_radians()))
            * DAffine2::from_mat2_translation(
                glamx::DMat2::from_cols(
                    DVec2::new(1.0, f64::from(self.skew_y.to_radians().tan())),
                    DVec2::new(f64::from(self.skew_x.to_radians().tan()), 1.0),
                ),
                DVec2::ZERO,
            )
            * DAffine2::from_scale(DVec2::new(
                f64::from(self.scale_x / 100.0),
                f64::from(self.scale_y / 100.0),
            ));
        Some(DAffine2::from_translation(c) * linear * DAffine2::from_translation(-c))
    }
}

/// Whether a tool puts points where the pointer is, so they should snap to the grid.
pub(super) fn tool_places_points(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Rectangle
            | Tool::Ellipse
            | Tool::RectanglePrimitive
            | Tool::OvalPrimitive
            | Tool::Line
            | Tool::Pen
            | Tool::PolyStar
            | Tool::Polygon
            | Tool::Text
            | Tool::Ruler
            | Tool::Mirror
    )
}

/// The tools that act the moment the button goes down, as Animate's do. Waiting for a click
/// would lose every press held a little long or moved a few points, as a pen or a trackpad
/// often is: the window system counts those as drags.
pub(super) fn tool_acts_on_press(tool: Tool) -> bool {
    matches!(tool, Tool::Bucket | Tool::InkBottle | Tool::Eyedropper)
}

/// `point` rounded to the nearest multiple of `grid` on each axis: its spacing across and down.
pub(super) fn snap_point(point: Pos2, grid: Vec2) -> Pos2 {
    let grid = grid.max(Vec2::splat(f32::EPSILON));
    Pos2::new(
        (point.x / grid.x).round() * grid.x,
        (point.y / grid.y).round() * grid.y,
    )
}

/// The runtime workers start inline; under test text jobs also know a bundled font by name, so
/// they do not depend on what a machine has installed.
pub(super) fn new_runtime() -> Runtime {
    #[allow(unused_mut)]
    let mut runtime = Runtime::inline();
    #[cfg(test)]
    runtime.add_font(epaint_default_fonts::HACK_REGULAR.to_vec());
    runtime
}

/// A drawn frame as a texture image.
pub(super) fn into_color_image(rendered: Rendered) -> egui::ColorImage {
    let size = rendered.size();
    match rendered {
        Rendered::Premultiplied(image) => {
            egui::ColorImage::from_rgba_premultiplied(size, image.rgba())
        }
        Rendered::Straight(image) => egui::ColorImage::from_rgba_unmultiplied(size, image.rgba()),
    }
}

/// Height of the top bar, and of the integrated one: macOS centers its window buttons 14 px
/// from the top and the shell cannot move them, so the bar they float over is as tall as the
/// system title bar it replaces.
pub(super) const TOP_BAR_HEIGHT: f32 = 32.0;

pub(super) const INTEGRATED_TOP_BAR_HEIGHT: f32 = 26.0;
/// The least the integrated bar is in points at a larger interface size: its buttons and a point
/// above and below.
pub(super) const MIN_INTEGRATED_TOP_BAR: f32 = 24.0;

/// Most decoded audio kept for playback, in samples (all channels): about 64 MB of floats.
pub(super) const DECODED_AUDIO_SAMPLES: usize = 16_000_000;

/// Largest side, in pixels, of the stage texture. The texture covers only what is visible, so
/// this is reached only on a very large window or display.
pub(super) const MAX_TEXTURE_SIDE: u32 = 4096;

/// How far, in screen points, a stage texture reaches past the panel on every side. A pan
/// shorter than this keeps the picture already there instead of drawing another for every move.
pub(super) const STAGE_TEXTURE_MARGIN: f32 = 96.0;

/// What part of the stage a texture shows and how many pixels it has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TextureView {
    /// The visible part of the stage, in stage units.
    pub(super) region: Rect,
    pub(super) size: [u32; 2],
}

/// Text being typed on the stage.
pub(super) struct PendingText {
    /// Where the top-left corner of the text will be, in stage units.
    pub(super) at: Pos2,
    pub(super) buffer: String,
    /// The editor has been shown at least once, so it has been given the keyboard.
    pub(super) focused: bool,
    /// The text object being edited again, when this is not new text.
    pub(super) editing: Option<flare_tools::ops::SpanRef>,
}

/// Where finished text goes: on a layer of its own, or in place of the text object it edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TextTarget {
    New,
    Existing(flare_tools::ops::SpanRef),
}

/// Selection bounds with the (context, revision, selection hash) they were computed for.
pub(super) type SelectionRects = ((u64, u64, u64), Vec<Rect>);

/// Which color the color panel edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ColorTarget {
    Fill,
    Stroke,
    /// The second color of a gradient fill.
    GradientEnd,
}

/// The letter that picks each tool, as in other animation tools.
pub(super) const TOOL_KEYS: &[(Key, Tool)] = &[
    (Key::V, Tool::Select),
    (Key::A, Tool::Subselection),
    (Key::Equals, Tool::AddAnchor),
    (Key::Minus, Tool::DeleteAnchor),
    (Key::C, Tool::ConvertAnchor),
    (Key::Q, Tool::FreeTransform),
    (Key::P, Tool::Pen),
    (Key::T, Tool::Text),
    (Key::N, Tool::Line),
    (Key::R, Tool::Rectangle),
    (Key::O, Tool::Ellipse),
    (Key::G, Tool::PolyStar),
    (Key::I, Tool::Eyedropper),
    (Key::E, Tool::Eraser),
    (Key::H, Tool::Hand),
    (Key::D, Tool::RotateView),
    (Key::Z, Tool::Zoom),
    (Key::L, Tool::Lasso),
    (Key::Y, Tool::Pencil),
    (Key::B, Tool::Brush),
    (Key::M, Tool::Ruler),
];

/// Frames `from..=to` of one layer, selected in the timeline for copying.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FrameRange {
    pub(super) layer: LayerId,
    pub(super) from: u32,
    pub(super) to: u32,
}

/// A frame handed to the render worker and not yet back.
pub(super) struct PendingRender {
    pub(super) id: u64,
    pub(super) key: (u64, u64, u32),
    /// The document state being drawn.
    pub(super) document: std::sync::Arc<flare_document::Document>,
    pub(super) onion: OnionSkin,
    /// The layer the ghosts were drawn of (see `Workspace::ghost_layer`).
    pub(super) ghost_layer: Option<LayerId>,
    pub(super) view: TextureView,
    pub(super) signature: u64,
    pub(super) text_epoch: u64,
    /// The held drag it shows (see `Workspace::previewed_document`), if it is one.
    pub(super) preview: Option<u64>,
    /// How the stage was drawn (see `Workspace::stage_look`).
    pub(super) look: u64,
}

/// How many bytes of rendered frames are kept for reuse, and at most how many frames.
pub(super) const FRAME_CACHE_BYTES: usize = 96 * 1024 * 1024;

pub(super) const FRAME_CACHE_ENTRIES: usize = 48;

/// A rendered frame kept so that showing the same picture again costs no rendering: a drawing
/// held for many frames, or an animation that loops.
pub(super) struct CachedFrame {
    /// The document state the picture is of; a different one can never be reused.
    pub(super) context: u64,
    /// The very snapshot the picture was drawn from. Undo and redo bring back the same snapshot,
    /// so a picture of a state that was shown before is shown again without drawing it. Holding
    /// the snapshot also keeps its address from being reused by another document.
    pub(super) document: std::sync::Arc<flare_document::Document>,
    /// What the frame (and its onion-skin ghosts) draws; see `Frame::signature`.
    pub(super) signature: u64,
    pub(super) view: TextureView,
    pub(super) handle: egui::TextureHandle,
}

impl CachedFrame {
    pub(super) fn bytes(&self) -> usize {
        self.view.size[0] as usize * self.view.size[1] as usize * 4
    }
}

pub(super) struct StageTexture {
    pub(super) handle: egui::TextureHandle,
    /// Which part of the stage the pixels show, so the image is drawn where it belongs.
    pub(super) view: TextureView,
    /// The onion-skin settings the texture was rendered with.
    pub(super) onion: OnionSkin,
    /// The layer its ghosts are of, when onion skin shows one.
    pub(super) ghost_layer: Option<LayerId>,
    /// (context, session revision, frame) the texture was rendered for.
    pub(super) key: (u64, u64, u32),
    /// The typed-text state it shows (see `Workspace::text_epoch`).
    pub(super) text_epoch: u64,
    /// The held drag it shows, if it is one.
    pub(super) preview: Option<u64>,
    /// How the stage was drawn: outline mode and the layers shown as outlines.
    pub(super) look: u64,
}

pub use super::tool_kind::Tool;

/// Timeline frame operations on the active layer at the current frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameOp {
    InsertFrame,
    RemoveFrame,
    InsertKeyframe,
    InsertBlankKeyframe,
    ClearKeyframe,
    ConvertToKeyframes,
}

impl FrameOp {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::InsertFrame => "insert a frame",
            Self::RemoveFrame => "remove a frame",
            Self::InsertKeyframe => "insert a keyframe",
            Self::InsertBlankKeyframe => "insert a blank keyframe",
            Self::ClearKeyframe => "clear the keyframe",
            Self::ConvertToKeyframes => "convert to keyframes",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DragMode {
    Draw,
    Move,
    /// Scaling the selection by one of its handles.
    Scale(Handle),
    /// Turning the selection about the center of its bounds (dragging outside a corner).
    Rotate,
    /// Shearing the selection by an edge handle (dragging it with Alt held).
    Skew(Handle),
    /// A selection box dragged out from empty stage: what it takes in is selected when it is let
    /// go, added to the selection with Shift.
    Marquee {
        additive: bool,
    },
}

/// Gesture in progress on the stage, in document coordinates. It is tool state only:
/// the document changes when the gesture is released.
#[derive(Clone, Copy)]
pub(super) struct Drag {
    /// The selection's Free Transform frame when the gesture began (used by scaling and
    /// skewing, along its own sides).
    pub(super) frame: Frame,
    pub(super) mode: DragMode,
    pub(super) start: Pos2,
    pub(super) current: Pos2,
}

/// What a timeline drag grabbed on a span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SpanGrab {
    /// The body: `offset` frames in from the span's first frame.
    Move { offset: u32 },
    /// The right edge.
    Resize,
    /// A clip's left edge: its start moves and its end stays, as a video editor's in point.
    TrimStart,
    /// The frames selected, `start..=last`, grabbed `offset` frames in from the first.
    Range { last: u32, offset: u32 },
}

/// A span being dragged in the timeline; the document changes when it is released.
#[derive(Clone, Copy, Debug)]
pub(super) struct SpanDrag {
    pub(super) layer: LayerId,
    pub(super) start: u32,
    pub(super) grab: SpanGrab,
    /// The frame under the pointer now.
    pub(super) frame: u32,
    /// The layer whose row the pointer is over, where a moved span lands.
    pub(super) onto: LayerId,
    /// Alt was held when it was let go: the frames are copied there, not moved.
    pub(super) copy: bool,
    /// Over the empty row under the layers: a moved keyframe lands on a new layer there.
    pub(super) below: bool,
}

/// One level of in-place symbol editing: a scratch document whose scene is the symbol's
/// timeline, with its own undo history. Leaving applies it to the parent as one edit.
pub(super) struct Context {
    pub(super) symbol: SymbolId,
    pub(super) name: String,
    pub(super) session: EditorSession,
    /// Where the symbol sits on the stage when it is edited in place (opened with a
    /// double-click on an instance); `None` when it is edited on its own.
    pub(super) place: Option<super::in_place::InPlace>,
    /// The parent's frame when the symbol was opened, given back when it is left.
    pub(super) parent_frame: u32,
}

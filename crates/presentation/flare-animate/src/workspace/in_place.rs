//! Editing a symbol in place, as a double-click on an instance does in Animate: the symbol's
//! artwork stays where the instance has it on the stage, and what is around it (the rest of the
//! parent's frame) shows faded underneath, so it can be drawn against.
//!
//! The symbol is still edited in its own coordinates, in its scratch document. What is in place
//! is the view: a placement says where the symbol's origin falls on the stage and how large one
//! of its units shows there, and the stage picture is drawn from a document made for the view,
//! which adds the parent's frame as a faded layer under the symbol's own.

use std::num::NonZeroU32;
use std::sync::Arc;

use egui::{Pos2, Rect, Vec2};
use flare_core::{InstanceId, LayerId, SymbolId, Transform2D};
use flare_document::{
    ColorEffect, Content, Document, FrameSpan, Instance, Layer, PlayMode, Playback, Scene, Symbol,
    SymbolKind,
};
use glamx::{DAffine2, DVec2};

use super::*;

/// How strongly the parent's frame shows under a symbol edited in place: faded, as Animate has
/// it, so the symbol's own artwork stands out.
pub(super) const BACKDROP_ALPHA: f32 = 0.35;

/// Where a symbol edited in place sits on the stage, and what shows around it.
#[derive(Clone)]
pub(super) struct InPlace {
    /// Where the symbol's origin falls on the stage, in stage units.
    pub(super) offset: Vec2,
    /// Stage units per unit of the symbol. A turn or a slant of the instance is left out: the
    /// symbol is drawn upright, so a tool's boxes and handles stay square to the screen.
    pub(super) scale: f32,
    /// The same in the parent's units, which differ from the stage's for a symbol inside one
    /// already edited in place: where the parent's frame goes under the symbol.
    local: (Vec2, f32),
    /// The parent's frame, frozen as a graphic symbol, and the symbols only it uses.
    backdrop: Symbol,
    extra: Vec<Symbol>,
    /// The parent's frame being shown.
    frame: u32,
    /// The last document made for the view: which scratch document it was made from, how long
    /// its faded layer runs, and the result. The stage's picture cache knows a document by its
    /// pointer, so the same one is given back until the symbol changes.
    made: Option<(Arc<Document>, u32, Arc<Document>)>,
}

impl InPlace {
    /// A stage point to the point of the symbol under it.
    pub(super) fn point_of_stage(&self, p: Pos2) -> Pos2 {
        (p - self.offset) / self.scale
    }

    /// A region of the stage, in the symbol's units.
    pub(super) fn rect_from_stage(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.point_of_stage(r.min), self.point_of_stage(r.max))
    }

    /// The document the stage is drawn from while `scratch` is edited: the symbol's own layers
    /// over the parent's frame, faded and placed so it lines up with the stage.
    pub(super) fn view_document(&mut self, scratch: &Arc<Document>, frames: u32) -> Arc<Document> {
        if let Some((from, length, made)) = &self.made
            && Arc::ptr_eq(from, scratch)
            && *length == frames
        {
            return Arc::clone(made);
        }
        let made = self
            .compose(scratch, frames)
            .map_or_else(|| Arc::clone(scratch), Arc::new);
        self.made = Some((Arc::clone(scratch), frames, Arc::clone(&made)));
        made
    }

    fn compose(&self, scratch: &Document, frames: u32) -> Option<Document> {
        let scene = scratch.scenes().first()?;
        let (offset, scale) = self.local;
        let back = DAffine2::from_scale(DVec2::splat(1.0 / f64::from(scale)))
            * DAffine2::from_translation(-DVec2::new(f64::from(offset.x), f64::from(offset.y)));
        let instance = Instance::new(
            InstanceId::new(),
            self.backdrop.id(),
            Transform2D::new(back).ok()?,
        )
        .with_playback(Playback {
            mode: PlayMode::SingleFrame,
            first_frame: self.frame,
        })
        .with_color_effect(ColorEffect::Alpha(BACKDROP_ALPHA))
        .ok()?;
        let span = FrameSpan::new(
            0,
            NonZeroU32::new(frames.max(1))?,
            Content::Instance(instance),
        );
        let mut timeline = scene.timeline().clone();
        // Layers paint from the last up, so the faded frame goes last, under everything.
        timeline
            .layers_mut()
            .push(Layer::new(LayerId::new(), "", vec![span]).ok()?);
        let mut symbols = scratch.symbols().to_vec();
        for symbol in std::iter::once(&self.backdrop).chain(&self.extra) {
            if scratch.symbol(symbol.id()).is_none() {
                symbols.push(symbol.clone());
            }
        }
        let document = Document::new(
            scratch.id(),
            scratch.frame_rate(),
            vec![Scene::new(scene.id(), scene.name(), timeline)],
            symbols,
        )
        .ok()?
        .with_stage(scratch.stage());
        Some(
            document
                .clone()
                .with_bitmaps(scratch.bitmaps().to_vec())
                .unwrap_or(document),
        )
    }
}

/// The placement of an instance's symbol from where the instance is drawn: its origin and its
/// size, upright. `None` for a matrix that has no size to edit at (scaled to nothing).
pub(super) fn placement(matrix: DAffine2) -> Option<(Vec2, f32)> {
    let size = matrix.matrix2.determinant().abs().sqrt();
    let offset = matrix.translation;
    let ok = size.is_finite() && size > 1e-6 && offset.is_finite();
    ok.then(|| (Vec2::new(offset.x as f32, offset.y as f32), size as f32))
}

impl Workspace {
    /// The placement of what is being edited, if it is edited in place.
    pub(super) fn in_place(&self) -> Option<&InPlace> {
        self.contexts.last().and_then(|c| c.place.as_ref())
    }

    /// Screen points per unit of what is being edited: the stage's, times the size a symbol
    /// edited in place has on it.
    pub(super) fn content_scale(&self, stage_scale: f32) -> f32 {
        stage_scale * self.in_place().map_or(1.0, |p| p.scale)
    }

    /// Where the point (0, 0) of what is being edited is on screen (before the view's turn),
    /// given where the stage is: the stage's corner, or a symbol's origin where the instance
    /// edited in place has it.
    pub(super) fn content_origin(&self, stage_rect: Rect, stage_scale: f32) -> Pos2 {
        let offset = self.in_place().map_or(Vec2::ZERO, |p| p.offset);
        stage_rect.min + offset * stage_scale
    }

    /// A region of the stage, in the units of what is being edited.
    pub(super) fn content_region(&self, r: Rect) -> Rect {
        self.in_place().map_or(r, |place| place.rect_from_stage(r))
    }

    /// The document the stage is drawn from: the one being edited, or for a symbol edited in
    /// place, that with the parent's frame faded under it.
    pub(super) fn stage_document(&mut self, snapshot: Arc<Document>) -> Arc<Document> {
        let frames = self.scene_frames().max(self.frame.saturating_add(1));
        match self.contexts.last_mut().and_then(|c| c.place.as_mut()) {
            Some(place) => place.view_document(&snapshot, frames),
            None => snapshot,
        }
    }

    /// Where an instance of the active document puts its symbol, and the parent's frame to
    /// show around it, for editing that symbol in place. `None` when it cannot be placed.
    pub(super) fn place_instance(&mut self, instance: InstanceId) -> Option<InPlace> {
        let scene = self.scene_id()?;
        let frame = self.frame;
        // What the stage shows now is what goes under the symbol: for a symbol inside one
        // already edited in place, that includes the faded frame around the outer one.
        let snapshot = self.active().snapshot();
        let shown = self.stage_document(snapshot);
        let matrix = flare_eval::evaluate_frame_without_camera(&shown, scene, frame)
            .ok()?
            .placed
            .iter()
            .find(|p| p.path.as_slice() == [instance])
            .map(|p| p.transform)?;
        let local = placement(matrix)?;
        // Inside a symbol already in place, the parent's units are themselves placed on the stage.
        let (offset, scale) = match self.in_place() {
            Some(outer) => (outer.offset + local.0 * outer.scale, local.1 * outer.scale),
            None => local,
        };
        let parent = shown.scenes().first()?;
        let backdrop = Symbol::new(SymbolId::new(), parent.name(), parent.timeline().clone())
            .with_kind(SymbolKind::Graphic);
        let extra = shown
            .symbols()
            .iter()
            .filter(|s| self.document().symbol(s.id()).is_none())
            .cloned()
            .collect();
        Some(InPlace {
            offset,
            scale,
            local,
            backdrop,
            extra,
            frame,
            made: None,
        })
    }
}

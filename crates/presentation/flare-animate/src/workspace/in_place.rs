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

use egui::layers::ShapeIdx;
use egui::{Pos2, Rect, Vec2};
use flare_core::{InstanceId, LayerId, SymbolId, Transform2D};
use flare_document::{
    Content, Document, FrameSpan, Instance, Layer, PlayMode, Playback, Scene, Symbol, SymbolKind,
};
use flare_ui::view::warp::{Linear, warp_painted};
use glamx::{DAffine2, DVec2};

use super::*;

/// How strongly the parent's frame shows under a symbol edited in place, in percent: faded, as
/// Animate has it, so the symbol's own artwork stands out. It is the faded layer's view opacity,
/// so the frame fades as one sheet: what overlaps in it does not show through itself.
pub(super) const BACKDROP_OPACITY: u8 = 35;

/// Where a symbol edited in place sits on the stage, and what shows around it.
#[derive(Clone)]
pub(super) struct InPlace {
    /// Where the symbol's origin falls on the stage, in stage units.
    pub(super) offset: Vec2,
    /// Stage units per unit of the symbol, on average (the square root of the area one of its
    /// squares covers): how large the symbol is painted before [`InPlace::shape`] gives it the
    /// instance's turn, mirror, stretch or slant.
    pub(super) scale: f32,
    /// The rest of the instance's matrix once its size is taken out: a turn, a mirror, a stretch
    /// or a slant. The stage paints the symbol upright and square, then maps what it painted by
    /// this about the symbol's origin, so it looks as the instance has it.
    pub(super) shape: Linear,
    /// The whole placement: a point of the symbol to the stage.
    place: DAffine2,
    /// The same in the parent's units, which differ from the stage's for a symbol inside one
    /// already edited in place: where the parent's frame goes under the symbol.
    local: DAffine2,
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
        let at = self
            .place
            .inverse()
            .transform_point2(DVec2::new(f64::from(p.x), f64::from(p.y)));
        Pos2::new(at.x as f32, at.y as f32)
    }

    /// A region of the stage, in the symbol's units: the box round its corners there.
    pub(super) fn rect_from_stage(&self, r: Rect) -> Rect {
        let corners = [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ];
        Rect::from_points(&corners.map(|p| self.point_of_stage(p)))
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
        let back = self.local.inverse();
        let instance = Instance::new(
            InstanceId::new(),
            self.backdrop.id(),
            Transform2D::new(back).ok()?,
        )
        .with_playback(Playback {
            mode: PlayMode::SingleFrame,
            first_frame: self.frame,
        });
        let span = FrameSpan::new(
            0,
            NonZeroU32::new(frames.max(1))?,
            Content::Instance(instance),
        );
        let mut timeline = scene.timeline().clone();
        // Layers paint from the last up, so the faded frame goes last, under everything.
        timeline.layers_mut().push(
            Layer::new(LayerId::new(), "", vec![span])
                .ok()?
                .with_view_opacity(BACKDROP_OPACITY),
        );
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

/// The placement of an instance's symbol from where the instance is drawn: its origin, its
/// size, and the turn, mirror, stretch or slant left once the size is taken out. `None` for a
/// matrix that has no size to edit at (scaled to nothing).
pub(super) fn placement(matrix: DAffine2) -> Option<(Vec2, f32, Linear)> {
    let size = matrix.matrix2.determinant().abs().sqrt();
    let offset = matrix.translation;
    let ok = size.is_finite() && size > 1e-6 && offset.is_finite() && matrix.is_finite();
    let (x, y) = (matrix.matrix2.x_axis / size, matrix.matrix2.y_axis / size);
    let shape = Linear {
        x: Vec2::new(x.x as f32, x.y as f32),
        y: Vec2::new(y.x as f32, y.y as f32),
    };
    ok.then(|| {
        (
            Vec2::new(offset.x as f32, offset.y as f32),
            size as f32,
            shape,
        )
    })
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
        // Inside a symbol already in place, the parent's units are themselves placed on the stage.
        let place = self.in_place().map_or(matrix, |outer| outer.place * matrix);
        let (offset, scale, shape) = placement(place)?;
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
            shape,
            place,
            local: matrix,
            backdrop,
            extra,
            frame,
            made: None,
        })
    }
}

/// What a symbol edited in place painted this pass, to be given the instance's shape: the
/// stage picture, and everything from the tools' overlays on.
#[derive(Clone, Copy)]
pub(super) struct ContentPaint {
    layer: egui::LayerId,
    texture: (ShapeIdx, ShapeIdx),
    overlays: ShapeIdx,
    pivot: Pos2,
    shape: Linear,
}

impl InPlace {
    /// A point of the stage to the symbol, for [`content_point`].
    pub(super) fn stage_to_symbol(&self) -> DAffine2 {
        self.place.inverse()
    }
}

/// A stage point to the point of what is edited under it, given [`InPlace::stage_to_symbol`].
pub(super) fn content_point(from_stage: Option<DAffine2>, at: Pos2) -> Pos2 {
    from_stage.map_or(at, |back| {
        let p = back.transform_point2(DVec2::new(f64::from(at.x), f64::from(at.y)));
        Pos2::new(p.x as f32, p.y as f32)
    })
}

impl Workspace {
    /// Notes what was painted of a symbol edited in place with a turn, mirror, stretch or slant
    /// (`texture`, and everything from now on), for [`Self::warp_content_paint`].
    pub(super) fn mark_content_paint(
        &mut self,
        ctx: &egui::Context,
        layer: egui::LayerId,
        texture: (ShapeIdx, ShapeIdx),
        pivot: Pos2,
    ) {
        self.content_paint = self
            .in_place()
            .map(|p| p.shape)
            .filter(|shape| !shape.is_identity())
            .map(|shape| ContentPaint {
                layer,
                texture,
                overlays: flare_ui::view::turn::painted_so_far(ctx, layer),
                pivot,
                shape,
            });
    }

    /// Gives what was noted by [`Self::mark_content_paint`] the instance's shape, about the
    /// symbol's origin, before the view's own turn.
    pub(super) fn warp_content_paint(&mut self, ctx: &egui::Context, layer: egui::LayerId) {
        let Some(paint) = self.content_paint.take().filter(|p| p.layer == layer) else {
            return;
        };
        let end = flare_ui::view::turn::painted_so_far(ctx, layer);
        for range in [paint.texture, (paint.overlays, end)] {
            warp_painted(ctx, layer, range, paint.pivot, paint.shape);
        }
    }
}

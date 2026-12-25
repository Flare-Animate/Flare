//! How a selection looks on the stage, as in Animate: a drawing object, a group, an instance or a
//! picture has the blue box around it, and simple drawing (merged, whose lines the Selection
//! bends) is covered with a fine grid of dots where it has ink instead, so the two are told apart
//! at a glance.
//!
//! The dots come from a small picture of the selected drawing alone, one pixel a dot
//! (`flare_render::ink_mask`), made again only when the document, the selection, the playhead or
//! the zoom changes, and bounded in size so a huge drawing seen up close gets sparser dots rather
//! than a slow frame.

use egui::{Color32, Pos2, Rect, Vec2};
use flare_document::Content;
use flare_tools::ops::{self, SpanRef};

use super::*;

/// Screen points between two dots.
const DOT_STEP: f32 = 4.0;
/// The most cells of the grid looked at for dots.
const MAX_CELLS: f64 = 160_000.0;

/// What the stage draws for the selection: boxes around what is not simple drawing, and dots,
/// in stage units, on what is.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SelectionLook {
    pub(super) boxes: Vec<Rect>,
    pub(super) dots: Vec<Pos2>,
}

/// A look with the selection stamp and the zoom (as bits) it was made for.
pub(super) type CachedLook = (((u64, u64, u64), u32), SelectionLook);

impl Workspace {
    /// The look of the selection at `scale` screen points a stage unit.
    pub(super) fn selection_look(&self, scale: f32) -> SelectionLook {
        let spans = self.selection_all();
        let stamp = (self.spans_stamp(&spans), scale.to_bits());
        if let Some((cached, look)) = &*self.selection_look_cache.borrow()
            && *cached == stamp
        {
            return look.clone();
        }
        let look = self.make_selection_look(&spans, scale);
        *self.selection_look_cache.borrow_mut() = Some((stamp, look.clone()));
        look
    }

    fn make_selection_look(&self, spans: &[SpanRef], scale: f32) -> SelectionLook {
        let Some(scene) = self.scene_id() else {
            return SelectionLook::default();
        };
        let (merged, others): (Vec<SpanRef>, Vec<SpanRef>) = spans
            .iter()
            .partition(|at| self.is_simple_drawing(scene, **at));
        let boxes = if merged.is_empty() {
            self.selection_rects()
        } else {
            ops::spans_bounds_at(self.document(), scene, &others, self.frame)
        };
        SelectionLook {
            boxes,
            dots: self.drawing_dots(scene, &merged, scale),
        }
    }

    /// Whether `at` is a shape of the layer's simple drawing.
    pub(super) fn is_simple_drawing(&self, scene: flare_core::SceneId, at: SpanRef) -> bool {
        matches!(
            ops::find_element(self.document(), scene, at),
            Some(Content::Shape(shape)) if shape.is_merged()
        )
    }

    /// The dots over the ink of the simple drawing `merged`, in stage units.
    fn drawing_dots(
        &self,
        scene: flare_core::SceneId,
        merged: &[SpanRef],
        scale: f32,
    ) -> Vec<Pos2> {
        if merged.is_empty() || !(scale.is_finite() && scale > 0.0) {
            return Vec::new();
        }
        let document = self.document();
        let Ok(frame) = flare_eval::evaluate_frame_without_camera(document, scene, self.frame)
        else {
            return Vec::new();
        };
        let shapes: Vec<_> = frame
            .shapes
            .iter()
            .filter(|drawn| {
                ops::locate_hit(document, scene, self.frame, drawn)
                    .is_some_and(|at| merged.contains(&at))
            })
            .cloned()
            .collect();
        let alone = flare_eval::Frame {
            placed: Vec::new(),
            shapes,
            bitmaps: Vec::new(),
            clips: frame.clips.clone(),
            warnings: Vec::new(),
            effects: Vec::new(),
        };
        let Some(area) = flare_render::ink_bounds(&alone, 0) else {
            return Vec::new();
        };
        let (columns, rows) = grid(area.width, area.height, f64::from(DOT_STEP / scale));
        let Ok(mask) = flare_render::ink_mask(&alone, 0, &area, columns, rows) else {
            return Vec::new();
        };
        let (cell_x, cell_y) = (
            area.width / f64::from(columns),
            area.height / f64::from(rows),
        );
        mask.iter()
            .enumerate()
            .filter(|(_, inked)| **inked)
            .map(|(i, _)| {
                let (column, row) = (i as u32 % columns, i as u32 / columns);
                Pos2::new(
                    (area.x + (f64::from(column) + 0.5) * cell_x) as f32,
                    (area.y + (f64::from(row) + 0.5) * cell_y) as f32,
                )
            })
            .collect()
    }
}

/// The columns and rows of dots over a `width` by `height` area, `step` apart, made sparser
/// when they would be more than [`MAX_CELLS`]. At least one of each.
pub(super) fn grid(width: f64, height: f64, step: f64) -> (u32, u32) {
    let step = if step.is_finite() && step > 0.0 {
        step
    } else {
        1.0
    };
    let (mut columns, mut rows) = ((width / step).ceil(), (height / step).ceil());
    let cells = columns * rows;
    if cells > MAX_CELLS {
        let thin = (cells / MAX_CELLS).sqrt();
        columns = (columns / thin).floor();
        rows = (rows / thin).floor();
    }
    let side = |n: f64| {
        if n.is_finite() {
            n.clamp(1.0, 4096.0) as u32
        } else {
            1
        }
    };
    (side(columns), side(rows))
}

/// Paints `dots` (stage units, moved by `moving`) as Animate's selected drawing looks: small
/// white dots, each with a dark one beside it so they show on white too, in one mesh.
pub(super) fn paint_dots(
    painter: &egui::Painter,
    dots: &[Pos2],
    moving: Vec2,
    to_screen: impl Fn(Pos2) -> Pos2,
) {
    if dots.is_empty() {
        return;
    }
    let clip = painter.clip_rect();
    let mut mesh = egui::Mesh::default();
    let dark = Color32::from_black_alpha(150);
    for dot in dots {
        let at = to_screen(*dot + moving);
        if !clip.contains(at) {
            continue;
        }
        let shade = Rect::from_min_size(at + Vec2::splat(0.25), Vec2::splat(1.5));
        mesh.add_colored_rect(shade, dark);
        mesh.add_colored_rect(Rect::from_center_size(at, Vec2::splat(1.5)), Color32::WHITE);
    }
    painter.add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
#[path = "selection_look_tests.rs"]
mod tests;

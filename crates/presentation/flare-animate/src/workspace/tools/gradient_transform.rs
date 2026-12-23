//! Gradient Transform in the workspace: a click selects a shape with a gradient or a picture fill,
//! and its handles show where the fill lies (a gradient's two ends, a radial one's centre and edge
//! point, a picture's origin). A press on a handle and a drag moves it, the fill being redrawn with
//! the very batch the release commits, so what is let go is what was shown; one undo step. The
//! geometry is `flare_tools::gradient_transform`.

use std::sync::Arc;

use egui::{Color32, Painter, Pos2, Stroke, Ui};
use flare_core::DocumentPoint;
use flare_document::Document;
use flare_tools::gradient_transform::{self as gt, GradientTransformError, Handle};
use flare_ui::theme;

use crate::workspace::drag_preview::{HeldPreview, PreviewKey};
use crate::workspace::*;

/// How close, in stage units, a press must be to a handle to take hold of it.
const GRAB_REACH: f64 = 8.0;
/// The half-size of a handle's mark on the stage, in screen pixels.
const MARK: f32 = 4.0;

/// What the Gradient Transform tool is doing.
#[derive(Default)]
pub(in crate::workspace) struct GradientState {
    /// The handle held and the element it belongs to, while a press is on one.
    grab: Option<(Handle, SpanRef)>,
    /// A press being dragged: where it began and where the pointer is, on the stage.
    drag: Option<(Pos2, Pos2)>,
    /// The document a held drag would leave, with the drag it was made for.
    preview: Option<HeldPreview>,
}

fn stage(p: Pos2) -> Option<DocumentPoint> {
    DocumentPoint::new(f64::from(p.x), f64::from(p.y)).ok()
}

impl Workspace {
    pub(in crate::workspace) fn gradient_transform_held(&self) -> bool {
        self.springs.gradient_transform.drag.is_some()
    }

    /// The element the tool works on: the first selected one.
    fn gradient_target(&self) -> Option<SpanRef> {
        let scene = self.scene_id()?;
        self.selection_all()
            .into_iter()
            .find(|at| !gt::handles(self.document(), scene, *at).is_empty())
    }

    /// Starts a press at `point` with the tool in hand: on a handle it takes hold of it. The
    /// handles of the selected shape come first; failing that, a shape under the pointer is
    /// picked and its handle taken at once, so one press both selects and moves a gradient.
    /// Elsewhere it selects the shape under the pointer, if that has a fill to transform.
    pub(in crate::workspace) fn begin_gradient_transform(&mut self, point: Pos2) {
        if self.tool != Tool::GradientTransform {
            return;
        }
        let Some(scene) = self.scene_id() else {
            return;
        };
        let hit = self.hit(point);
        if let Some(p) = stage(point) {
            let grab = [self.gradient_target(), hit]
                .into_iter()
                .flatten()
                .find_map(|at| {
                    gt::handles(self.document(), scene, at)
                        .into_iter()
                        .find(|(_, h)| (*h - p.as_vec()).length() <= GRAB_REACH)
                        .map(|(handle, _)| (at, handle))
                });
            if let Some((at, handle)) = grab {
                self.selected = Some(at);
                self.also_selected.clear();
                self.springs.gradient_transform.grab = Some((handle, at));
                self.springs.gradient_transform.drag = Some((point, point));
                return;
            }
        }
        if let Some(at) = hit
            && !gt::handles(self.document(), scene, at).is_empty()
        {
            self.selected = Some(at);
            self.also_selected.clear();
        }
    }

    pub(in crate::workspace) fn update_gradient_transform(&mut self, point: Pos2) {
        if let Some((_, to)) = &mut self.springs.gradient_transform.drag {
            *to = point;
        }
    }

    /// Drops a press without committing it.
    pub(in crate::workspace) fn cancel_gradient_transform(&mut self) -> bool {
        self.springs.gradient_transform.preview = None;
        self.springs.gradient_transform.grab = None;
        self.springs.gradient_transform.drag.take().is_some()
    }

    /// Commits a drag of a handle as one undo step, unless it was cancelled or did not move.
    pub(in crate::workspace) fn end_gradient_transform(&mut self, cancelled: bool) {
        self.springs.gradient_transform.preview = None;
        let grab = self.springs.gradient_transform.grab.take();
        let Some((from, to)) = self.springs.gradient_transform.drag.take() else {
            return;
        };
        let Some((handle, at)) = grab else {
            return;
        };
        if cancelled || from == to {
            return;
        }
        match self.gradient_commands(handle, at, to) {
            Ok(commands) => self.run_batch(commands, "move gradient handle"),
            Err(error) => {
                let text = refusal(self, &error);
                self.report(text);
            }
        }
    }

    fn gradient_commands(
        &self,
        handle: Handle,
        at: SpanRef,
        to: Pos2,
    ) -> Result<Vec<flare_commands::Command>, GradientTransformError> {
        let scene = self.scene_id().ok_or(GradientTransformError::NoFill)?;
        let to = stage(to).ok_or(GradientTransformError::NoFill)?;
        gt::move_handle(self.document(), scene, at, handle, to)
    }

    /// The document to draw the stage from while a handle is held, with a stamp that tells one held
    /// state from another; `None` when nothing is held or the drag changes nothing.
    pub(in crate::workspace) fn gradient_transform_preview(
        &mut self,
    ) -> Option<(u64, Arc<Document>)> {
        let (from, to) = self
            .springs
            .gradient_transform
            .drag
            .filter(|(a, b)| a != b)?;
        let (handle, at) = self.springs.gradient_transform.grab?;
        let key = PreviewKey::GradientTransform {
            context: self.context_serial,
            revision: self.active().revision(),
            frame: self.frame,
            from,
            to,
        };
        if let Some(kept) = self
            .springs
            .gradient_transform
            .preview
            .as_ref()
            .and_then(|p| p.matching(&key))
        {
            return Some(kept);
        }
        let document = self
            .gradient_commands(handle, at, to)
            .ok()
            .and_then(|commands| flare_commands::apply_all(self.document(), commands).ok())
            .flatten()
            .map(Arc::new);
        let stamp = self.drag_preview.next_stamp();
        self.springs.gradient_transform.preview = document.map(|document| HeldPreview {
            key,
            stamp,
            document,
        });
        self.springs
            .gradient_transform
            .preview
            .as_ref()
            .map(|p| (p.stamp, Arc::clone(&p.document)))
    }

    /// The handles of the selected fill, drawn over the stage: circles for a gradient's ends, a
    /// square for a picture's origin, and the line between a gradient's two ends.
    pub(in crate::workspace) fn draw_gradient_transform(
        &self,
        painter: &Painter,
        to_screen: impl Fn(Pos2) -> Pos2,
    ) {
        if self.tool != Tool::GradientTransform {
            return;
        }
        let (Some(at), Some(scene)) = (self.gradient_target(), self.scene_id()) else {
            return;
        };
        let handles = gt::handles(self.document(), scene, at);
        let screen: Vec<(Handle, Pos2)> = handles
            .into_iter()
            .map(|(handle, p)| (handle, to_screen(Pos2::new(p.x as f32, p.y as f32))))
            .collect();
        if let [(Handle::Start, a), (Handle::End, b)] = screen.as_slice() {
            painter.line_segment([*a, *b], Stroke::new(1.0, Color32::BLACK));
        }
        for (handle, centre) in screen {
            match handle {
                Handle::Picture => {
                    let rect =
                        egui::Rect::from_center_size(centre, egui::vec2(MARK * 2.0, MARK * 2.0));
                    painter.rect(
                        rect,
                        0.0,
                        Color32::WHITE,
                        Stroke::new(1.5, Color32::BLACK),
                        egui::StrokeKind::Middle,
                    );
                }
                _ => {
                    painter.circle(
                        centre,
                        MARK,
                        Color32::WHITE,
                        Stroke::new(1.5, Color32::BLACK),
                    );
                }
            }
        }
    }

    /// The tool's hint in Properties: it has no settings.
    pub(in crate::workspace) fn gradient_transform_options(&mut self, ui: &mut Ui) {
        let hint = tr!(self, "tools-gradient-transform-hint");
        ui.label(egui::RichText::new(hint).color(theme::text_dim()));
    }
}

/// A message for a refused handle move, in the interface's words.
fn refusal(workspace: &Workspace, error: &GradientTransformError) -> String {
    match error {
        GradientTransformError::NoFill => tr!(workspace, "gt-no-fill"),
        GradientTransformError::SamePoint => tr!(workspace, "gt-same-point"),
        GradientTransformError::NotPicture => tr!(workspace, "gt-not-picture"),
    }
}

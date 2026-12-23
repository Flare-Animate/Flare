//! Asset Warp in the workspace: a click on the stage places a pin on the selected shape or bitmap
//! (or the one on the layer drawn on), a drag takes hold of the pin under where it began or places
//! one there and moves it, and Delete takes the chosen pin away. The stage shows the element bent
//! while a pin is held, made with the very batch the release commits, so what is let go is what
//! was shown; each change is one undo step. The pins themselves are `flare_tools::warp`.

use std::sync::Arc;

use egui::{Color32, Painter, Pos2, Stroke, Ui};
use flare_core::DocumentPoint;
use flare_document::WarpError;
use flare_document::{Content, Document};
use flare_tools::warp::{self, WarpToolError};

use crate::workspace::drag_preview::{HeldPreview, PreviewKey};
use crate::workspace::*;

/// How close, in stage units, a press must be to a pin to take hold of it.
const GRAB_REACH: f64 = 8.0;
/// The radius of a pin's dot on the stage, in screen pixels.
const PIN_RADIUS: f32 = 4.0;

/// What the Asset Warp tool is doing.
#[derive(Default)]
pub(in crate::workspace) struct WarpState {
    /// A press being dragged: where it began and where the pointer is, on the stage.
    drag: Option<(Pos2, Pos2)>,
    /// The element and the pin the last press took hold of or placed; Delete takes that pin away.
    pub(in crate::workspace) selected: Option<(SpanRef, usize)>,
    /// The document a held drag would leave, with the drag it was made for.
    preview: Option<HeldPreview>,
}

fn stage(p: Pos2) -> Option<DocumentPoint> {
    DocumentPoint::new(f64::from(p.x), f64::from(p.y)).ok()
}

/// A message for a refused pin edit, in the interface's words.
fn refusal(workspace: &Workspace, error: &WarpToolError) -> String {
    match error {
        WarpToolError::NothingSelected => tr!(workspace, "warp-err-nothing"),
        WarpToolError::NotWarpable => tr!(workspace, "warp-err-not-warpable"),
        WarpToolError::NoBounds => tr!(workspace, "warp-err-no-bounds"),
        WarpToolError::OutsideElement { .. } => tr!(workspace, "warp-err-outside"),
        WarpToolError::Warp(WarpError::TooManyPins(_)) => tr!(workspace, "warp-err-too-many-pins"),
        WarpToolError::Warp(WarpError::NoSuchPin(_)) => tr!(workspace, "warp-err-no-pin"),
        WarpToolError::Warp(_) => tr!(workspace, "warp-err-too-many-points"),
    }
}

impl Workspace {
    pub(in crate::workspace) fn asset_warp_held(&self) -> bool {
        self.springs.asset_warp.drag.is_some()
    }

    /// Starts a press at `point` with the Asset Warp tool in hand.
    pub(in crate::workspace) fn begin_asset_warp(&mut self, point: Pos2) {
        if self.tool == Tool::AssetWarp {
            self.springs.asset_warp.drag = Some((point, point));
        }
    }

    pub(in crate::workspace) fn update_asset_warp(&mut self, point: Pos2) {
        if let Some((_, to)) = &mut self.springs.asset_warp.drag {
            *to = point;
        }
    }

    /// Drops a press without committing it.
    pub(in crate::workspace) fn cancel_asset_warp(&mut self) -> bool {
        self.springs.asset_warp.preview = None;
        self.springs.asset_warp.drag.take().is_some()
    }

    /// Commits the press as one undo step, unless it was cancelled: a click places a pin, a drag
    /// moves one. A press with nothing warpable to act on does nothing.
    pub(in crate::workspace) fn end_asset_warp(&mut self, cancelled: bool) {
        self.springs.asset_warp.preview = None;
        let Some((from, to)) = self.springs.asset_warp.drag.take() else {
            return;
        };
        if cancelled {
            return;
        }
        match self.asset_warp_commands(from, to) {
            Ok(Some((commands, at, index))) => {
                self.springs.asset_warp.selected = Some((at, index));
                if !commands.is_empty() {
                    self.run_batch(commands, "warp the shape");
                }
            }
            Ok(None) => {}
            Err(error) => {
                let text = refusal(self, &error);
                self.report(text);
            }
        }
    }

    /// The element a pin edit works on: the first warpable element selected, or else the bottom
    /// element of the keyframe on the layer drawn on at the current frame.
    fn asset_warp_target(&self) -> Option<SpanRef> {
        let scene = self.scene_id()?;
        let document = self.document();
        let warpable = |at: &SpanRef| {
            matches!(
                ops::find_element(document, scene, *at),
                Some(Content::Shape(_) | Content::Bitmap(_))
            )
        };
        if let Some(at) = self.selection_all().into_iter().find(warpable) {
            return Some(at);
        }
        warp::element_at(document, scene, self.active_layer_id()?, self.frame)
    }

    /// The batch a press from `from` to `to` stands for, the element it works on and the pin it
    /// moves or places. A click on a pin only selects it; `None` when there is nothing to warp.
    #[allow(clippy::type_complexity)]
    fn asset_warp_commands(
        &self,
        from: Pos2,
        to: Pos2,
    ) -> Result<Option<(Vec<flare_commands::Command>, SpanRef, usize)>, WarpToolError> {
        let Some(at) = self.asset_warp_target() else {
            return Ok(None);
        };
        let scene = self.scene_id().ok_or(WarpToolError::NothingSelected)?;
        let document = self.document();
        let (from_doc, to_doc) = (
            stage(from).ok_or(WarpToolError::NotWarpable)?,
            stage(to).ok_or(WarpToolError::NotWarpable)?,
        );
        if from == to
            && let Some(index) = warp::nearest_pin(document, scene, at, from_doc, GRAB_REACH)
        {
            return Ok(Some((Vec::new(), at, index)));
        }
        let (commands, index) = warp::drag_pin(document, scene, at, from_doc, to_doc, GRAB_REACH)?;
        Ok(Some((commands, at, index)))
    }

    /// The document to draw the stage from while a press is held, with a stamp that tells one
    /// held state from another; `None` when nothing is held or the press changes nothing.
    pub(in crate::workspace) fn asset_warp_preview(&mut self) -> Option<(u64, Arc<Document>)> {
        let (from, to) = self.springs.asset_warp.drag.filter(|(a, b)| a != b)?;
        let key = PreviewKey::AssetWarp {
            context: self.context_serial,
            revision: self.active().revision(),
            frame: self.frame,
            from,
            to,
        };
        if let Some(kept) = self
            .springs
            .asset_warp
            .preview
            .as_ref()
            .and_then(|p| p.matching(&key))
        {
            return Some(kept);
        }
        let document = self
            .asset_warp_commands(from, to)
            .ok()
            .flatten()
            .and_then(|(commands, _, _)| flare_commands::apply_all(self.document(), commands).ok())
            .flatten()
            .map(Arc::new);
        let stamp = self.drag_preview.next_stamp();
        self.springs.asset_warp.preview = document.map(|document| HeldPreview {
            key,
            stamp,
            document,
        });
        self.springs
            .asset_warp
            .preview
            .as_ref()
            .map(|p| (p.stamp, Arc::clone(&p.document)))
    }

    /// Delete while a pin is chosen takes that pin away and says so; `false` when no pin is chosen,
    /// so Delete takes the selection as it does elsewhere.
    pub(in crate::workspace) fn asset_warp_remove_selected(&mut self) -> bool {
        if self.tool != Tool::AssetWarp {
            return false;
        }
        let Some((at, index)) = self.springs.asset_warp.selected.take() else {
            return false;
        };
        let Some(scene) = self.scene_id() else {
            return false;
        };
        match warp::remove_pin(self.document(), scene, &[at], index) {
            Ok(commands) => self.run_batch(commands, "remove the pin"),
            Err(error) => {
                let text = refusal(self, &error);
                self.report(text);
            }
        }
        true
    }

    /// The pins of the element the tool works on, drawn over the stage; the chosen one is ringed.
    pub(in crate::workspace) fn draw_asset_warp(
        &self,
        painter: &Painter,
        to_screen: impl Fn(Pos2) -> Pos2,
    ) {
        if self.tool != Tool::AssetWarp {
            return;
        }
        let (Some(at), Some(scene)) = (self.asset_warp_target(), self.scene_id()) else {
            return;
        };
        let chosen = self
            .springs
            .asset_warp
            .selected
            .filter(|(sel, _)| *sel == at)
            .map(|(_, index)| index);
        for (index, p) in warp::stage_pins(self.document(), scene, at) {
            let centre = to_screen(Pos2::new(p.x as f32, p.y as f32));
            let ring = if chosen == Some(index) {
                Color32::from_rgb(255, 170, 0)
            } else {
                Color32::BLACK
            };
            painter.circle(centre, PIN_RADIUS, Color32::WHITE, Stroke::new(1.5, ring));
        }
    }

    /// The Asset Warp's controls in Properties: how it is used, since it has no settings.
    pub(in crate::workspace) fn asset_warp_options(&mut self, ui: &mut Ui) {
        let hint = tr!(self, "tools-warp-hint");
        ui.label(egui::RichText::new(hint).color(flare_ui::theme::text_dim()));
    }
}

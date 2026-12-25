//! The selection following a move, scale, rotate or skew drag while the button is held.
//!
//! The stage is drawn from the document the drag would leave if it were let go now, made with
//! the very batch the release commits, so the artwork moves with the handles and what is let go
//! is what was shown. The copy is never put in the history: only the release makes an undo step.

use std::sync::Arc;

use egui::{Pos2, Vec2};
use flare_commands::Command;
use glamx::{DAffine2, DVec2};

use super::*;

/// What a move or transform drag does to the selection if it is let go now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum DragEdit {
    /// Moved by this much, in stage units.
    Move(Vec2),
    /// Mapped through this matrix, in stage coordinates.
    Transform(DAffine2),
}

/// What a held drag's preview was made from. It is compared by value, not hashed: a hash could
/// collide and show, then commit, the picture of one held state for another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PreviewKey {
    Anchor {
        context: u64,
        revision: u64,
        drag: anchors::AnchorDrag,
        corner: bool,
    },
    Drag {
        context: u64,
        revision: u64,
        edit: DragEdit,
    },
    Magnet {
        context: u64,
        revision: u64,
        frame: u32,
        from: Pos2,
        to: Pos2,
        radius: f32,
    },
    EdgeBend {
        context: u64,
        revision: u64,
        frame: u32,
        from: Pos2,
        to: Pos2,
    },
    AssetWarp {
        context: u64,
        revision: u64,
        frame: u32,
        from: Pos2,
        to: Pos2,
    },
    Width {
        context: u64,
        revision: u64,
        frame: u32,
        from: Pos2,
        to: Pos2,
    },
    GradientTransform {
        context: u64,
        revision: u64,
        frame: u32,
        from: Pos2,
        to: Pos2,
    },
    Warp {
        context: u64,
        revision: u64,
        frame: u32,
        index: usize,
        from: Pos2,
        to: Pos2,
    },
    /// An Envelope or Distort handle held: which handle, where the drag began and is now, and
    /// whether Shift tapers it. The revision stands for the mesh the drag started from.
    Bend {
        context: u64,
        revision: u64,
        index: usize,
        from: Pos2,
        to: Pos2,
        taper: bool,
    },
    /// A layer effect setting held in the Effects panel; `serial` numbers each held value.
    Effects {
        context: u64,
        revision: u64,
        serial: u64,
    },
}

/// The document a held drag would leave, kept while the drag stays where it is, with the stamp
/// the stage's render cache knows it by.
pub(super) struct HeldPreview {
    pub(super) key: PreviewKey,
    pub(super) stamp: u64,
    pub(super) document: Arc<Document>,
}

impl HeldPreview {
    /// The kept document, if it was made from `key`.
    pub(super) fn matching(&self, key: &PreviewKey) -> Option<(u64, Arc<Document>)> {
        (self.key == *key).then(|| (self.stamp, Arc::clone(&self.document)))
    }
}

/// The preview of a move or transform drag, and the numbering every held preview's stamp comes
/// from, so two previews never share a stamp and the render cache never mixes their pictures.
#[derive(Default)]
pub(super) struct DragPreviews {
    pub(super) held: Option<HeldPreview>,
    serial: u64,
}

impl DragPreviews {
    /// A stamp no preview made before has had.
    pub(super) fn next_stamp(&mut self) -> u64 {
        self.serial = self.serial.wrapping_add(1);
        self.serial
    }
}

impl Workspace {
    /// What `drag` does to the selection if it is let go now; `None` for a drag that draws a
    /// shape, and for a scale, rotation or skew that would change nothing.
    pub(super) fn drag_edit(&self, drag: &Drag) -> Option<DragEdit> {
        match drag.mode {
            DragMode::Draw | DragMode::Marquee { .. } => None,
            DragMode::Move => Some(DragEdit::Move(self.snapped_move(self.move_delta(drag)).0)),
            DragMode::Scale(handle) => drag
                .frame
                .scale_matrix(handle, drag.current, self.uniform_scale)
                .map(DragEdit::Transform),
            DragMode::Rotate | DragMode::Skew(_) => self.drag_matrix(drag).map(DragEdit::Transform),
        }
    }

    /// How far a move drag has carried the selection, in stage units: the pointer's travel,
    /// rounded to the grid when the grid snaps. Snap Align then corrects it (`snapped_move`).
    pub(super) fn move_delta(&self, drag: &Drag) -> Vec2 {
        let delta = drag.current - drag.start;
        if self.display.snap_to_grid {
            guides::snap_within(
                delta.to_pos2(),
                self.display.grid_size,
                self.display.grid_reach,
                self.stage_scale(),
            )
            .to_vec2()
        } else {
            delta
        }
    }

    /// Commits `edit` to the selection as one undo step.
    pub(super) fn commit_drag_edit(&mut self, edit: DragEdit) {
        match edit {
            DragEdit::Move(delta) => self.move_selection(delta),
            DragEdit::Transform(matrix) => self.apply_to_selection(matrix),
        }
    }

    /// The batch that `edit` stands for, or `None` when it would change nothing.
    fn drag_edit_commands(&self, edit: DragEdit) -> Option<Vec<Command>> {
        let scene = self.scene_id()?;
        let selection = self.selection_all();
        match edit {
            DragEdit::Move(delta) => {
                let delta = DVec2::new(f64::from(delta.x), f64::from(delta.y));
                ops::translate_many_at(self.document(), scene, &selection, self.frame, delta)
                    .map(|(commands, _)| commands)
            }
            DragEdit::Transform(matrix) => {
                ops::transform_many_at(self.document(), scene, &selection, self.frame, matrix)
                    .map(|(commands, _)| commands)
            }
        }
    }

    /// The document to draw the stage from while a move or transform drag is held, with a stamp
    /// that tells one held state from another, or `None` when the stage shows the document as it
    /// is. A batch that would be refused previews nothing; the release reports why.
    ///
    /// Making the copy costs what the release costs (a move of 100 spans in a 5 000-layer
    /// document is 0.5 ms, see docs/PERFORMANCE.md) and is redone only when the drag moves.
    pub(super) fn previewed_document(&mut self) -> Option<(u64, Arc<Document>)> {
        if self.effects.held.is_some() {
            return self.effects_preview();
        }
        if self.edge_bend_held() {
            return self.edge_bend_preview();
        }
        if self.magnet_held() {
            return self.magnet_preview();
        }
        if self.tool == Tool::Subselection
            && !self.drag_cancelled
            && let Some(drag) = self.anchor_drag
            && drag.from != drag.to
        {
            // Alt turns a smooth point into a corner, so it is part of what is shown.
            let corner = self.skew_modifier;
            let key = PreviewKey::Anchor {
                context: self.context_serial,
                revision: self.active().revision(),
                drag,
                corner,
            };
            return self.cached_drag_preview(key, |ws| ws.anchor_commands(drag, corner));
        }
        if self.asset_warp_held() {
            return self.asset_warp_preview();
        }
        if self.width_held() {
            return self.width_preview();
        }
        if self.gradient_transform_held() {
            return self.gradient_transform_preview();
        }
        if self.warp_held() {
            return self.warp_preview();
        }
        if self.bend_held() {
            return self.bend_preview();
        }
        let edit = self
            .drag
            .filter(|_| !self.drag_cancelled)
            .and_then(|drag| self.drag_edit(&drag))
            .filter(|edit| *edit != DragEdit::Move(Vec2::ZERO));
        let Some(edit) = edit else {
            self.drag_preview.held = None;
            return None;
        };
        let key = PreviewKey::Drag {
            context: self.context_serial,
            revision: self.active().revision(),
            edit,
        };
        self.cached_drag_preview(key, |ws| ws.drag_edit_commands(edit))
    }

    fn cached_drag_preview(
        &mut self,
        key: PreviewKey,
        commands: impl FnOnce(&Self) -> Option<Vec<Command>>,
    ) -> Option<(u64, Arc<Document>)> {
        if let Some(kept) = self
            .drag_preview
            .held
            .as_ref()
            .and_then(|p| p.matching(&key))
        {
            return Some(kept);
        }
        let document = commands(self)
            .and_then(|commands| flare_commands::apply_all(self.document(), commands).ok())
            .flatten()
            .map(Arc::new);
        let stamp = self.drag_preview.next_stamp();
        self.drag_preview.held = document.map(|document| HeldPreview {
            key,
            stamp,
            document,
        });
        self.drag_preview
            .held
            .as_ref()
            .map(|p| (p.stamp, Arc::clone(&p.document)))
    }

    /// The selection box being dragged out from empty stage, if one is.
    pub(super) fn draw_marquee(&self, painter: &egui::Painter, to_screen: &impl Fn(Pos2) -> Pos2) {
        if let Some(drag) = self
            .drag
            .filter(|d| matches!(d.mode, DragMode::Marquee { .. }))
        {
            let rect = egui::Rect::from_two_pos(to_screen(drag.start), to_screen(drag.current));
            let accent = flare_ui::theme::accent();
            painter.rect_filled(rect, 0.0, accent.gamma_multiply(0.12));
            painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.0, accent),
                egui::StrokeKind::Middle,
            );
        }
    }
}

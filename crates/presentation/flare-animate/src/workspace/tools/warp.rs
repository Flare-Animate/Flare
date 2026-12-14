//! Asset Warp and Bend Line in the workspace: a click on artwork puts a grid or a bend line on
//! it, and dragging the points bends it (`flare_tools::deformer`). The drawing stays vector.
//!
//! A deformer goes on the symbol instance clicked, so it follows the instance; a drawing that is
//! not a symbol is made one first, as Convert to Symbol would, so the parts of a drawing bend as
//! one. With "the whole keyframe" on, it goes on the keyframe instead and bends everything the
//! keyframe holds, a character of many symbols included. A click on a frame the artwork is only
//! held on (or tweened through) starts a keyframe there first, so each pose is a keyframe and a
//! tween goes from one to the next. Putting the deformer on, with the keyframe and the symbol it
//! needed, is one undo step; so is each drag of a point, which the stage shows while held.

use std::sync::Arc;

use egui::Pos2;
use flare_commands::Command;
use flare_core::SceneId;
use flare_document::{Content, Deformer, Document};
use flare_tools::deformer::{self, Direction, Target};
use glamx::{DAffine2, DVec2};

use crate::workspace::drag_preview::{HeldPreview, PreviewKey};
use crate::workspace::*;

/// What Asset Warp and Bend Line are doing, and how a new deformer is made.
pub(in crate::workspace) struct WarpState {
    /// Put a new deformer on the whole keyframe rather than the symbol clicked.
    pub(in crate::workspace) on_keyframe: bool,
    /// A new grid's columns and rows, and a new bend line's points.
    pub(in crate::workspace) columns: usize,
    pub(in crate::workspace) rows: usize,
    pub(in crate::workspace) points: usize,
    /// The deformer being edited.
    pub(in crate::workspace) target: Option<Target>,
    /// A point in hand: which, where the press was and where the pointer is, on the stage.
    held: Option<(usize, Pos2, Pos2)>,
    /// The point whose kind and handles are being edited: the last one pressed.
    pub(in crate::workspace) vertex: Option<usize>,
    /// A point's handle in hand: which point, which handle, and where the pointer is.
    pub(in crate::workspace) handle: Option<(usize, deformer::HandleSide, Pos2)>,
    preview: Option<HeldPreview>,
}

impl Default for WarpState {
    fn default() -> Self {
        Self {
            on_keyframe: false,
            columns: 4,
            rows: 4,
            points: 4,
            target: None,
            held: None,
            vertex: None,
            handle: None,
            preview: None,
        }
    }
}

/// A handle's place among a point's six possible ones, to key a preview by.
fn side_number(side: deformer::HandleSide) -> usize {
    use deformer::HandleSide as S;
    match side {
        S::In => 0,
        S::Out => 1,
        S::Left => 2,
        S::Right => 3,
        S::Up => 4,
        S::Down => 5,
    }
}

fn stage(p: Pos2) -> DVec2 {
    DVec2::new(f64::from(p.x), f64::from(p.y))
}

/// Applies `commands` to `document`, for the next step to be worked out from what they leave.
fn after(document: &Document, commands: &[Command]) -> Option<Document> {
    flare_commands::apply_all(document, commands.to_vec())
        .ok()
        .flatten()
}

impl Workspace {
    pub(in crate::workspace) fn warp_held(&self) -> bool {
        self.springs.warp.held.is_some() || self.springs.warp.handle.is_some()
    }

    /// The deformer being edited, with what takes its space onto the stage, while the frame
    /// shows its keyframe.
    pub(in crate::workspace) fn warp_shown(&self) -> Option<(Deformer, DAffine2)> {
        let target = self.springs.warp.target?;
        let at = match target {
            Target::Instance(at) | Target::Keyframe(at) => at,
        };
        let scene = self.scene_id()?;
        // Shown while the frame shows that keyframe: on its frames, not past them.
        let showing = ops::find_span(self.document(), scene, SpanRef { element: 0, ..at })
            .is_some_and(|span| span.start() <= self.frame && u64::from(self.frame) < span.end());
        if !showing {
            return None;
        }
        let deformer = deformer::deformer_at(self.document(), scene, target).ok()??;
        Some((deformer, self.warp_space(scene, target)?))
    }

    /// What takes the space `target`'s deformer works in onto the stage: the instance's matrix,
    /// or nothing for a keyframe's, which works in the layer's.
    pub(in crate::workspace) fn warp_space(
        &self,
        scene: SceneId,
        target: Target,
    ) -> Option<DAffine2> {
        match target {
            Target::Keyframe(_) => Some(DAffine2::IDENTITY),
            Target::Instance(at) => match ops::find_element(self.document(), scene, at)? {
                Content::Instance(instance) => Some(instance.transform().as_affine()),
                _ => None,
            },
        }
    }

    /// The point of the deformer being edited under `point`, if any.
    pub(in crate::workspace) fn warp_handle_at(&self, point: Pos2) -> Option<usize> {
        let (deformer, space) = self.warp_shown()?;
        let reach = f64::from(self.handle_radius) * 1.5;
        deformer
            .points()
            .iter()
            .enumerate()
            .map(|(i, p)| (i, space.transform_point2(*p).distance(stage(point))))
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Picking Asset Warp or Bend Line with one thing selected puts the deformer on it (or shows
    /// the one it has) at once, so there is no need to click it again.
    pub(in crate::workspace) fn warp_selected(&mut self) {
        let Some(selected) = self.selected.filter(|_| self.also_selected.is_empty()) else {
            return;
        };
        match self.warp_target(selected) {
            Ok(Some(target)) => self.springs.warp.target = Some(target),
            Ok(None) => {}
            Err(message) => self.report(message),
        }
    }

    /// A click with Asset Warp or Bend Line: the artwork clicked gets the deformer, as a press
    /// that starts a drag does.
    pub(in crate::workspace) fn warp_click(&mut self, point: Pos2) {
        self.begin_warp(point);
        self.end_warp(false);
    }

    /// A press with Asset Warp or Bend Line: a point of the deformer in hand, or the artwork
    /// under the pointer given one (or its own, shown to edit).
    pub(in crate::workspace) fn begin_warp(&mut self, point: Pos2) {
        if let Some((index, side)) = self.bend_handle_at(point) {
            self.springs.warp.handle = Some((index, side, point));
            return;
        }
        if let Some(index) = self.warp_handle_at(point) {
            self.springs.warp.held = Some((index, point, point));
            self.springs.warp.vertex = Some(index);
            return;
        }
        let Some(hit) = self.pick(point) else {
            self.springs.warp.target = None;
            self.springs.warp.vertex = None;
            return;
        };
        match self.warp_target(hit) {
            Ok(Some(target)) => self.springs.warp.target = Some(target),
            Ok(None) => {}
            Err(message) => self.report(message),
        }
    }

    /// Puts a deformer on what `hit` names, starting the keyframe and making the symbol it needs
    /// first, as one undo step, and says what it is on.
    fn warp_target(&mut self, hit: SpanRef) -> Result<Option<Target>, String> {
        let Some(scene) = self.scene_id() else {
            return Ok(None);
        };
        let mut document = self.document().clone();
        let mut batch: Vec<Command> = Vec::new();
        let mut at = hit;
        // A pose is a keyframe: a frame only held or tweened through gets one.
        if let Some((commands, mapped)) = ops::own_held(&document, scene, &[at], self.frame) {
            document = after(&document, &commands).ok_or("cannot start a keyframe here")?;
            batch.extend(commands);
            at = mapped.first().copied().unwrap_or(at);
        }
        let target = if self.springs.warp.on_keyframe {
            Target::Keyframe(SpanRef { element: 0, ..at })
        } else {
            let is_instance = matches!(
                ops::find_element(&document, scene, at),
                Some(Content::Instance(_))
            );
            if !is_instance {
                // A drawing bends as a symbol of its own, its parts together.
                let (commands, _) = ops::convert_to_symbol_as(
                    &document,
                    scene,
                    at,
                    flare_document::SymbolKind::Graphic,
                )
                .ok_or("this cannot be made a symbol to bend")?;
                document = after(&document, &commands).ok_or("cannot make a symbol here")?;
                batch.extend(commands);
            }
            Target::Instance(at)
        };
        let has = deformer::deformer_at(&document, scene, target).map_err(|e| e.to_string())?;
        if has.is_none() {
            let state = &self.springs.warp;
            let made = if self.tool == Tool::BendLine {
                deformer::new_bend(&document, scene, target, state.points, Direction::Auto)
            } else {
                deformer::new_grid(&document, scene, target, state.columns, state.rows)
            }
            .map_err(|e| e.to_string())?;
            if let Some(commands) = deformer::set_deformer(&document, scene, target, Some(made))
                .map_err(|e| e.to_string())?
            {
                batch.extend(commands);
            }
        }
        if !batch.is_empty() {
            self.run_batch(batch, "put on a deformer");
            if self.status.is_some() {
                return Ok(None);
            }
        }
        self.selected = Some(at);
        self.also_selected.clear();
        Ok(Some(target))
    }

    pub(in crate::workspace) fn update_warp(&mut self, point: Pos2) {
        if let Some((_, _, to)) = &mut self.springs.warp.held {
            *to = point;
        }
        if let Some((_, _, to)) = &mut self.springs.warp.handle {
            *to = point;
        }
    }

    pub(in crate::workspace) fn cancel_warp(&mut self) -> bool {
        self.springs.warp.preview = None;
        let handle = self.springs.warp.handle.take().is_some();
        self.springs.warp.held.take().is_some() || handle
    }

    /// Commits the drag of a point, or of a handle, as one undo step.
    pub(in crate::workspace) fn end_warp(&mut self, cancelled: bool) {
        self.springs.warp.preview = None;
        if self.springs.warp.handle.is_some() {
            let commands = self.handle_commands();
            self.springs.warp.handle = None;
            if let (false, Some(commands)) = (cancelled, commands) {
                self.run_batch(commands, "bend with the deformer");
            }
            return;
        }
        let Some((index, from, to)) = self.springs.warp.held.take() else {
            return;
        };
        if cancelled || from == to {
            return;
        }
        match self.warp_commands(index, from, to) {
            Some(commands) => self.run_batch(commands, "bend with the deformer"),
            None => self.report(tr!(self, "tools-warp-refused")),
        }
    }

    /// The point in hand and where the drag puts it, in the deformer's space.
    pub(in crate::workspace) fn warp_dragged(&self) -> Option<(usize, DVec2)> {
        let (index, from, to) = self.springs.warp.held?;
        Some((index, self.warp_moved(index, from, to)?))
    }

    /// Where a drag from `from` to `to` puts point `index`, in the deformer's space: as far as
    /// the pointer went, so a press a little off the point does not make it jump.
    fn warp_moved(&self, index: usize, from: Pos2, to: Pos2) -> Option<DVec2> {
        let (deformer, space) = self.warp_shown()?;
        let linear = space.matrix2;
        if linear.determinant().abs() < 1e-12 {
            return None;
        }
        let moved = linear.inverse() * (stage(to) - stage(from));
        Some(*deformer.points().get(index)? + moved)
    }

    fn warp_commands(&self, index: usize, from: Pos2, to: Pos2) -> Option<Vec<Command>> {
        let at = self.warp_moved(index, from, to)?;
        let scene = self.scene_id()?;
        let target = self.springs.warp.target?;
        deformer::move_point(self.document(), scene, target, index, at).ok()?
    }

    /// The document to draw the stage from while a point is held.
    pub(in crate::workspace) fn warp_preview(&mut self) -> Option<(u64, Arc<Document>)> {
        // A handle in hand is keyed as a point past every real one, with the press and the
        // pointer where it is.
        let (index, from, to) = match self.springs.warp.handle {
            Some((i, side, at)) => (usize::MAX / 2 + 6 * i + side_number(side), Pos2::ZERO, at),
            None => self.springs.warp.held.filter(|(_, a, b)| a != b)?,
        };
        let key = PreviewKey::Warp {
            context: self.context_serial,
            revision: self.active().revision(),
            frame: self.frame,
            index,
            from,
            to,
        };
        if let Some(kept) = self
            .springs
            .warp
            .preview
            .as_ref()
            .and_then(|p| p.matching(&key))
        {
            return Some(kept);
        }
        let commands = if self.springs.warp.handle.is_some() {
            self.handle_commands()
        } else {
            self.warp_commands(index, from, to)
        };
        let document = commands
            .and_then(|commands| after(self.document(), &commands))
            .map(Arc::new);
        let stamp = self.drag_preview.next_stamp();
        self.springs.warp.preview = document.map(|document| HeldPreview {
            key,
            stamp,
            document,
        });
        self.springs
            .warp
            .preview
            .as_ref()
            .map(|p| (p.stamp, Arc::clone(&p.document)))
    }

    /// Puts the deformer being edited back at rest, or takes it off, as one undo step.
    pub(in crate::workspace) fn warp_reset(&mut self, remove: bool) {
        let (Some(scene), Some(target)) = (self.scene_id(), self.springs.warp.target) else {
            return;
        };
        let Ok(Some(now)) = deformer::deformer_at(self.document(), scene, target) else {
            return;
        };
        let wanted = (!remove).then(|| now.rest());
        if let Ok(Some(commands)) = deformer::set_deformer(self.document(), scene, target, wanted) {
            let what = if remove {
                "take off the deformer"
            } else {
                "straighten the deformer"
            };
            self.run_batch(commands, what);
        }
        if remove {
            self.springs.warp.target = None;
        }
    }
}

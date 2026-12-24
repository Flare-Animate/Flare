//! A Rectangle or Oval Primitive's handles on the stage. A press on a handle of the selected
//! primitive takes it; the drag shows the outline it would make (`primitive_view`); the release
//! commits it as one undo step, so what is let go is what was shown.

use egui::Pos2;
use flare_document::Primitive;
use flare_tools::ops::SpanRef;
use flare_tools::primitive::{self as prim, Handle, HandlePlace};
use glamx::{DAffine2, DVec2};

use crate::workspace::*;

/// The handle a held drag has in hand.
#[derive(Clone, Copy)]
pub(in crate::workspace) struct Held {
    pub(in crate::workspace) handle: Handle,
    at: SpanRef,
    press: Pos2,
    pub(in crate::workspace) to: Pos2,
}

/// The primitive drag in progress, if any, and the Properties numbers being scrubbed (applied on
/// release, so a scrub is one undo step).
#[derive(Default)]
pub(in crate::workspace) struct PrimitiveState {
    pub(in crate::workspace) held: Option<Held>,
    pub(in crate::workspace) fields: Option<(SpanRef, Vec<f64>)>,
}

fn stage(p: Pos2) -> DVec2 {
    DVec2::new(f64::from(p.x), f64::from(p.y))
}

impl Workspace {
    /// The one selected primitive and its placement, when the tool shows its handles: the selection
    /// tools and the two primitive tools.
    pub(in crate::workspace) fn primitive_shown(&self) -> Option<(SpanRef, Primitive, DAffine2)> {
        if !matches!(
            self.tool,
            Tool::Select
                | Tool::Subselection
                | Tool::FreeTransform
                | Tool::RectanglePrimitive
                | Tool::OvalPrimitive
        ) || !self.also_selected.is_empty()
        {
            return None;
        }
        let at = self.selected?;
        let scene = self.scene_id()?;
        let (primitive, placement) = prim::primitive_at(self.document(), scene, at)?;
        Some((at, primitive, placement))
    }

    /// The handles of the shown primitive, on the stage.
    pub(in crate::workspace) fn primitive_handles(&self) -> Vec<HandlePlace> {
        self.primitive_shown()
            .map(|(_, primitive, placement)| prim::handles(&primitive, placement))
            .unwrap_or_default()
    }

    /// Whether a handle of a primitive is in hand.
    pub(in crate::workspace) fn primitive_held(&self) -> bool {
        self.springs.primitive.held.is_some()
    }

    /// A press on a handle of the shown primitive takes it. Returns whether the press was taken.
    pub(in crate::workspace) fn begin_primitive(&mut self, point: Pos2) -> bool {
        let Some((at, _, _)) = self.primitive_shown() else {
            return false;
        };
        let reach = f64::from(self.handle_radius) * 1.5;
        let under = self
            .primitive_handles()
            .into_iter()
            .map(|h| (h.handle, h.at.distance(stage(point))))
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(handle, _)| handle);
        let Some(handle) = under else {
            return false;
        };
        self.springs.primitive.held = Some(Held {
            handle,
            at,
            press: point,
            to: point,
        });
        true
    }

    /// Follows the pointer while a handle is held.
    pub(in crate::workspace) fn update_primitive(&mut self, point: Pos2) {
        if let Some(held) = self.springs.primitive.held.as_mut() {
            held.to = point;
        }
    }

    /// Commits a held handle's drag as one undo step; a drag that did not move, or was cancelled,
    /// changes nothing.
    pub(in crate::workspace) fn end_primitive(&mut self, cancelled: bool) {
        let Some(held) = self.springs.primitive.held.take() else {
            return;
        };
        if cancelled || held.press == held.to {
            return;
        }
        let Some(scene) = self.scene_id() else {
            return;
        };
        match prim::drag(self.document(), scene, held.at, held.handle, stage(held.to)) {
            Ok(commands) if commands.is_empty() => {}
            Ok(commands) => self.run_batch(commands, "primitive handle"),
            Err(error) => self.report(error.to_string()),
        }
    }
}

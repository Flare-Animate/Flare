//! Create Motion Tween, as Animate's: on the selection, or with nothing selected on what the
//! active layer shows at the playhead. A symbol instance tweens as it is; a drawing becomes a
//! symbol first, and a keyframe one frame long gets a second to move over
//! (`flare_tools::tween::create_motion_tween`). Moving the thing part of the way along then
//! starts a keyframe there (`flare_tools::free_transform::own_held`).

use flare_document::{Content, Tween};
use flare_tools::ops::{self, MotionTweenError, SpanRef};

use super::*;

impl Workspace {
    /// What Create Motion Tween works on: the selected element when it is on the active layer,
    /// or else the keyframe the active layer shows at the playhead (a selection left on another
    /// layer, such as a parent layer, does not take the tween from the layer picked in the
    /// timeline).
    fn motion_tween_target(&self) -> Option<SpanRef> {
        if let Some(selected) = self.selected
            && self
                .current_layer
                .is_none_or(|layer| layer == selected.layer)
        {
            return Some(selected);
        }
        let layer = self.layer(self.current_layer?)?;
        let span = layer.span_covering(self.frame)?;
        Some(SpanRef {
            layer: layer.id(),
            start: span.start(),
            element: 0,
        })
    }

    /// Whether Create Motion Tween can do something: take a motion tween off, or put one on an
    /// instance, a camera keyframe or a drawing alone in its keyframe. Asked every frame a menu
    /// is drawn, so it only looks; the work is done when it is chosen.
    pub(super) fn can_toggle_motion_tween(&self) -> bool {
        let (Some(at), Some(scene)) = (self.motion_tween_target(), self.scene_id()) else {
            return false;
        };
        ops::find_span(self.document(), scene, at).is_some_and(|span| {
            span.tween() == Tween::Linear
                || matches!(span.content(), Content::Instance(_) | Content::Camera(_))
                || matches!(span.content(), Content::Shape(_) | Content::Bitmap(_))
        })
    }

    /// Create Motion Tween, or takes the motion tween off when there is one, as one undo step.
    /// Create (or Remove) Classic Tween or Shape Tween, from the menus. A tween is set up in the
    /// Frame tab, so the panel turns to it.
    pub(super) fn toggle_tween(&mut self, shape: bool) {
        if shape {
            let next = if self.selection_tween() == Some(Tween::Shape) {
                Tween::None
            } else {
                Tween::Shape
            };
            self.set_selection_tween(next);
        } else {
            self.toggle_motion_tween();
        }
        self.show_props_context(PropsContext::Frame);
    }

    pub(super) fn toggle_motion_tween(&mut self) {
        let (Some(at), Some(scene)) = (self.motion_tween_target(), self.scene_id()) else {
            self.report(tr!(self, "msg-tween-needs-target"));
            return;
        };
        let tweened = ops::find_span(self.document(), scene, at)
            .is_some_and(|span| span.tween() == Tween::Linear);
        if tweened {
            if let Some(commands) = ops::set_tween(self.document(), scene, at, Tween::None) {
                self.run_batch(commands, "remove the motion tween");
            }
            return;
        }
        let name = flare_tools::library::free_symbol_name(self.document(), |n| {
            tr!(self, "lib-symbol-name", &[("n", &n.to_string())])
        });
        match ops::create_motion_tween(self.document(), scene, at, &name) {
            Ok(made) => {
                self.run_batch(made.commands, "create motion tween");
                if self.status.is_none() {
                    self.selected = Some(SpanRef { element: 0, ..at });
                    self.also_selected.clear();
                    if let Some(symbol) = made.symbol {
                        self.library.selected = Some(symbol);
                        self.report(tr!(self, "msg-tween-made-symbol", &[("name", &name)]));
                    }
                }
            }
            Err(MotionTweenError::SeveralThings) => {
                self.report(tr!(self, "msg-tween-several-things"));
            }
            Err(_) => self.report(tr!(self, "msg-tween-needs-target")),
        }
    }
}

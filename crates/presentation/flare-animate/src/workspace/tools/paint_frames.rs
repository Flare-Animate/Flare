//! The Paint Bucket and Ink Bottle over frames edited together: with frames selected in the
//! timeline, or Edit Multiple Frames on, one click paints the same place in every keyframe of the
//! range, as one undo step, so a character's shirt is colored in through a whole run of drawings.
//!
//! Each keyframe is looked at on its own, as a click on it alone would be: what is under the
//! point there is filled or outlined, or the area its lines close off there is filled. A keyframe
//! where the point lands on nothing to paint is passed over, and no keyframe is made: an area
//! goes into the keyframe already showing on that frame.

use std::collections::HashSet;

use egui::Pos2;
use flare_commands::Command;
use flare_core::LayerId;
use flare_tools::drawing::Target;
use flare_tools::paint;

use super::paint::{AREAS_BUDGET, MIN_AREA_PIXELS, Pour};
use crate::workspace::*;

impl Workspace {
    /// Paints what `point` is on in each keyframe edited together, the playhead's first, as one
    /// undo step.
    pub(in crate::workspace) fn pour_across(&mut self, point: Pos2) {
        let Some(scene) = self.scene_id() else { return };
        let only = self.multi_frame_layer();
        let mut frames = vec![self.frame];
        frames.extend(self.multi_frames_shown());
        // Each keyframe is painted once, however many of its frames are looked at.
        let mut painted: HashSet<(LayerId, u32)> = HashSet::new();
        let mut commands: Vec<Command> = Vec::new();
        let mut inside_symbol = false;
        // The keyframes share one budget of pixels to look for areas in.
        let budget = (AREAS_BUDGET / frames.len().max(1)).max(MIN_AREA_PIXELS);
        for number in frames {
            let found = match self.pour_target(point, number, only, budget) {
                Pour::InsideSymbol => {
                    inside_symbol = true;
                    continue;
                }
                Pour::Nothing => continue,
                found => found,
            };
            let Some((key, more)) = self.pour_on(scene, number, only, found) else {
                continue;
            };
            if painted.insert(key) {
                commands.extend(more);
            }
        }
        if commands.is_empty() {
            if inside_symbol {
                self.report(tr!(self, "msg-paint-inside-symbol"));
            }
            return;
        }
        self.run_batch(commands, "paint");
    }

    /// The keyframe what was found on frame `number` is in, and the commands that paint it there.
    fn pour_on(
        &self,
        scene: SceneId,
        number: u32,
        only: Option<LayerId>,
        found: Pour,
    ) -> Option<((LayerId, u32), Vec<Command>)> {
        let document = self.document();
        match found {
            Pour::Shape(at) => {
                let commands = if self.tool == Tool::InkBottle {
                    let ink = Some(Some(self.ink().ok()?));
                    ops::restyle(document, scene, at, None, ink)?
                } else {
                    paint::fill(document, scene, at, self.bucket_fill())?
                };
                Some(((at.layer, at.start), commands))
            }
            // The Ink Bottle outlines shapes only.
            _ if self.tool == Tool::InkBottle => None,
            Pour::Area(shape, Some(above)) => {
                let commands = paint::pour_above(document, scene, above, *shape)?;
                Some(((above.layer, above.start), commands))
            }
            Pour::Area(shape, None) => {
                // Under the drawings of the keyframe showing on that frame of the layer edited,
                // or of the layer being drawn on.
                let layer = only.or_else(|| self.active_layer_id())?;
                let start = self.layer(layer)?.span_at(number)?.start();
                let new_layer = tr!(self, "name-new-layer", &[("n", "1")]);
                let plan = paint::pour_under(
                    document,
                    scene,
                    Target::Layer(layer),
                    start,
                    *shape,
                    &new_layer,
                )
                .ok()?;
                Some(((layer, start), plan.commands))
            }
            Pour::InsideSymbol | Pour::Nothing => None,
        }
    }
}

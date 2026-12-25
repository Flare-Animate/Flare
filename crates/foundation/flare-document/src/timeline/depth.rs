//! A layer's depth: its one depth, its keys over time, and whether it is attached to the camera.
//! The rules are in [decisions/LAYER-DEPTH.md](../../../../../docs/decisions/LAYER-DEPTH.md).

use super::*;
use crate::depth::{DepthError, DepthKey, clamp_depth, sorted_keys};

impl Layer {
    /// A copy with its depth behind the stage, in pixels (kept in range). Depth keys, when it has
    /// any, take its place (see [`Layer::depth_at`]).
    #[must_use]
    pub fn with_depth(mut self, depth: f64) -> Self {
        self.depth = clamp_depth(depth);
        self
    }

    /// A copy with these depth keys, sorted by frame. Refused when two share a frame or there
    /// are too many.
    pub fn with_depth_keys(mut self, keys: Vec<DepthKey>) -> Result<Self, DepthError> {
        self.depth_keys = sorted_keys(keys)?.into();
        Ok(self)
    }

    /// A copy attached to the camera (or not): through the camera it stays where it is drawn on
    /// screen, as titles and HUDs do.
    #[must_use]
    pub fn with_attached(mut self, attached: bool) -> Self {
        self.attached = attached;
        self
    }

    /// The layer's depth at `frame`: its keys' when it has any (linear between two, held outside
    /// them), else its one depth. Always in range.
    pub fn depth_at(&self, frame: u32) -> f64 {
        let keys = &self.depth_keys;
        let Some(first) = keys.first() else {
            return clamp_depth(self.depth);
        };
        let after = keys.partition_point(|key| key.frame() <= frame);
        let depth = match (
            after.checked_sub(1).and_then(|i| keys.get(i)),
            keys.get(after),
        ) {
            (Some(before), Some(next)) => {
                let t =
                    f64::from(frame - before.frame()) / f64::from(next.frame() - before.frame());
                before.depth() + (next.depth() - before.depth()) * t
            }
            (Some(before), None) => before.depth(),
            (None, _) => first.depth(),
        };
        clamp_depth(depth)
    }

    /// The depth keys, sorted by frame.
    pub fn depth_keys(&self) -> &[DepthKey] {
        &self.depth_keys
    }

    /// The layer's own depth, used when it has no keys.
    pub fn depth(&self) -> f64 {
        self.depth
    }

    /// Whether the layer is attached to the camera (see [`Layer::with_attached`]).
    pub fn is_attached(&self) -> bool {
        self.attached
    }

    /// Whether the layer has any depth: a key, or its own depth off the stage plane.
    pub fn has_depth(&self) -> bool {
        self.depth != 0.0 || self.depth_keys.iter().any(|key| key.depth() != 0.0)
    }
}

//! Layer depth (Animate's Layer Depth panel): how far behind the stage a layer sits, so that the
//! camera's pans and zooms move it less than the stage. The rules are in
//! [decisions/LAYER-DEPTH.md](../../../../docs/decisions/LAYER-DEPTH.md); the camera's view of a
//! layer is [`Camera::view_at_depth`](crate::Camera::view_at_depth).

/// Layer depth range, in pixels behind (positive) or in front of (negative) the stage.
pub const MIN_DEPTH: f64 = -500.0;
pub const MAX_DEPTH: f64 = 10_000.0;

/// The camera's focal length in pixels. A camera at zoom `z` is `FOCAL / z` from the stage plane.
pub const FOCAL: f64 = 1_000.0;

/// A layer the camera has reached or passed (nearer than this) is not drawn.
pub const NEAR: f64 = FOCAL / 100.0;

/// Most depth keys one layer keeps.
pub const MAX_DEPTH_KEYS: usize = 4_096;

/// A layer's depth at one frame. Between two keys the depth travels linearly; before the first
/// and after the last it holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthKey {
    frame: u32,
    depth: f64,
}

impl DepthKey {
    /// A key at `frame` with `depth`, kept in range (a non-finite depth reads as 0).
    pub fn new(frame: u32, depth: f64) -> Self {
        Self {
            frame,
            depth: clamp_depth(depth),
        }
    }

    pub fn frame(&self) -> u32 {
        self.frame
    }

    pub fn depth(&self) -> f64 {
        self.depth
    }
}

/// A depth kept in range; a non-finite one reads as 0 (the stage plane).
pub fn clamp_depth(depth: f64) -> f64 {
    if depth.is_finite() {
        depth.clamp(MIN_DEPTH, MAX_DEPTH)
    } else {
        0.0
    }
}

/// How far a layer `depth` pixels behind the stage moves when the camera pans at zoom 100 %, as
/// a fraction of the stage's movement: 1 on the stage plane, less further back.
pub fn parallax(depth: f64) -> f64 {
    FOCAL / (FOCAL + clamp_depth(depth))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DepthError {
    #[error("a layer keeps at most {MAX_DEPTH_KEYS} depth keys")]
    TooMany,
    #[error("two depth keys are on frame {0}")]
    Duplicate(u32),
}

/// Sorts `keys` by frame, refusing more than [`MAX_DEPTH_KEYS`] or two on one frame. Depths are
/// kept in range.
pub fn sorted_keys(mut keys: Vec<DepthKey>) -> Result<Vec<DepthKey>, DepthError> {
    if keys.len() > MAX_DEPTH_KEYS {
        return Err(DepthError::TooMany);
    }
    keys.sort_by_key(DepthKey::frame);
    if let Some(pair) = keys.windows(2).find(|pair| pair[0].frame == pair[1].frame) {
        return Err(DepthError::Duplicate(pair[1].frame));
    }
    Ok(keys)
}

#[cfg(test)]
mod tests;

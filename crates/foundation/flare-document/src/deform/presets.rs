//! Ready-made poses for a deformer, to start from: squash and stretch for a grid, and simple
//! letter shapes (C, reversed C, S, Z) for a bend line. Each poses the deformer's points from
//! its rest pose, so it tweens with the deformer's other keyframes.

use std::f64::consts::PI;

use glamx::DVec2;

use super::{Bend, BendVertex, DeformerError, Grid, VertexKind};

/// A ready-made pose of a grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GridPreset {
    /// Squashed down onto its base, wider, its sides bulging.
    Squash,
    /// Stretched up from its base, narrower, its waist pinched.
    Stretch,
    /// Its top leaning left over its base.
    LeanLeft,
    /// Its top leaning right over its base.
    LeanRight,
    /// Swollen from the middle out.
    Bulge,
    /// Drawn in toward the middle.
    Pinch,
}

impl GridPreset {
    pub const ALL: [Self; 6] = [
        Self::Squash,
        Self::Stretch,
        Self::LeanLeft,
        Self::LeanRight,
        Self::Bulge,
        Self::Pinch,
    ];

    /// `grid` posed this way, from its rest pose.
    ///
    /// # Errors
    /// A pose out of range, which only a grid near the coordinate limit can reach.
    pub fn apply(self, grid: &Grid) -> Result<Grid, DeformerError> {
        let (min, size) = grid.area();
        let points = grid
            .rest_points()
            .into_iter()
            .map(|p| {
                // Across the grid from its left (0) to its right (1), and from its top down.
                let (u, v) = ((p.x - min.x) / size.x, (p.y - min.y) / size.y);
                let (centre, base) = (min.x + size.x / 2.0, min.y + size.y);
                let swell = (PI * v).sin();
                let (x, y) = match self {
                    Self::Squash => (
                        centre + (p.x - centre) * 1.3 + (u - 0.5) * size.x * 0.15 * swell,
                        base - (base - p.y) * 0.65,
                    ),
                    Self::Stretch => (
                        centre + (p.x - centre) * 0.8 - (u - 0.5) * size.x * 0.1 * swell,
                        base - (base - p.y) * 1.35,
                    ),
                    Self::LeanLeft => (p.x - (1.0 - v) * size.x * 0.25, p.y),
                    Self::LeanRight => (p.x + (1.0 - v) * size.x * 0.25, p.y),
                    Self::Bulge | Self::Pinch => {
                        let k = if self == Self::Bulge { 0.3 } else { -0.3 };
                        (
                            p.x + (u - 0.5) * size.x * k * swell,
                            p.y + (v - 0.5) * size.y * k * (PI * u).sin(),
                        )
                    }
                };
                DVec2::new(x, y)
            })
            .collect();
        grid.clone().with_points(points)
    }
}

/// A ready-made pose of a bend line, a letter drawn along it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BendPreset {
    /// Straight again, as at rest.
    Straight,
    /// One arc, bowed to the line's left.
    C,
    /// One arc, bowed to its right.
    ReversedC,
    /// Two arcs, one each way.
    S,
    /// A zigzag of straight strokes with sharp corners.
    Z,
}

impl BendPreset {
    pub const ALL: [Self; 5] = [Self::Straight, Self::C, Self::ReversedC, Self::S, Self::Z];

    /// `bend` posed this way, from its rest pose: the line keeps its two ends' places along the
    /// rest line, and is bowed off it by a share of its length.
    ///
    /// # Errors
    /// A pose out of range, which only a line near the coordinate limit can reach.
    pub fn apply(self, bend: &Bend) -> Result<Bend, DeformerError> {
        let rest = bend.rest();
        let (first, last) = (rest[0], rest[rest.len() - 1]);
        let length = first.distance(last);
        let along = (last - first).normalize_or_zero();
        let left = DVec2::new(along.y, -along.x);
        let count = rest.len();
        let offset = |t: f64| -> f64 {
            match self {
                Self::Straight => 0.0,
                Self::C => 0.3 * (PI * t).sin(),
                Self::ReversedC => -0.3 * (PI * t).sin(),
                Self::S => 0.22 * (2.0 * PI * t).sin(),
                // Out along the top, across, and out the other way along the bottom.
                Self::Z => {
                    if t <= 1.0 / 3.0 {
                        0.25
                    } else if t >= 2.0 / 3.0 {
                        -0.25
                    } else {
                        0.25 - 0.5 * (t - 1.0 / 3.0) * 3.0
                    }
                }
            }
        };
        let points = rest
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let t = i as f64 / (count - 1) as f64;
                *p + left * offset(t) * length
            })
            .collect();
        let kind = if self == Self::Z {
            VertexKind::Corner
        } else {
            VertexKind::Auto
        };
        bend.rest_pose().with_points(points)?.with_vertices(vec![
            BendVertex::new(
                kind,
                DVec2::ZERO,
                DVec2::ZERO
            );
            count
        ])
    }
}

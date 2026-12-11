//! Gradient fills: a linear or radial ramp of colour stops across a shape, in the shape's own
//! coordinates, so it follows the shape's transforms.

use std::sync::Arc;

use flare_core::{DocumentPoint, Rgba8};
use thiserror::Error;

/// Fewest stops a gradient has: a start and an end.
pub const MIN_GRADIENT_STOPS: usize = 2;
/// Most stops a gradient has: fifteen, which is Animate's limit and the most a SWF gradient
/// holds.
pub const MAX_GRADIENT_STOPS: usize = 15;

/// The shape of a gradient's ramp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GradientKind {
    /// Colour runs along the line from `from` to `to`; the stop at offset 0 sits at `from`.
    #[default]
    Linear,
    /// Colour runs out from the centre `from`; the stop at offset 1 sits on the circle through
    /// `to`, whose radius is the distance between the two points.
    Radial,
}

/// What a gradient does beyond its ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spread {
    /// The end colours hold.
    #[default]
    Pad,
    /// The ramp runs back and forth.
    Reflect,
    /// The ramp starts again from its first colour.
    Repeat,
}

/// One colour on a gradient's ramp: its offset from 0 (the start) to 1 (the end), and its colour
/// with straight alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    offset: f64,
    color: Rgba8,
}

impl GradientStop {
    pub fn new(offset: f64, color: Rgba8) -> Result<Self, GradientError> {
        if !offset.is_finite() || !(0.0..=1.0).contains(&offset) {
            return Err(GradientError::Offset(offset));
        }
        Ok(Self { offset, color })
    }

    pub fn offset(&self) -> f64 {
        self.offset
    }

    pub fn color(&self) -> Rgba8 {
        self.color
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum GradientError {
    #[error("a gradient needs two different points")]
    SamePoint,
    #[error("a gradient has {got} stops; it takes {MIN_GRADIENT_STOPS} to {MAX_GRADIENT_STOPS}")]
    StopCount { got: usize },
    #[error("a stop's offset must be a number from 0 to 1, not {0}")]
    Offset(f64),
    #[error("gradient stops must be in order of offset")]
    Unsorted,
}

/// A gradient fill. Stops are sorted by offset and bounded in number; the colours are straight
/// alpha, interpolated in sRGB.
#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
    kind: GradientKind,
    from: DocumentPoint,
    to: DocumentPoint,
    spread: Spread,
    /// Shared, so copying a shape (every edit and undo snapshot does) copies no stops.
    stops: Arc<[GradientStop]>,
}

impl Gradient {
    /// The two-colour linear gradient the drawing tools make: `start` at `from`, `end` at `to`.
    pub fn linear(
        from: DocumentPoint,
        to: DocumentPoint,
        start: Rgba8,
        end: Rgba8,
    ) -> Result<Self, GradientError> {
        let stops = [
            GradientStop {
                offset: 0.0,
                color: start,
            },
            GradientStop {
                offset: 1.0,
                color: end,
            },
        ];
        Self::new(GradientKind::Linear, from, to, Spread::Pad, &stops)
    }

    /// A gradient of any kind, with its stops in order of offset. A failed check changes nothing:
    /// the caller keeps what it had.
    pub fn new(
        kind: GradientKind,
        from: DocumentPoint,
        to: DocumentPoint,
        spread: Spread,
        stops: &[GradientStop],
    ) -> Result<Self, GradientError> {
        if from == to {
            return Err(GradientError::SamePoint);
        }
        if !(MIN_GRADIENT_STOPS..=MAX_GRADIENT_STOPS).contains(&stops.len()) {
            return Err(GradientError::StopCount { got: stops.len() });
        }
        if stops.windows(2).any(|pair| pair[0].offset > pair[1].offset) {
            return Err(GradientError::Unsorted);
        }
        Ok(Self {
            kind,
            from,
            to,
            spread,
            stops: stops.into(),
        })
    }

    pub fn kind(&self) -> GradientKind {
        self.kind
    }

    pub fn spread(&self) -> Spread {
        self.spread
    }

    /// The linear start, or the radial centre.
    pub fn from(&self) -> DocumentPoint {
        self.from
    }

    /// The linear end, or a point on the radial edge.
    pub fn to(&self) -> DocumentPoint {
        self.to
    }

    pub fn stops(&self) -> &[GradientStop] {
        &self.stops
    }

    /// The colour at offset 0.
    pub fn start(&self) -> Rgba8 {
        self.stops[0].color
    }

    /// The colour at the last stop.
    pub fn end(&self) -> Rgba8 {
        self.stops[self.stops.len() - 1].color
    }

    /// Whether every stop is fully transparent, so nothing would be drawn.
    pub fn is_invisible(&self) -> bool {
        self.stops.iter().all(|stop| stop.color.a == 0)
    }
}

#[cfg(test)]
#[path = "gradient_tests.rs"]
mod tests;

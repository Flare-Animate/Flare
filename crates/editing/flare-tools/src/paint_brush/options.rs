//! The Paint Brush's own settings, as the desktop app's tool options set them: a width, how much
//! of the pen's pressure the line answers to (its light touch), and the tapers at its two ends.

use flare_input::PressureCurve;

use crate::brush::{BrushStroke, Taper};

/// The narrowest and widest line the Paint Brush draws, in stage units.
pub const SIZE_RANGE: std::ops::RangeInclusive<f64> = 1.0..=200.0;

/// The Paint Brush's settings in hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintBrushOptions {
    /// The width at full pressure, in stage units.
    pub size: f64,
    /// The width at the lightest touch, as a share of `size`, 0 to 1 (its minimum pressure).
    pub light: f32,
    /// How the line narrows toward its two ends.
    pub taper: Taper,
}

impl Default for PaintBrushOptions {
    fn default() -> Self {
        Self {
            size: 4.0,
            light: 0.15,
            taper: Taper::NONE,
        }
    }
}

impl PaintBrushOptions {
    /// The stroke these settings lay: a round width that follows the pressure through a curve
    /// from `light` to full, with the tapers. A value out of range is kept to its limits.
    pub fn stroke(&self) -> BrushStroke {
        let size = if self.size.is_finite() {
            self.size.clamp(*SIZE_RANGE.start(), *SIZE_RANGE.end())
        } else {
            Self::default().size
        };
        let light = if self.light.is_finite() {
            self.light.clamp(0.0, 1.0)
        } else {
            Self::default().light
        };
        BrushStroke {
            taper: self.taper,
            ..BrushStroke::new(size, PressureCurve::new(light, 1.0))
        }
    }
}

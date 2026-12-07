//! Animate's Color Effect on a symbol instance (Brightness, Tint, Alpha or Advanced), and the
//! multiply-and-add on each channel that every one of them comes down to.
//!
//! An effect is a setting of the instance, so a motion tween blends it from one keyframe to the
//! next as it blends the matrix: an instance can fade, darken or change color without a drawing
//! being changed or redrawn.

use flare_core::Rgba8;
use thiserror::Error;

/// Animate's Advanced multipliers run from -100% to 100%.
pub const MAX_MULTIPLIER: f32 = 1.0;
/// Animate's Advanced offsets run from -255 to 255.
pub const MAX_OFFSET: f32 = 255.0;

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum ColorEffectError {
    #[error("a color effect's values must be finite numbers")]
    NotFinite,
    #[error("brightness runs from -100% to 100%")]
    Brightness,
    #[error("a tint's amount runs from 0% to 100%")]
    TintAmount,
    #[error("alpha runs from 0% to 100%")]
    Alpha,
    #[error("an advanced multiplier runs from -100% to 100%")]
    Multiplier,
    #[error("an advanced offset runs from -255 to 255")]
    Offset,
}

/// Per channel (red, green, blue, alpha): `out = in * multiply + add`, on straight (not
/// premultiplied) values from 0 to 255, the result clamped to that range. This is the SWF color
/// transform, so a publisher writes it as it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorTransform {
    pub multiply: [f32; 4],
    pub add: [f32; 4],
}

impl Default for ColorTransform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl ColorTransform {
    /// Leaves every color as it is.
    pub const IDENTITY: Self = Self {
        multiply: [1.0; 4],
        add: [0.0; 4],
    };

    pub fn is_identity(&self) -> bool {
        *self == Self::IDENTITY
    }

    /// This transform followed by `outer`: an instance's own effect inside its parent's.
    #[must_use]
    pub fn then(self, outer: Self) -> Self {
        let mut out = Self::IDENTITY;
        for channel in 0..4 {
            out.multiply[channel] = self.multiply[channel] * outer.multiply[channel];
            out.add[channel] = self.add[channel] * outer.multiply[channel] + outer.add[channel];
        }
        out
    }

    /// The transform `t` of the way (0 to 1) from this one to `other`, channel by channel.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let mut out = self;
        for channel in 0..4 {
            out.multiply[channel] = mix(self.multiply[channel], other.multiply[channel]);
            out.add[channel] = mix(self.add[channel], other.add[channel]);
        }
        out
    }

    /// `color` with the transform applied.
    pub fn apply(&self, color: Rgba8) -> Rgba8 {
        let one = |channel: usize, value: u8| {
            let out = f32::from(value) * self.multiply[channel] + self.add[channel];
            // Clamped first, so the cast neither wraps nor sees NaN (NaN clamps to NaN, and
            // `as` turns NaN into 0).
            out.round().clamp(0.0, 255.0) as u8
        };
        Rgba8::new(
            one(0, color.r),
            one(1, color.g),
            one(2, color.b),
            one(3, color.a),
        )
    }

    /// Bits that tell one transform from another, for caches that must not mix two pictures.
    pub fn fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for value in self.multiply.iter().chain(&self.add) {
            value.to_bits().hash(&mut hasher);
        }
        hasher.finish()
    }
}

/// How an instance's colors are changed, as Animate's Properties panel offers it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ColorEffect {
    #[default]
    None,
    /// From -1 (black) through 0 (unchanged) to 1 (white).
    Brightness(f32),
    /// `color` mixed over the instance by `amount`, from 0 (unchanged) to 1 (all that color).
    /// The color's own alpha is not used: the instance keeps its transparency.
    Tint { color: Rgba8, amount: f32 },
    /// How opaque the instance is, from 0 (invisible) to 1.
    Alpha(f32),
    /// Each channel's multiplier (-1 to 1) and offset (-255 to 255).
    Advanced(ColorTransform),
}

/// The styles of [`ColorEffect`], by the names every surface uses.
pub const COLOR_STYLES: [&str; 5] = ["none", "brightness", "tint", "alpha", "advanced"];

impl ColorEffect {
    /// Its style's name, one of [`COLOR_STYLES`].
    pub fn style(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Brightness(_) => "brightness",
            Self::Tint { .. } => "tint",
            Self::Alpha(_) => "alpha",
            Self::Advanced(_) => "advanced",
        }
    }

    /// Whether the values are finite and in their ranges.
    ///
    /// # Errors
    /// The first value that is not.
    pub fn validate(&self) -> Result<(), ColorEffectError> {
        let within = |value: f32, low: f32, high: f32, error: ColorEffectError| {
            if !value.is_finite() {
                Err(ColorEffectError::NotFinite)
            } else if value < low || value > high {
                Err(error)
            } else {
                Ok(())
            }
        };
        match *self {
            Self::None => Ok(()),
            Self::Brightness(value) => within(value, -1.0, 1.0, ColorEffectError::Brightness),
            Self::Tint { amount, .. } => within(amount, 0.0, 1.0, ColorEffectError::TintAmount),
            Self::Alpha(value) => within(value, 0.0, 1.0, ColorEffectError::Alpha),
            Self::Advanced(transform) => {
                for value in transform.multiply {
                    within(
                        value,
                        -MAX_MULTIPLIER,
                        MAX_MULTIPLIER,
                        ColorEffectError::Multiplier,
                    )?;
                }
                for value in transform.add {
                    within(value, -MAX_OFFSET, MAX_OFFSET, ColorEffectError::Offset)?;
                }
                Ok(())
            }
        }
    }

    /// What the effect does to each channel, as Animate defines each style.
    pub fn transform(&self) -> ColorTransform {
        let mut out = ColorTransform::IDENTITY;
        match *self {
            Self::None => {}
            // Brighter mixes toward white, darker scales toward black.
            Self::Brightness(value) if value >= 0.0 => {
                for channel in 0..3 {
                    out.multiply[channel] = 1.0 - value;
                    out.add[channel] = 255.0 * value;
                }
            }
            Self::Brightness(value) => {
                for channel in 0..3 {
                    out.multiply[channel] = 1.0 + value;
                }
            }
            Self::Tint { color, amount } => {
                for (channel, value) in [color.r, color.g, color.b].into_iter().enumerate() {
                    out.multiply[channel] = 1.0 - amount;
                    out.add[channel] = f32::from(value) * amount;
                }
            }
            Self::Alpha(value) => out.multiply[3] = value,
            Self::Advanced(transform) => out = transform,
        }
        out
    }

    /// The effect `t` of the way (0 to 1) from this one to `other`, as a motion tween shows it:
    /// the same effect when the two agree, a brightness or alpha between the two of that style,
    /// and otherwise the advanced transform between what each does to the channels. Used to stop
    /// a tween part of the way and keep what it showed then.
    #[must_use]
    pub fn between(self, other: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        match (self, other) {
            (a, b) if a == b => a,
            (Self::Brightness(a), Self::Brightness(b)) => Self::Brightness(mix(a, b)),
            (Self::Alpha(a), Self::Alpha(b)) => Self::Alpha(mix(a, b)),
            (a, b) => Self::Advanced(a.transform().lerp(b.transform(), t)),
        }
    }

    /// The effect of the style named `style` (one of [`COLOR_STYLES`]) that looks as this one
    /// does, or changes nothing when it cannot: switching style is never a jump on the stage
    /// until a value is moved. `None` for a name that is not a style.
    pub fn restyled(&self, style: &str) -> Option<Self> {
        Some(match style {
            "none" => Self::None,
            "brightness" => Self::Brightness(match *self {
                Self::Brightness(value) => value,
                _ => 0.0,
            }),
            "tint" => match *self {
                Self::Tint { .. } => *self,
                _ => Self::Tint {
                    color: Rgba8::opaque(0, 0, 0),
                    amount: 0.0,
                },
            },
            "alpha" => Self::Alpha(match *self {
                Self::Alpha(value) => value,
                _ => 1.0,
            }),
            // Every style is an advanced transform within Advanced's ranges.
            "advanced" => Self::Advanced(self.transform()),
            _ => return None,
        })
    }
}

#[cfg(test)]
#[path = "color_effect_tests.rs"]
mod tests;

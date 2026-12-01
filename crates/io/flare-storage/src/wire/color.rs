//! An instance's color effect in its stored form. Absent for an instance with none, and in files
//! written before color effects existed.

use flare_core::Rgba8;
use flare_document::{ColorEffect, ColorTransform};
use serde::{Deserialize, Serialize};

use crate::StorageError;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "style", rename_all = "lowercase")]
pub(super) enum ColorWire {
    Brightness { amount: f32 },
    Tint { rgb: [u8; 3], amount: f32 },
    Alpha { amount: f32 },
    Advanced { multiply: [f32; 4], add: [f32; 4] },
}

impl ColorWire {
    pub(super) fn of(effect: ColorEffect) -> Option<Self> {
        Some(match effect {
            ColorEffect::None => return None,
            ColorEffect::Brightness(amount) => Self::Brightness { amount },
            ColorEffect::Tint { color, amount } => Self::Tint {
                rgb: [color.r, color.g, color.b],
                amount,
            },
            ColorEffect::Alpha(amount) => Self::Alpha { amount },
            ColorEffect::Advanced(transform) => Self::Advanced {
                multiply: transform.multiply,
                add: transform.add,
            },
        })
    }

    /// The effect; one out of range is a damaged file.
    pub(super) fn build(self) -> Result<ColorEffect, StorageError> {
        let effect = match self {
            Self::Brightness { amount } => ColorEffect::Brightness(amount),
            Self::Tint {
                rgb: [r, g, b],
                amount,
            } => ColorEffect::Tint {
                color: Rgba8::opaque(r, g, b),
                amount,
            },
            Self::Alpha { amount } => ColorEffect::Alpha(amount),
            Self::Advanced { multiply, add } => {
                ColorEffect::Advanced(ColorTransform { multiply, add })
            }
        };
        effect
            .validate()
            .map_err(|error| StorageError::Corrupt(error.to_string()))?;
        Ok(effect)
    }
}

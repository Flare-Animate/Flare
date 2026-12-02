//! An instance's Color Effect from Animate's `color/Color` element: Brightness, Tint, Alpha or
//! Advanced, told apart by which attributes it has. A value out of Animate's range is clamped
//! into it and noted, a value that is not a number leaves the instance without an effect.

use crate::xml::Node;
use flare_core::Rgba8;
use flare_document::{ColorEffect, ColorTransform, MAX_MULTIPLIER, MAX_OFFSET};

use super::*;

impl Importer {
    pub(super) fn color_effect(&mut self, node: &Node, place: &str) -> ColorEffect {
        let Some(color) = node.child("color").and_then(|c| c.child("Color")) else {
            return ColorEffect::None;
        };
        let mut clamped = false;
        let mut bad = false;
        let mut number = |key: &str, default: f32, low: f32, high: f32| -> f32 {
            let Some(text) = color.attr(key) else {
                return default;
            };
            match text.trim().parse::<f32>() {
                Ok(value) if value.is_finite() => {
                    let kept = value.clamp(low, high);
                    clamped |= kept != value;
                    kept
                }
                _ => {
                    bad = true;
                    default
                }
            }
        };
        let has = |key: &str| color.attr(key).is_some();
        let advanced = [
            "redMultiplier",
            "greenMultiplier",
            "blueMultiplier",
            "redOffset",
            "greenOffset",
            "blueOffset",
            "alphaOffset",
        ]
        .into_iter()
        .any(has);
        let effect = if advanced {
            let m = MAX_MULTIPLIER;
            let o = MAX_OFFSET;
            ColorEffect::Advanced(ColorTransform {
                multiply: [
                    number("redMultiplier", 1.0, -m, m),
                    number("greenMultiplier", 1.0, -m, m),
                    number("blueMultiplier", 1.0, -m, m),
                    number("alphaMultiplier", 1.0, -m, m),
                ],
                add: [
                    number("redOffset", 0.0, -o, o),
                    number("greenOffset", 0.0, -o, o),
                    number("blueOffset", 0.0, -o, o),
                    number("alphaOffset", 0.0, -o, o),
                ],
            })
        } else if has("tintMultiplier") || has("tintColor") {
            let amount = number("tintMultiplier", 0.0, 0.0, 1.0);
            let tint = color.attr("tintColor").unwrap_or("#000000");
            match Rgba8::from_hex(tint) {
                Some(found) => ColorEffect::Tint {
                    color: Rgba8::opaque(found.r, found.g, found.b),
                    amount,
                },
                None => {
                    bad = true;
                    ColorEffect::None
                }
            }
        } else if has("brightness") {
            ColorEffect::Brightness(number("brightness", 0.0, -1.0, 1.0))
        } else if has("alphaMultiplier") {
            ColorEffect::Alpha(number("alphaMultiplier", 1.0, 0.0, 1.0))
        } else {
            ColorEffect::None
        };
        if bad {
            self.note(
                Severity::Warning,
                place,
                "an instance color effect with a value that is not a number was left out",
            );
            return ColorEffect::None;
        }
        if clamped {
            self.note(
                Severity::Info,
                place,
                "an instance color effect value beyond Animate's range was brought into it",
            );
        }
        // Everything was brought into range above, so this does not fail.
        effect.validate().map_or(ColorEffect::None, |()| effect)
    }
}

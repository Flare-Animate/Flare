//! Animate's Color Effect on a symbol instance: Brightness, Tint, Alpha or Advanced. Each keyframe
//! of an instance holds its own effect, and a motion tween blends one into the next, so an
//! instance fades, darkens or changes color without its drawing being touched.
//!
//! Every surface takes the values in Animate's units (percentages, and offsets from -255 to
//! 255) through [`effect_from`] and sets them with [`set_color_effect`].

use flare_commands::Command;
use flare_core::{Rgba8, SceneId};
use flare_document::{
    COLOR_STYLES, ColorEffect, ColorEffectError, ColorTransform, Content, Document,
};
use thiserror::Error;

use crate::common::*;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum ColorEffectEditError {
    #[error("no keyframe starts at frame {0} on that layer, or it has no such element")]
    NoSuchElement(u32),
    #[error("a color effect goes on a symbol instance, and the element at frame {0} is not one")]
    NotAnInstance(u32),
    #[error("unknown color effect style {0:?}: none, brightness, tint, alpha or advanced")]
    UnknownStyle(String),
    #[error("{style} needs {what}")]
    Missing {
        style: &'static str,
        what: &'static str,
    },
    #[error(transparent)]
    Invalid(#[from] ColorEffectError),
}

/// What a surface was given, in Animate's units. `percent` is the one amount of Brightness
/// (-100 to 100), Tint (0 to 100) and Alpha (0 to 100); Advanced takes a multiplier (-100 to
/// 100) and an offset (-255 to 255) for red, green, blue and alpha.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EffectArgs {
    pub percent: Option<f64>,
    pub color: Option<Rgba8>,
    pub multiply: Option<[f64; 4]>,
    pub add: Option<[f64; 4]>,
}

/// The effect of `style` (one of the names in [`COLOR_STYLES`], case not minded) with `args`.
/// A Tint with no color is refused rather than guessed; Advanced fills what it was not given
/// with no change (100% and 0).
///
/// # Errors
/// An unknown style, a value the style needs that is missing, or one out of its range.
pub fn effect_from(style: &str, args: EffectArgs) -> Result<ColorEffect, ColorEffectEditError> {
    let style = style.trim().to_ascii_lowercase();
    // Narrowed to the document's f32 here, once, after the range is known to be small.
    let unit = |percent: f64| (percent / 100.0) as f32;
    let percent = |name: &'static str| {
        args.percent.map(unit).ok_or(ColorEffectEditError::Missing {
            style: name,
            what: "an amount in percent",
        })
    };
    let effect = match style.as_str() {
        "none" => ColorEffect::None,
        "brightness" => ColorEffect::Brightness(percent("brightness")?),
        "tint" => ColorEffect::Tint {
            color: args.color.ok_or(ColorEffectEditError::Missing {
                style: "tint",
                what: "a color",
            })?,
            amount: percent("tint")?,
        },
        "alpha" => ColorEffect::Alpha(percent("alpha")?),
        "advanced" => {
            let multiply = args.multiply.unwrap_or([100.0; 4]).map(unit);
            let add = args.add.unwrap_or([0.0; 4]).map(|value| value as f32);
            ColorEffect::Advanced(ColorTransform { multiply, add })
        }
        _ => return Err(ColorEffectEditError::UnknownStyle(style)),
    };
    debug_assert!(COLOR_STYLES.contains(&effect.style()));
    effect.validate()?;
    Ok(effect)
}

/// The commands that give the instance `at` names the color effect `effect`, keeping its
/// identity, place, playback, duration and tween: one undo step. `Ok(None)` when it already has
/// that effect.
///
/// # Errors
/// No element there, an element that is not an instance, or an effect out of range.
pub fn set_color_effect(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    effect: ColorEffect,
) -> Result<Option<Vec<Command>>, ColorEffectEditError> {
    let missing = ColorEffectEditError::NoSuchElement(at.start);
    let span = find_span(document, scene, at).ok_or(missing.clone())?;
    let Some(Content::Instance(instance)) = span.element(at.element) else {
        return Err(match span.element(at.element) {
            Some(_) => ColorEffectEditError::NotAnInstance(at.start),
            None => missing,
        });
    };
    if instance.color_effect() == effect {
        return Ok(None);
    }
    let changed = instance.clone().with_color_effect(effect)?;
    replace_element(document, scene, at, Content::Instance(changed))
        .map(Some)
        .ok_or(missing)
}

/// The color effect of the instance `at` names; `None` when there is no instance there.
pub fn color_effect_at(document: &Document, scene: SceneId, at: SpanRef) -> Option<ColorEffect> {
    match find_span(document, scene, at)?.element(at.element)? {
        Content::Instance(instance) => Some(instance.color_effect()),
        _ => None,
    }
}

/// An effect in Animate's units, for a command line or a protocol to print: the style and its
/// values, nothing for none.
pub fn describe(effect: ColorEffect) -> serde_json::Value {
    use serde_json::json;
    let percent = |value: f32| (f64::from(value) * 1000.0).round() / 10.0;
    match effect {
        ColorEffect::None => json!({ "style": "none" }),
        ColorEffect::Brightness(value) => {
            json!({ "style": "brightness", "percent": percent(value) })
        }
        ColorEffect::Tint { color, amount } => json!({
            "style": "tint",
            "percent": percent(amount),
            "color": format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b),
        }),
        ColorEffect::Alpha(value) => json!({ "style": "alpha", "percent": percent(value) }),
        ColorEffect::Advanced(transform) => json!({
            "style": "advanced",
            "multiply": transform.multiply.map(percent),
            "add": transform.add,
        }),
    }
}

#[cfg(test)]
mod tests;

//! Animate's Color Effect on an instance for an agent: brightness, tint, alpha or advanced, set
//! on a keyframe and blended by a motion tween (`flare_tools::color_effect`, as `flare symbol
//! color-effect` and the Properties panel use).

use flare_tools::color_effect::{self, EffectArgs};
use flare_tools::ops::SpanRef;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::color::parse_color;
use crate::ops::{apply, first_scene, target_layer};
use crate::server::{FlareServer, Outcome};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetColorEffect {
    /// Frame the instance's keyframe starts at.
    pub at: u32,
    /// Layer id; the first layer when left out.
    pub layer: Option<String>,
    /// Which of the keyframe's elements, counted from 0 at the bottom.
    #[serde(default)]
    pub element: usize,
    /// "none", "brightness", "tint", "alpha" or "advanced".
    pub style: String,
    /// Brightness (-100 to 100), tint (0 to 100) or alpha (0 to 100), in percent.
    pub amount: Option<f64>,
    /// The tint's color, RRGGBB with or without '#'.
    pub color: Option<String>,
    /// Advanced: red, green, blue and alpha multipliers in percent (-100 to 100); 100 each
    /// when left out.
    pub multiply: Option<[f64; 4]>,
    /// Advanced: red, green, blue and alpha offsets (-255 to 255); 0 each when left out.
    pub add: Option<[f64; 4]>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetColorEffect {
    /// Frame the instance's keyframe starts at.
    pub at: u32,
    pub layer: Option<String>,
    #[serde(default)]
    pub element: usize,
}

#[tool_router(router = color_effect_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Color Effect: give the symbol instance whose keyframe starts at `at` a brightness, tint, alpha or advanced color change, in Animate's units, as one undo step. A motion tween blends it toward the next keyframe's effect, so fades and color changes need no redrawing (needs write access)."
    )]
    fn set_color_effect(&self, Parameters(a): Parameters<SetColorEffect>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let color = a.color.as_deref().map(parse_color).transpose()?;
            let effect = color_effect::effect_from(
                &a.style,
                EffectArgs {
                    percent: a.amount,
                    color,
                    multiply: a.multiply,
                    add: a.add,
                },
            )
            .map_err(|e| e.to_string())?;
            let scene = first_scene(state)?;
            let at = SpanRef {
                layer: target_layer(state, a.layer.as_deref())?,
                start: a.at,
                element: a.element,
            };
            let commands =
                color_effect::set_color_effect(state.session.document(), scene, at, effect)
                    .map_err(|e| e.to_string())?;
            let mut out = match commands {
                Some(commands) => apply(state, commands)?,
                None => json!({ "revision": state.session.revision(), "unchanged": true }),
            };
            out["color_effect"] = color_effect::describe(effect);
            Ok(out)
        })
    }

    #[tool(
        description = "The Color Effect of the symbol instance whose keyframe starts at `at`, in Animate's units (style, percent, color, or advanced multipliers and offsets)."
    )]
    fn get_color_effect(&self, Parameters(a): Parameters<GetColorEffect>) -> Outcome {
        self.read(|state| {
            let scene = first_scene(state)?;
            let at = SpanRef {
                layer: target_layer(state, a.layer.as_deref())?,
                start: a.at,
                element: a.element,
            };
            let effect = color_effect::color_effect_at(state.session.document(), scene, at)
                .ok_or_else(|| {
                    format!(
                        "no symbol instance starts at frame {} there; a color effect goes on an instance",
                        a.at
                    )
                })?;
            Ok(json!({ "frame": a.at, "color_effect": color_effect::describe(effect) }))
        })
    }
}

//! Interpolation tools: the same behaviour as `flare tween`, from `flare_tools::tween`.

use flare_tools::ops::{self, SpanRef};
use flare_tools::tween::{bitmap_inbetweens, spec};
use flare_tween::raster::FlowParams;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::json;

use super::export::{export_dir, fresh, write_fresh};
use crate::color::safe_file_name_with;
use crate::ops::{apply, first_scene, target_layer};
use crate::params::{BitmapInbetweens, EvalCurve, Inbetween, SetInterpolation};
use crate::server::{FlareServer, Outcome};

#[tool_router(router = tween_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "List the interpolation families, easings and handle types a keyframe can use."
    )]
    fn list_easings(&self) -> Outcome {
        Ok(json!({
            "families": spec::families().iter()
                .map(|f| json!({ "name": f.name, "eased": f.eased })).collect::<Vec<_>>(),
            "easings": spec::easing_names(),
            "handle_types": spec::handle_names(),
        })
        .to_string())
    }

    #[tool(
        description = "Evaluate an interpolation curve: the fraction of the change made at time t (0 to 1)."
    )]
    fn eval_curve(&self, Parameters(a): Parameters<EvalCurve>) -> Outcome {
        let value = spec::eval(
            &a.family,
            a.easing.as_deref(),
            a.handle.as_deref(),
            a.handles,
            a.t,
        )?;
        Ok(json!({ "t": a.t, "value": value }).to_string())
    }

    #[tool(
        description = "Set the interpolation (family, easing, handle type) of the tween that starts at a keyframe, or clear it by omitting family. With `property` (position, rotation, scale or color) only that part of a classic tween eases by it, as Animate's separate custom eases; omitting family then makes it follow the keyframe's again (needs write access)."
    )]
    fn set_interpolation(&self, Parameters(a): Parameters<SetInterpolation>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let interp = a
                .family
                .as_deref()
                .map(|f| spec::build_interp(f, a.easing.as_deref(), a.handle.as_deref(), a.handles))
                .transpose()?;
            let scene = first_scene(state)?;
            let layer = target_layer(state, a.layer.as_deref())?;
            let span = SpanRef {
                layer,
                start: a.at,
                element: 0,
            };
            let document = state.session.document();
            let commands = match a.property.as_deref() {
                None => ops::set_interpolation(document, scene, span, interp),
                Some(name) => {
                    let part = flare_document::TweenProperty::parse(name).ok_or_else(|| {
                        format!("`property` is position, rotation, scale or color, not {name:?}")
                    })?;
                    ops::set_property_ease(document, scene, span, part, interp)
                }
            }
            .ok_or_else(|| {
                format!(
                    "no keyframe at frame {} or it already has that interpolation",
                    a.at
                )
            })?;
            apply(state, commands)
        })
    }

    #[tool(
        description = "Bake in-between keyframes inside the keyframe at `at`, blended toward the next keyframe along its curve; strokes are matched point by point (needs write access)."
    )]
    fn create_inbetweens(&self, Parameters(a): Parameters<Inbetween>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let scene = first_scene(state)?;
            let layer = target_layer(state, a.layer.as_deref())?;
            let span = SpanRef {
                layer,
                start: a.at,
                element: 0,
            };
            let commands = ops::create_inbetweens(state.session.document(), scene, span, a.count)
                .map_err(|e| e.to_string())?;
            apply(state, commands)
        })
    }

    #[tool(
        description = "Write the pictures between two bitmap keyframes as PNG files `<name>-001.png` and so on in the export directory (disabled when none is configured). The project is not changed."
    )]
    fn bitmap_inbetweens(&self, Parameters(a): Parameters<BitmapInbetweens>) -> Outcome {
        self.read(|state| {
            let dir = export_dir(state)?;
            let scene = first_scene(state)?;
            let layer = target_layer(state, a.layer.as_deref())?;
            let at = |start| SpanRef {
                layer,
                start,
                element: 0,
            };
            let defaults = FlowParams::default();
            let params = FlowParams {
                levels: a.levels.unwrap_or(defaults.levels),
                iterations: a.iterations.unwrap_or(defaults.iterations),
                window: a.window.unwrap_or(defaults.window),
            };
            let frames = bitmap_inbetweens(
                state.session.document(),
                scene,
                at(a.from),
                at(a.to),
                a.count,
                params,
            )
            .map_err(|e| e.to_string())?;
            let mut outs = Vec::with_capacity(frames.frames.len());
            for i in 1..=frames.frames.len() {
                let name = safe_file_name_with(&format!("{}-{i:03}", a.name), "png")?;
                outs.push(fresh(&dir, &name)?);
            }
            let mut written = Vec::with_capacity(outs.len());
            for (out, rgba) in outs.iter().zip(&frames.frames) {
                let png = flare_runtime::rgba_png(frames.width, frames.height, rgba)?;
                write_fresh(out, &png)?;
                written.push(out.to_string_lossy().into_owned());
            }
            Ok(json!({ "width": frames.width, "height": frames.height, "frames": written }))
        })
    }
}

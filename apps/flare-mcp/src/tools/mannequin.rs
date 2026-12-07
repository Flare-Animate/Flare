//! The reference mannequin: what a figure can be, a picture of one, and placing one on a layer
//! to draw over.

use flare_editor::model_library;
use flare_mannequin::{Board, CustomModel, Look, Mannequin, Marks, Placement, Request};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::json;

use super::export::{export_dir, fresh, write_fresh};
use crate::color::{safe_file_name_with, safe_name};
use crate::ops::{apply, first_scene, target_layer};
use crate::params_mannequin::{PictureMannequin, PlaceMannequin};
use crate::server::{FlareServer, Outcome, State};

/// Longest layer name taken.
const MAX_NAME: usize = 256;

/// The marks of the person in `picture`, a file in the export directory.
fn picture_marks(state: &State, picture: &str) -> Result<String, String> {
    let dir = export_dir(state)?
        .canonicalize()
        .map_err(|e| format!("cannot resolve the export directory: {e}"))?;
    let name = safe_name(picture)?;
    let path = dir
        .join(name)
        .canonicalize()
        .map_err(|e| format!("cannot resolve {picture} in the export directory: {e}"))?;
    if !path.starts_with(&dir) {
        return Err("the picture must stay inside the export directory".to_owned());
    }
    let size = std::fs::metadata(&path)
        .map_err(|e| format!("cannot inspect {picture}: {e}"))?
        .len();
    if size > flare_import::MAX_STILL_BYTES as u64 {
        return Err(format!("{picture} is too large for a picture"));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("cannot read {picture}: {e}"))?;
    Ok(flare_pose::find_pose_in_file(name, &bytes)?.to_json())
}

/// What the figure is asked to be, as both tools take it.
struct Ask {
    figure: Option<serde_json::Value>,
    body: Option<String>,
    preset: Option<String>,
    marks: Option<serde_json::Value>,
    /// The marks found in a picture, as JSON.
    found: Option<String>,
    joints: Option<std::collections::BTreeMap<String, [f64; 3]>>,
    reach: Option<std::collections::BTreeMap<String, [f64; 3]>>,
    facing: Option<String>,
    yaw: Option<f64>,
    pitch: Option<f64>,
    fov: Option<f64>,
}

impl Ask {
    fn build(self) -> Result<Mannequin, String> {
        Request {
            figure: self.figure.as_ref().map(serde_json::Value::to_string),
            body: self.body,
            preset: self.preset,
            pose: None,
            marks: match (self.found, &self.marks) {
                (Some(_), Some(_)) => return Err("give marks or a picture, not both".to_owned()),
                (Some(found), None) => Some(found),
                (None, marks) => marks.as_ref().map(serde_json::Value::to_string),
            },
            joints: self.joints.unwrap_or_default().into_iter().collect(),
            reach: self.reach.unwrap_or_default().into_iter().collect(),
            facing: self.facing,
            yaw: self.yaw,
            pitch: self.pitch,
            fov: self.fov,
        }
        .build()
        .map_err(|e| e.to_string())
    }
}

/// The figure standing in a picture `width` by `height`, nine tenths as tall as it.
fn picture_png(
    figure: &Mannequin,
    model: Option<&CustomModel>,
    width: u32,
    height: u32,
    guides: bool,
) -> Result<Vec<u8>, String> {
    let (w, h) = (f64::from(width), f64::from(height));
    let tall = (h * 0.9).min(w * 1.6);
    let placement = Placement::new([w / 2.0, h / 2.0], tall)
        .ok_or_else(|| "the picture is too small".to_owned())?;
    let look = Look {
        guides,
        ..Look::default()
    };
    let picture = figure
        .render_with(model, placement, width, height, look)
        .ok_or_else(|| "the picture is too large".to_owned())?;
    flare_runtime::rgba_png(width, height, picture.rgba())
}

#[tool_router(router = mannequin_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "List what the reference mannequin can be: its bodies, built-in poses, proportions with their ranges, joints with how far each bends, twists and swings (degrees), the hands and feet that can reach for a point, the parts marked on a picture to copy a pose from, and the sides it can be seen square from. Includes an example figure and example marks (where the figure stands on a 600 by 800 picture)."
    )]
    fn list_mannequin(&self) -> Outcome {
        self.read(|_| {
            let mut catalog = flare_mannequin::catalog();
            let example: serde_json::Value =
                serde_json::from_str(&Mannequin::default().to_json()).map_err(|e| e.to_string())?;
            catalog["example"] = example;
            let board = Board::new([600.0, 800.0]).ok_or("no example picture")?;
            let marks: serde_json::Value =
                serde_json::from_str(&Marks::from_figure(&Mannequin::default(), &board).to_json())
                    .map_err(|e| e.to_string())?;
            catalog["example_marks"] = marks;
            Ok(catalog)
        })
    }

    #[tool(
        description = "Picture the posed reference mannequin as a shaded 3D figure (guide lines, outline and floor shadow, see-through elsewhere) in a PNG in the export directory, to look at a pose before placing it (disabled when no export directory is configured). `picture` (a file in the export directory) poses it as the person in that picture."
    )]
    fn picture_mannequin(&self, Parameters(args): Parameters<PictureMannequin>) -> Outcome {
        self.read(|state| {
            let figure = Ask {
                figure: args.figure,
                body: args.body,
                preset: args.preset,
                marks: args.marks,
                found: args
                    .picture
                    .as_deref()
                    .map(|p| picture_marks(state, p))
                    .transpose()?,
                joints: args.joints,
                reach: args.reach,
                facing: args.facing,
                yaw: args.yaw,
                pitch: args.pitch,
                fov: args.fov,
            }
            .build()?;
            let (width, height) = (args.width.unwrap_or(600), args.height.unwrap_or(800));
            let sides = 16..=flare_mannequin::MAX_PICTURE_SIDE;
            if !(sides.contains(&width) && sides.contains(&height)) {
                return Err(format!(
                    "the picture's width and height are each 16 to {}",
                    sides.end()
                ));
            }
            let dir = export_dir(state)?;
            let out = fresh(&dir, &safe_file_name_with(&args.name, "png")?)?;
            let model = args
                .model
                .as_deref()
                .map(|name| model_library::load(state.session.document(), name))
                .transpose()
                .map_err(|e| e.to_string())?;
            let bytes = picture_png(
                &figure,
                model.as_ref(),
                width,
                height,
                args.guides.unwrap_or(true),
            )?;
            write_fresh(&out, &bytes)?;
            Ok(json!({ "path": out.to_string_lossy(), "width": width, "height": height }))
        })
    }

    #[tool(
        description = "Pose the reference mannequin and place it as a shaded picture of the 3D figure to draw over (x, y and height say where and how large): on a new layer at the top of the first scene, or with `layer` into that layer's keyframe at `frame` beside the figures already there, or with `new_keyframe` as a keyframe of its own from `frame`, or with `under` as a locked guide at the bottom of the layers below every drawing, on the stage and in no export (shown half see-through while editing; hide or delete the layer before exporting). `picture` (a photo or drawing of a person in the export directory) finds the person and gives the figure their pose. One undo step (needs write access)."
    )]
    fn place_mannequin(&self, Parameters(args): Parameters<PlaceMannequin>) -> Outcome {
        self.write(args.expected_revision, |state| {
            let figure = Ask {
                figure: args.figure,
                body: args.body,
                preset: args.preset,
                marks: args.marks,
                found: args
                    .picture
                    .as_deref()
                    .map(|p| picture_marks(state, p))
                    .transpose()?,
                joints: args.joints,
                reach: args.reach,
                facing: args.facing,
                yaw: args.yaw,
                pitch: args.pitch,
                fov: args.fov,
            }
            .build()?;
            let name = args.name.unwrap_or_else(|| "Mannequin".to_owned());
            if name.trim().is_empty() || name.chars().count() > MAX_NAME {
                return Err(format!(
                    "the layer needs a name of 1 to {MAX_NAME} characters"
                ));
            }
            let scene = first_scene(state)?;
            let stage = state.session.document().stage();
            let (w, h) = (f64::from(stage.width()), f64::from(stage.height()));
            let placement = Placement::new(
                [args.x.unwrap_or(w / 2.0), args.y.unwrap_or(h / 2.0)],
                args.height.unwrap_or(h * 0.8),
            )
            .ok_or_else(|| {
                format!(
                    "x and y must be numbers and height from above 0 to {}",
                    flare_mannequin::MAX_PLACEMENT_HEIGHT
                )
            })?;
            let frame = args.frame.unwrap_or(0);
            let document = state.session.document();
            let model = args
                .model
                .as_deref()
                .map(|name| model_library::load(document, name))
                .transpose()
                .map_err(|e| e.to_string())?;
            let dressed = flare_tools::mannequin::Dressed::new(&figure, model.as_ref());
            if args.under.unwrap_or(false)
                && (args.layer.is_some() || args.new_keyframe.unwrap_or(false))
            {
                return Err(
                    "under is a layer of its own: not with layer or new_keyframe".to_owned(),
                );
            }
            let placed = match args.layer.as_deref() {
                None if args.under.unwrap_or(false) => flare_tools::mannequin::place_under(
                    document, scene, frame, dressed, placement, &name,
                ),
                None if args.new_keyframe.unwrap_or(false) => {
                    return Err("new_keyframe needs the layer to place it on".to_owned());
                }
                None => {
                    flare_tools::mannequin::place(document, scene, frame, dressed, placement, &name)
                }
                Some(text) => {
                    let layer = target_layer(state, Some(text))?;
                    let keyframe = if args.new_keyframe.unwrap_or(false) {
                        flare_tools::mannequin::Keyframe::New
                    } else {
                        flare_tools::mannequin::Keyframe::Join
                    };
                    flare_tools::mannequin::place_onto(
                        state.session.document(),
                        scene,
                        frame,
                        dressed,
                        placement,
                        layer,
                        keyframe,
                        &name,
                    )
                }
            }
            .map_err(|e| format!("cannot place the mannequin: {e}"))?;
            let mut out = apply(state, placed.commands)?;
            out["layer"] = json!(placed.layer.as_uuid());
            out["bitmap"] = json!({ "width": placed.size.0, "height": placed.size.1 });
            out["keyframe"] = json!(placed.at.start);
            out["element"] = json!(placed.at.element);
            Ok(out)
        })
    }
}

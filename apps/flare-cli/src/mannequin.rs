//! `flare mannequin`: the reference mannequin from the command line. What a figure is, its
//! picture and how it is placed are `flare_mannequin` and `flare_tools::mannequin`; this reads
//! and writes files and prints.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use clap::{Args, Subcommand};
use flare_editor::model_library;
use flare_mannequin::{
    Board, CustomModel, Look, MAX_FIGURE_BYTES, MAX_MARK, MAX_MODEL_FILE_BYTES, MAX_PICTURE_SIDE,
    Marks, Placement, Request,
};
use serde_json::{Value, json};

#[derive(Subcommand)]
pub enum MannequinCommand {
    /// List the bodies, built-in poses, proportions (with their ranges) and joints (with how far
    /// each turns, in degrees).
    Presets,
    /// Print a figure as JSON: the form `--figure` reads and the desktop panel keeps.
    Figure {
        #[command(flatten)]
        look: LookArgs,
    },
    /// Print marks, the form `--marks` reads: where the person's head, neck, shoulders, elbows,
    /// hands, hips, knees and feet are in the `--picture` given, or else where the figure's lie
    /// on a picture of this size seen from the front.
    Marks {
        #[command(flatten)]
        look: LookArgs,
        /// The picture's size, in its own units (pixels).
        #[arg(long, default_value_t = 900.0)]
        width: f64,
        #[arg(long, default_value_t = 1200.0)]
        height: f64,
    },
    /// Write a PNG of the figure shaded as a 3D drawing figure, with its guide lines, outline
    /// and shadow on the floor, see-through elsewhere.
    Picture {
        out: PathBuf,
        #[command(flatten)]
        look: LookArgs,
        /// The picture's size in pixels.
        #[arg(long, default_value_t = 600)]
        width: u32,
        #[arg(long, default_value_t = 800)]
        height: u32,
        /// Leave out the guide lines.
        #[arg(long)]
        no_guides: bool,
        /// A model file of your own (glTF, GLB or OBJ) for the figure to wear.
        #[arg(long)]
        model_file: Option<PathBuf>,
    },
    /// Add a model of your own (glTF, GLB or OBJ, up to 8 MiB, triangles only) to the project, for
    /// the mannequin to wear in place of its built-in body; one of the same name is replaced.
    /// One undo step.
    Import {
        path: PathBuf,
        /// The model file.
        model: PathBuf,
        /// The name the project keeps it by; the file's name by default.
        #[arg(long)]
        name: Option<String>,
    },
    /// List the models the project holds.
    Models { path: PathBuf },
    /// Take a model out of the project. One undo step.
    RemoveModel { path: PathBuf, name: String },
    /// Place the figure, shaded as the panel shows it, as a picture on a new layer at the
    /// top of the first scene, from `--frame` to the end of the scene, drawn half see-through
    /// while editing, as one undo step.
    Place {
        path: PathBuf,
        #[command(flatten)]
        look: LookArgs,
        /// Where the figure's middle goes on the stage; the stage's middle by default.
        #[arg(long)]
        x: Option<f64>,
        #[arg(long)]
        y: Option<f64>,
        /// How tall the figure stands, in stage units; four fifths of the stage by default.
        #[arg(long)]
        height: Option<f64>,
        #[arg(long, default_value_t = 0)]
        frame: u32,
        /// The new layer's name (and the picture's in the library).
        #[arg(long, default_value = "Mannequin")]
        name: String,
        /// An existing layer to place it on, by id (`flare info` lists them), instead of a new
        /// one: into its keyframe at `--frame`, beside what it holds, or a keyframe of its own
        /// there when it shows nothing at that frame.
        #[arg(long)]
        layer: Option<uuid::Uuid>,
        /// With `--layer`: a keyframe of its own from `--frame`, cutting short the one shown
        /// there, so each stretch of frames can hold another figure.
        #[arg(long, requires = "layer")]
        new_keyframe: bool,
        /// A guide to draw over: a locked reference layer at the bottom of the layers, below
        /// every drawing, shown on the stage and in no export, see-through (change it with
        /// `flare layer opacity`, hide it with `flare layer hide`).
        #[arg(long, conflicts_with_all = ["layer", "new_keyframe"])]
        under: bool,
        /// The figure wears this model of the project's (`flare mannequin models` lists them)
        /// in place of its built-in body.
        #[arg(long)]
        model: Option<String>,
    },
}

/// What the figure looks like, each laid over the one before.
#[derive(Args)]
pub struct LookArgs {
    /// A figure file, as `flare mannequin figure` prints it.
    #[arg(long)]
    figure: Option<PathBuf>,
    /// male or female.
    #[arg(long)]
    body: Option<String>,
    /// A built-in pose (see `flare mannequin presets`).
    #[arg(long)]
    pose: Option<String>,
    /// A pose file: {"joints": {"left_elbow": [bend, twist, side], ...}, "lift": [x, y, z]}.
    #[arg(long)]
    pose_file: Option<PathBuf>,
    /// Marks on a picture of a person, to copy their pose from as if the picture showed them
    /// from the front: {"marks": {"left_elbow": [x, y], ...}, "depth": {"left_elbow":
    /// "nearer"}}, x right and y down in the picture's pixels (`flare mannequin marks` prints a
    /// start). Needs both hips and the neck; applied after the pose, before the joints.
    #[arg(long, conflicts_with = "picture")]
    marks: Option<PathBuf>,
    /// A picture of a person (PNG, JPEG, WebP and the other kinds Flare imports): the person is
    /// found in it and the figure takes their pose, as if the picture showed them from the
    /// front. Applied where `--marks` would be.
    #[arg(long)]
    picture: Option<PathBuf>,
    /// One joint, as joint=bend,twist,side in degrees (left_knee=45,0,0); may be repeated.
    #[arg(long = "joint", value_parser = flare_mannequin::parse_joint_setting)]
    joints: Vec<(String, [f64; 3])>,
    /// A hand or a foot pulled to a point, as end=x,y,z: x to the figure's left, y up from the
    /// ground, z to its front, the figure one unit tall (left_wrist=0.2,0.7,0.15); the arm or
    /// leg bends to follow. May be repeated.
    #[arg(long = "reach", value_parser = flare_mannequin::parse_reach_setting, allow_hyphen_values = true)]
    reach: Vec<(String, [f64; 3])>,
    /// A side to see it square from: front, back, left, right, top or bottom (before the turn
    /// and tilt, which change it).
    #[arg(long)]
    facing: Option<String>,
    /// Degrees the figure is turned to its left.
    #[arg(long, allow_hyphen_values = true)]
    yaw: Option<f64>,
    /// Degrees the view looks down on it (negative looks up).
    #[arg(long, allow_hyphen_values = true)]
    pitch: Option<f64>,
    /// Field of view in degrees; 0 is flat.
    #[arg(long)]
    fov: Option<f64>,
}

/// The marks of the person in the picture at `path`.
fn found_marks(path: &Path) -> Result<Marks> {
    let meta =
        std::fs::metadata(path).with_context(|| format!("cannot read {}", path.display()))?;
    if meta.len() > flare_import::MAX_STILL_BYTES as u64 {
        bail!("{} is too large for a picture", path.display());
    }
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    let name = path.to_string_lossy();
    flare_pose::find_pose_in_file(&name, &bytes).map_err(|e| anyhow!(e))
}

/// A model file, read up to its limit and no further.
fn read_model(path: &Path) -> Result<Vec<u8>> {
    let meta =
        std::fs::metadata(path).with_context(|| format!("cannot read {}", path.display()))?;
    if meta.len() > MAX_MODEL_FILE_BYTES as u64 {
        bail!(
            "{} is too large for a model: the most is {MAX_MODEL_FILE_BYTES} bytes",
            path.display()
        );
    }
    std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))
}

fn read_small(path: &Path) -> Result<String> {
    let meta =
        std::fs::metadata(path).with_context(|| format!("cannot read {}", path.display()))?;
    if meta.len() > MAX_FIGURE_BYTES as u64 {
        bail!("{} is too large for a mannequin file", path.display());
    }
    std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))
}

impl LookArgs {
    fn build(self) -> Result<flare_mannequin::Mannequin> {
        Request {
            figure: self.figure.as_deref().map(read_small).transpose()?,
            body: self.body,
            preset: self.pose,
            pose: self.pose_file.as_deref().map(read_small).transpose()?,
            marks: match (&self.marks, &self.picture) {
                (_, Some(picture)) => Some(found_marks(picture)?.to_json()),
                (Some(file), None) => Some(read_small(file)?),
                (None, None) => None,
            },
            joints: self.joints,
            reach: self.reach,
            facing: self.facing,
            yaw: self.yaw,
            pitch: self.pitch,
            fov: self.fov,
        }
        .build()
        .map_err(|e| anyhow!(e))
    }
}

pub fn run(op: MannequinCommand) -> Result<Value> {
    match op {
        MannequinCommand::Presets => Ok(flare_mannequin::catalog()),
        MannequinCommand::Figure { look } => {
            let figure = look.build()?;
            Ok(serde_json::from_str(&figure.to_json())?)
        }
        MannequinCommand::Marks {
            look,
            width,
            height,
        } => {
            if let Some(picture) = &look.picture {
                return Ok(serde_json::from_str(&found_marks(picture)?.to_json())?);
            }
            let figure = look.build()?;
            let board = Board::new([width, height]).with_context(|| {
                format!("the picture's width and height are each 1 to {MAX_MARK}")
            })?;
            Ok(serde_json::from_str(
                &Marks::from_figure(&figure, &board).to_json(),
            )?)
        }
        MannequinCommand::Picture {
            out,
            look,
            width,
            height,
            no_guides,
            model_file,
        } => {
            let figure = look.build()?;
            let model = model_file
                .as_deref()
                .map(|file| CustomModel::from_file(&read_model(file)?).map_err(|e| anyhow!(e)))
                .transpose()?;
            let sides = 16..=MAX_PICTURE_SIDE;
            if !(sides.contains(&width) && sides.contains(&height)) {
                bail!("the picture's width and height are each 16 to {MAX_PICTURE_SIDE}");
            }
            let (w, h) = (f64::from(width), f64::from(height));
            let placement = Placement::new([w / 2.0, h / 2.0], (h * 0.9).min(w * 1.6))
                .context("the picture is too small")?;
            let look = Look {
                guides: !no_guides,
                ..Look::default()
            };
            let picture = figure
                .render_with(model.as_ref(), placement, width, height, look)
                .context("the picture is too large")?;
            let bytes =
                flare_runtime::rgba_png(width, height, picture.rgba()).map_err(|e| anyhow!(e))?;
            std::fs::write(&out, bytes)
                .with_context(|| format!("cannot write {}", out.display()))?;
            Ok(json!({ "path": out, "width": width, "height": height }))
        }
        MannequinCommand::Import { path, model, name } => {
            let name = match name {
                Some(name) => name,
                None => model
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .context("the model's file has no name; give one with --name")?
                    .to_owned(),
            };
            let bytes = read_model(&model)?;
            let mut session = crate::project::open_session(&path)?;
            let (command, stored) = model_library::import(session.document(), &name, &bytes)?;
            session.apply([command])?;
            crate::project::commit_session(&session, &path)?;
            Ok(json!({
                "model": stored.name, "vertices": stored.vertices,
                "triangles": stored.triangles, "bytes": stored.bytes,
            }))
        }
        MannequinCommand::Models { path } => {
            let session = crate::project::open_session(&path)?;
            let models: Vec<Value> = model_library::list(session.document())
                .into_iter()
                .map(|m| json!({ "model": m.name, "vertices": m.vertices, "triangles": m.triangles, "bytes": m.bytes }))
                .collect();
            Ok(json!({ "models": models }))
        }
        MannequinCommand::RemoveModel { path, name } => {
            let mut session = crate::project::open_session(&path)?;
            let command = model_library::remove(session.document(), &name)?;
            session.apply([command])?;
            crate::project::commit_session(&session, &path)?;
            Ok(json!({ "removed": name.trim() }))
        }
        MannequinCommand::Place {
            path,
            look,
            x,
            y,
            height,
            frame,
            name,
            layer,
            new_keyframe,
            under,
            model,
        } => {
            let figure = look.build()?;
            let mut session = crate::project::open_session(&path)?;
            let model = model
                .as_deref()
                .map(|name| model_library::load(session.document(), name))
                .transpose()?;
            let dressed = flare_tools::mannequin::Dressed::new(&figure, model.as_ref());
            let scene = session
                .document()
                .scenes()
                .first()
                .context("the document has no scene")?
                .id();
            let stage = session.document().stage();
            let (w, h) = (f64::from(stage.width()), f64::from(stage.height()));
            let height = height.unwrap_or(h * 0.8);
            let placement = Placement::new([x.unwrap_or(w / 2.0), y.unwrap_or(h / 2.0)], height)
                .with_context(|| {
                    format!(
                        "the figure needs a place that is a number and a height from above 0 to {}",
                        flare_mannequin::MAX_PLACEMENT_HEIGHT
                    )
                })?;
            let document = session.document();
            let placed = match layer {
                None if under => flare_tools::mannequin::place_under(
                    document, scene, frame, dressed, placement, &name,
                ),
                None => {
                    flare_tools::mannequin::place(document, scene, frame, dressed, placement, &name)
                }
                Some(id) => {
                    let layer = document.scenes()[0]
                        .timeline()
                        .layers()
                        .iter()
                        .find(|l| *l.id().as_uuid() == id)
                        .with_context(|| format!("no layer {id} in the first scene"))?
                        .id();
                    let keyframe = if new_keyframe {
                        flare_tools::mannequin::Keyframe::New
                    } else {
                        flare_tools::mannequin::Keyframe::Join
                    };
                    flare_tools::mannequin::place_onto(
                        document, scene, frame, dressed, placement, layer, keyframe, &name,
                    )
                }
            }
            .map_err(|e| anyhow!("cannot place the mannequin: {e}"))?;
            session.apply(placed.commands)?;
            crate::project::commit_session(&session, &path)?;
            Ok(json!({
                "layer": placed.layer.as_uuid(),
                "bitmap": { "width": placed.size.0, "height": placed.size.1 },
                "frame": frame,
                "keyframe": placed.at.start,
                "element": placed.at.element,
            }))
        }
    }
}

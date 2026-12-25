//! Layer Depth on the command line: `flare layer depth`, `remove-depth-key`, `clear-depth-keys`,
//! `attach` and `detach`, each one undo step, through `flare_commands::layers`.

use std::path::Path;

use anyhow::{Context, Result};
use clap::Args;
use flare_commands::layers;
use serde_json::{Value, json};
use uuid::Uuid;

use super::*;

/// The depth operations' place: `layer_op` hands them the values with the place.
impl LayerPlace {
    /// A place for `move`, with no depth values.
    pub fn at(before: Option<Uuid>, folder: Option<Uuid>) -> Self {
        Self {
            before,
            folder,
            depth: LayerDepthArgs::default(),
        }
    }

    /// The place with the depth values of a depth operation.
    pub fn with_depth(self, depth: LayerDepthArgs) -> Self {
        Self { depth, ..self }
    }
}

impl LayerOperation {
    /// Whether the operation is one of Layer Depth's.
    pub fn is_depth(self) -> bool {
        matches!(
            self,
            Self::Depth | Self::RemoveDepthKey | Self::ClearDepthKeys | Self::Attach | Self::Detach
        )
    }
}

/// The values the depth operations take: `--depth` in pixels behind the stage (negative: in front),
/// and `--frame`, the frame a key is on.
#[derive(Debug, Clone, Copy, Default, Args)]
pub struct LayerDepthArgs {
    /// For `depth`: the depth in pixels behind the stage (negative: in front). With `--frame` it is
    /// keyed on that frame instead.
    #[arg(long, allow_hyphen_values = true)]
    pub depth: Option<f64>,
    /// For `depth`, `remove-depth-key` and `clear-depth-keys`: the frame the key is on.
    #[arg(long)]
    pub frame: Option<u32>,
}

/// Layer depth (Animate's Layer Depth) as one undo step: the layer's depth behind the stage (or a
/// key at `frame`), a key removed, the keys cleared, or the layer attached to or detached from the
/// camera. `changed` is false when the layer already is so.
pub fn layer_depth(
    path: &Path,
    layer: Option<Uuid>,
    op: LayerOperation,
    args: LayerDepthArgs,
) -> Result<Value> {
    let LayerDepthArgs { depth, frame } = args;
    let mut session = open(path)?;
    let (scene, layer) = target_layer(&session, layer)?;
    let document = session.document();
    let commands = match op {
        LayerOperation::Depth => {
            let depth = depth
                .context("depth needs --depth, in pixels behind the stage (negative: in front)")?;
            match frame {
                Some(frame) => layers::key_depth(document, scene, layer, frame, depth)?,
                None => layers::set_depth(document, scene, layer, depth)?,
            }
        }
        LayerOperation::RemoveDepthKey => {
            let frame = frame.context("remove-depth-key needs --frame")?;
            layers::remove_depth_key(document, scene, layer, frame)?
        }
        LayerOperation::ClearDepthKeys => {
            layers::clear_depth_keys(document, scene, layer, frame.unwrap_or(0))?
        }
        LayerOperation::Attach => layers::set_attached(document, scene, layer, true)?,
        LayerOperation::Detach => layers::set_attached(document, scene, layer, false)?,
        other => anyhow::bail!("{other:?} is not a depth operation"),
    };
    let changed = !commands.is_empty();
    session.apply(commands)?;
    commit(&session, path)?;
    Ok(json!({ "applied": format!("{op:?}"), "layer": layer.as_uuid(), "changed": changed }))
}

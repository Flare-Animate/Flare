//! Portable shader graph assets for headless projects.

use std::fs::File;
use std::io::Read;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use flare_core::Rgba8;
use flare_render::{StillFormat, apply_shader_stack};
use serde_json::{Value, json};

use crate::project;

const MAX_SHADER_FILE_BYTES: u64 = flare_import::MAX_SHADER_GRAPH_FILE_BYTES as u64;
/// The most edits one command makes, so a list cannot run without end.
const MAX_EDITS: usize = 1024;

#[derive(Subcommand)]
pub(crate) enum ShaderCommand {
    /// List named shader graphs stored in a project.
    List { path: PathBuf },
    /// Import a bounded Flare graph JSON file as a named asset.
    Import {
        path: PathBuf,
        name: String,
        graph: PathBuf,
    },
    /// Add a new graph to start from: the picture passed through unchanged. A name the project
    /// has is refused.
    New { path: PathBuf, name: String },
    /// List the kinds of node: what each is called, what its inputs take and what it gives.
    Ops,
    /// List a graph's nodes: each one's number, op, inputs and settings, and the output.
    Show { path: PathBuf, name: String },
    /// Edit a graph's nodes, all or none, as one undo step. Each `--edit` is a JSON object, as
    /// `{"edit":"add_node","op":"sin"}`, `{"edit":"set_value","node":0,"value":0.5}`,
    /// `{"edit":"set_channel","node":1,"channel":2}`, `{"edit":"connect","node":5,"slot":0,
    /// "source":7}`, `{"edit":"remove_node","node":3}`, `{"edit":"set_output","node":5}` or
    /// `{"edit":"prune"}`; `--file` holds a JSON list of them. A connection may run from a later
    /// node to an earlier one (the graph is put in order again); a loop or a number where a color
    /// goes is refused.
    Edit {
        path: PathBuf,
        name: String,
        #[arg(long = "edit")]
        edits: Vec<String>,
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Take a named graph out of the project (one undo step in the apps).
    Remove { path: PathBuf, name: String },
    /// Export a named graph in Flare's versioned JSON interchange form.
    Export {
        path: PathBuf,
        name: String,
        out: PathBuf,
    },
    /// Render a project frame with an ordered stack of its named shader graphs to a PNG.
    Render {
        path: PathBuf,
        out: PathBuf,
        #[arg(long = "shader", required = true)]
        shaders: Vec<String>,
        #[arg(long, default_value_t = 0)]
        frame: u32,
        #[arg(long)]
        width: Option<u32>,
        #[arg(long)]
        height: Option<u32>,
        #[arg(long)]
        transparent: bool,
    },
}

pub(crate) fn run(command: ShaderCommand) -> Result<Value> {
    match command {
        ShaderCommand::List { path } => {
            let session = project::open_session(&path)?;
            Ok(json!({
                "shader_graphs": session.document().shader_assets().iter().map(|asset| {
                    json!({"name": asset.name(), "nodes": asset.graph().nodes().len()})
                }).collect::<Vec<_>>()
            }))
        }
        ShaderCommand::New { path, name } => {
            let mut session = project::open_session(&path)?;
            let command = flare_editor::shader_library::create_graph(session.document(), &name)?;
            session.apply([command])?;
            project::commit_session(&session, &path)?;
            let asset = flare_editor::shader_library::find(session.document(), &name)
                .context("the graph was not stored")?;
            let mut out = flare_editor::shader_edit::describe(asset.graph());
            out["created"] = json!(name.trim());
            Ok(out)
        }
        ShaderCommand::Ops => Ok(flare_editor::shader_edit::catalog()),
        ShaderCommand::Show { path, name } => {
            let session = project::open_session(&path)?;
            let asset = flare_editor::shader_library::find(session.document(), &name)
                .with_context(|| format!("shader graph {name:?} is not in this project"))?;
            let mut out = flare_editor::shader_edit::describe(asset.graph());
            out["name"] = json!(asset.name());
            Ok(out)
        }
        ShaderCommand::Edit {
            path,
            name,
            edits,
            file,
        } => edit(&path, &name, &edits, file.as_deref()),
        ShaderCommand::Import { path, name, graph } => import(&path, &name, &graph),
        ShaderCommand::Export { path, name, out } => export(&path, &name, &out),
        ShaderCommand::Remove { path, name } => {
            let mut session = project::open_session(&path)?;
            let command = flare_editor::shader_library::remove_graph(session.document(), &name)?;
            session.apply([command])?;
            project::commit_session(&session, &path)?;
            Ok(json!({"removed": name.trim()}))
        }
        ShaderCommand::Render {
            path,
            out,
            shaders,
            frame,
            width,
            height,
            transparent,
        } => render(&path, &out, &shaders, frame, width, height, transparent),
    }
}

fn edit(
    path: &std::path::Path,
    name: &str,
    edits: &[String],
    file: Option<&std::path::Path>,
) -> Result<Value> {
    use flare_editor::shader_edit::ShaderEdit;
    let mut list: Vec<ShaderEdit> = Vec::new();
    if let Some(file) = file {
        let meta =
            std::fs::metadata(file).with_context(|| format!("cannot read {}", file.display()))?;
        if meta.len() > MAX_SHADER_FILE_BYTES {
            bail!("{} is too large for a list of edits", file.display());
        }
        let text = std::fs::read_to_string(file)
            .with_context(|| format!("cannot read {}", file.display()))?;
        list.extend(
            serde_json::from_str::<Vec<ShaderEdit>>(&text)
                .with_context(|| format!("{} is not a list of shader edits", file.display()))?,
        );
    }
    for text in edits {
        if text.len() as u64 > MAX_SHADER_FILE_BYTES {
            bail!("an --edit is too large");
        }
        list.push(
            serde_json::from_str(text).with_context(|| format!("{text:?} is not a shader edit"))?,
        );
    }
    if list.is_empty() {
        bail!("give at least one --edit or a --file");
    }
    if list.len() > MAX_EDITS {
        bail!("at most {MAX_EDITS} edits at once");
    }
    let mut session = project::open_session(path)?;
    let (command, edited) =
        flare_editor::shader_library::edit_graph(session.document(), name, &list)?;
    session.apply([command])?;
    project::commit_session(&session, path)?;
    let mut out = flare_editor::shader_edit::edit_report(&edited);
    out["name"] = json!(name.trim());
    Ok(out)
}

fn export(path: &std::path::Path, name: &str, out: &std::path::Path) -> Result<Value> {
    let session = project::open_session(path)?;
    let asset = session
        .document()
        .shader_assets()
        .iter()
        .find(|asset| asset.name() == name)
        .with_context(|| format!("shader graph {name:?} is not in this project"))?;
    let bytes = flare_import::export_shader_graph(asset.graph())?;
    let directory = out
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    let mut staged = tempfile::NamedTempFile::new_in(directory)?;
    std::io::Write::write_all(&mut staged, &bytes)?;
    staged.persist(out).map_err(|error| error.error)?;
    Ok(json!({"exported": out.to_string_lossy(), "name": name}))
}

fn render(
    path: &std::path::Path,
    out: &std::path::Path,
    shader_names: &[String],
    frame: u32,
    width: Option<u32>,
    height: Option<u32>,
    transparent: bool,
) -> Result<Value> {
    if shader_names.len() > flare_render::MAX_SHADER_STACK {
        bail!(
            "shader stacks are limited to {} graphs",
            flare_render::MAX_SHADER_STACK
        );
    }
    let session = project::open_session(path)?;
    let document = session.document();
    let graphs = shader_names
        .iter()
        .map(|name| {
            document
                .shader_assets()
                .iter()
                .find(|asset| asset.name() == name)
                .map(|asset| asset.graph())
                .with_context(|| format!("shader graph {name:?} is not in this project"))
        })
        .collect::<Result<Vec<_>>>()?;
    let scene = document
        .scenes()
        .first()
        .context("document has no scene")?
        .id();
    let evaluated = flare_eval::evaluate_frame(document, scene, frame)?;
    let stage = document.stage();
    let render_width = width.unwrap_or(stage.width());
    let render_height = height.unwrap_or(stage.height());
    let background = if transparent {
        Rgba8::TRANSPARENT
    } else {
        stage.background()
    };
    let base = flare_render::render(&evaluated, render_width, render_height, background)?;
    let time = document.frame_rate().frame_start_ns(u64::from(frame))? as f32 / 1_000_000_000.0;
    let image = apply_shader_stack(&graphs, &base, time)?;

    let directory = out
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    let mut staged = tempfile::NamedTempFile::new_in(directory)?;
    image.write_still(std::io::BufWriter::new(&mut staged), StillFormat::Png)?;
    staged.persist(out).map_err(|error| error.error)?;
    Ok(json!({
        "rendered": out.to_string_lossy(),
        "width": render_width,
        "height": render_height,
        "frame": frame,
        "shaders": shader_names,
    }))
}

fn import(path: &std::path::Path, name: &str, graph_path: &std::path::Path) -> Result<Value> {
    let file = File::open(graph_path)
        .with_context(|| format!("cannot open graph {}", graph_path.display()))?;
    let metadata = file.metadata().context("cannot inspect graph file")?;
    if !metadata.is_file() || metadata.len() > MAX_SHADER_FILE_BYTES {
        bail!(
            "shader graph file must be a regular file no larger than {MAX_SHADER_FILE_BYTES} bytes"
        );
    }
    let mut bytes = Vec::new();
    file.take(MAX_SHADER_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .context("cannot read graph file")?;
    if bytes.len() as u64 > MAX_SHADER_FILE_BYTES {
        bail!("shader graph file exceeds {MAX_SHADER_FILE_BYTES} bytes");
    }
    let graph = flare_import::import_shader_graph(&bytes).context("invalid shader graph")?;
    let mut session = project::open_session(path)?;
    let command = flare_editor::shader_library::set_graph(session.document(), name, graph)?;
    session.apply([command])?;
    project::commit_session(&session, path)?;
    Ok(json!({"imported": name.trim()}))
}

#[cfg(test)]
#[path = "shader_tests.rs"]
mod tests;

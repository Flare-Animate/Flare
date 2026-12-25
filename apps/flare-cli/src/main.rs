//! Flare CLI: inspection, rational timing and headless project editing.
#![forbid(unsafe_code)]

mod bend_edge;
mod bitmaps;
mod brush;
mod color_effect;
mod combine;
mod commands;
mod commands_media;
mod deform;
mod distort;
mod draw_fill;
mod draw_shapes;
mod envelope;
mod erase;
mod fill;
mod find;
mod frames;
mod fx;
mod game;
mod grow;
mod hint;
mod lipsync;
mod magic_wand;
mod magnet;
mod mannequin;
mod media;
mod move_corner;
mod parent;
mod primitive;
mod project;
mod rate;
mod rig_project;
mod saved_widths;
mod scripts;
mod sequence;
mod shader;
mod shortcuts;
mod smooth;
mod stick_figure;
mod stopmotion;
mod stopmotion_project;
mod strokes;
mod symbol;
mod symbol_edit;
mod tour;
mod tween;
mod vector_erase;
mod video;
mod warp;
mod width;

use std::fs::File;
use std::io::{Read, Write};

use anyhow::{Context, Result, bail};
use clap::Parser;
use commands::Command;
use flare_flash::inspect_prefix;
use serde_json::json;

#[derive(Parser)]
#[command(
    name = "flare",
    version,
    about = "Flare starter: bounded inspection, not full format support"
)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

/// Windows gives the main thread 1 MiB (Linux 8 MiB); the command tree and the
/// export paths overflow it, so the work runs on a thread with a known stack.
const STACK_BYTES: usize = 16 * 1024 * 1024;

fn main() -> Result<()> {
    std::thread::Builder::new()
        .name("flare-cli".into())
        .stack_size(STACK_BYTES)
        .spawn(run)
        .context("cannot start the worker thread")?
        .join()
        .map_err(|_| anyhow::anyhow!("the command panicked"))?
}

fn run() -> Result<()> {
    let arguments = Arguments::parse();
    let output = match arguments.command {
        Command::Inspect { path } => {
            let file =
                File::open(&path).with_context(|| format!("cannot open {}", path.display()))?;
            let metadata = file.metadata().context("cannot inspect file metadata")?;
            if !metadata.is_file() {
                bail!("inspection requires a regular file");
            }
            let mut prefix = Vec::with_capacity(4096);
            file.take(4096)
                .read_to_end(&mut prefix)
                .context("cannot read file prefix")?;
            json!({
                "path": path.to_string_lossy(),
                "file_bytes": metadata.len(),
                "inspected_bytes": prefix.len(),
                "prefix": inspect_prefix(&prefix)?,
                "validation": "prefix_only_not_full_format_validation"
            })
        }
        Command::Rate(args) => rate::run(args)?,
        Command::New {
            path,
            numerator,
            denominator,
            width,
            height,
            background,
        } => {
            let stage =
                flare_document::Stage::new(width, height, project::parse_color(&background)?)?;
            project::new(&path, numerator, denominator, stage)?
        }
        Command::RenameScene { path, name } => project::rename_scene(&path, &name)?,
        Command::Assets(media) => commands_media::run(media)?,
        Command::SetStage {
            path,
            width,
            height,
            background,
            fps,
        } => {
            let background = background
                .as_deref()
                .map(project::parse_color)
                .transpose()?;
            project::set_stage(&path, width, height, background, fps)?
        }
        Command::Eval(crate::frames::EvalArgs { path, frame, scene }) => {
            project::eval(&path, frame, scene)?
        }
        Command::Camera(project::CameraArgs {
            path,
            frame,
            x,
            y,
            zoom,
            rotation,
            motion,
            ease,
        }) => project::camera(&path, frame, (x, y), zoom, rotation, motion, ease)?,
        Command::Frames(args) => crate::frames::list(args)?,
        Command::Goto(args) => crate::frames::goto(args)?,
        Command::Bone { action } => project::bone(action)?,
        Command::Bones { path, frame } => project::bones_list(&path, frame)?,
        Command::Tween { op } => tween::run(op)?,
        Command::Game { op } => game::run(op)?,
        Command::Tour(args) => tour::run(args)?,
        Command::Stroke { op } => strokes::run(op)?,
        Command::StickFigure(args) => stick_figure::run(args)?,
        Command::Scripts { op } => scripts::run(op)?,
        Command::Fx { op } => fx::run(op)?,
        Command::Shortcuts { op } => shortcuts::run(op)?,
        Command::Mannequin { op } => mannequin::run(*op)?,
        Command::Media { op } => media::run(op)?,
        Command::Shader { op } => shader::run(op)?,
        Command::Symbol { op } => symbol::run_symbol(op)?,
        Command::Fill(op) => fill::run(op)?,
        Command::Deform(op) => deform::run(op)?,
        Command::Parent(args) => parent::run(&args)?,
        Command::Rig { op } => symbol::run_rig(op)?,
        Command::AddLayer {
            path,
            name,
            raster,
            under,
        } => project::add_layer(&path, &name, raster, under)?,
        Command::TransformFrames(args) => project::transform_frames(&args)?,
        Command::Frame {
            op,
            path,
            at,
            to,
            dest,
            layer,
            ease,
            onto,
            mark,
        } => project::frame_op(
            &path,
            op,
            project::FrameArgs {
                at,
                to,
                dest,
                layer,
                ease,
                onto,
                mark: mark.as_deref(),
            },
        )?,
        Command::ExportFrames {
            path,
            directory,
            start,
            end,
            width,
            height,
            transparent,
        } => project::export_frames(&path, &directory, start, end, width, height, transparent)?,
        Command::ExportSprites {
            path,
            out,
            start,
            end,
            columns,
        } => project::export_sprites(&path, &out, start, end, columns)?,
        Command::Import { source, out } => project::import(&source, &out)?,
        Command::ImportSequence(args) => sequence::run(&args)?,
        Command::Convert { source, out, force } => project::convert(&source, &out, force)?,
        Command::ExportXfl { path, out } => project::export_xfl(&path, &out)?,
        Command::PublishSwf {
            path,
            out,
            no_compress,
        } => project::publish_swf(&path, &out, !no_compress)?,
        Command::PublishHtml5 {
            path,
            out,
            no_loop,
            no_center,
            responsive,
        } => project::publish_html5(&path, &out, !no_loop, !no_center, responsive)?,
        Command::TestMovie { path, ruffle } => project::test_movie(&path, ruffle)?,
        Command::Open { paths } => project::open_app(&paths)?,
        Command::Layer {
            op: project::LayerOperation::Opacity,
            path,
            layer,
            percent,
            ..
        } => project::layer_opacity(&path, layer, percent)?,
        Command::Layer {
            op: project::LayerOperation::Blend,
            path,
            layer,
            mode,
            ..
        } => project::layer_blend(&path, layer, mode.as_deref())?,
        Command::Layer {
            op: op @ (project::LayerOperation::Raster | project::LayerOperation::Vector),
            path,
            layer,
            ..
        } => project::layer_kind(&path, layer, matches!(op, project::LayerOperation::Raster))?,
        Command::Layer {
            op,
            path,
            layer,
            name,
            before,
            folder,
            depth,
            ..
        } => project::layer_op(
            &path,
            op,
            layer,
            name.as_deref(),
            project::LayerPlace::at(before, folder).with_depth(depth),
        )?,
        Command::Find(args) => find::run(args)?,
        Command::Info { path, tree } => project::info(&path, tree)?,
        Command::AddSymbol {
            path,
            name,
            kind,
            rect,
            color,
            stroke,
            stroke_width,
        } => {
            let style = project::rect_style(&color, stroke.as_deref(), stroke_width, None)?;
            let rect = rect.map(|r| ([r[0], r[1], r[2], r[3]], style));
            project::add_symbol(&path, &name, kind, rect)?
        }
        Command::DrawRect(args) => project::draw_rect(args)?,
        Command::DrawPolygon(args) => project::draw_polygon(args)?,
        Command::Draw { op } => draw_shapes::run(op)?,
        Command::MagicWand(args) => magic_wand::run(args)?,
        Command::BendEdge(args) => bend_edge::run(args)?,
        Command::Envelope(args) => envelope::run(args)?,
        Command::Distort(args) => distort::run(args)?,
        Command::MoveCorner(args) => move_corner::run(args)?,
        Command::Magnet(args) => magnet::run(args)?,
        Command::Warp { op } => warp::run(op)?,
        Command::Width { op } => width::run(op)?,
        Command::Primitive(op) => primitive::run(op)?,
        Command::Hint { op } => hint::run(op)?,
        Command::Combine(args) => combine::run(args)?,
        Command::Smooth(args) => smooth::run(args)?,
        Command::Grow(args) => grow::run(args)?,
        Command::VectorErase(args) => vector_erase::run(args)?,
        Command::Erase(args) => erase::run(args)?,
        Command::Brush(args) => project::brush_strokes(&args)?,
        Command::Blur(args) => project::blend_stroke(flare_tools::blend::BlendKind::Blur, &args)?,
        Command::Smudge(args) => {
            project::blend_stroke(flare_tools::blend::BlendKind::Smudge, &args)?
        }
        Command::RasterBrush(args) => project::raster_brush(&args)?,
        Command::RasterErase(args) => project::raster_erase(&args)?,
        Command::ConvertToBitmap(args) => project::convert_to_bitmap(&args)?,
        Command::Freeze(args) => project::freeze(&args)?,
        Command::AddText {
            path,
            text,
            x,
            y,
            family,
            size,
            bold,
            italic,
            color,
            start,
            duration,
            layer,
            font_files,
            no_google_fonts,
        } => project::add_text(
            &path,
            project::TextOptions {
                text,
                x,
                y,
                family,
                size,
                bold,
                italic,
                color,
                start,
                duration,
                layer,
                font_files,
                google_fonts: !no_google_fonts,
            },
        )?,
        Command::SetText {
            path,
            shape,
            text,
            x,
            y,
            family,
            size,
            bold,
            italic,
            color,
            font_files,
            no_google_fonts,
        } => project::set_text(
            &path,
            shape,
            project::TextChanges {
                text,
                x,
                y,
                family,
                size,
                bold,
                italic,
                color,
                font_files,
                google_fonts: !no_google_fonts,
            },
        )?,
        Command::StopMotionProject { op } => stopmotion_project::run(op)?,
        Command::BreakText { path, shape } => project::break_text(&path, shape)?,
        Command::StopMotion(sub) => match sub {
            stopmotion::Commands::StopMotionNew {
                fps,
                hold,
                onion_before,
                onion_after,
                onion_opacity,
            } => stopmotion::new_session(fps, hold, onion_before, onion_after, onion_opacity)?,
            stopmotion::Commands::StopMotionCapture { simulated } => {
                stopmotion::capture(simulated)?
            }
            stopmotion::Commands::StopMotionTimeline { fps, hold, frames } => {
                stopmotion::timeline(fps, hold, frames)?
            }
            stopmotion::Commands::StopMotionOnion {
                before,
                after,
                opacity,
                frames,
                frame,
            } => stopmotion::onion(before, after, opacity, frames, frame)?,
        },
        Command::Fonts {
            font_files,
            no_google_fonts,
        } => project::font_families(&font_files, !no_google_fonts)?,
        Command::Export {
            path,
            out,
            format,
            frame,
            width,
            height,
            transparent,
            quality,
        } => match format.still(quality)? {
            Some(still) => project::export(
                &path,
                &out,
                frame.unwrap_or(0),
                width,
                height,
                transparent,
                still,
            )?,
            None => match format {
                project::ExportFormat::Svg => {
                    if width.is_some() || height.is_some() {
                        bail!(
                            "SVG is a vector picture at the stage size: --width and --height do not apply"
                        );
                    }
                    project::export_svg(
                        &path,
                        &out,
                        frame.unwrap_or(0),
                        flare_runtime::Backdrop::transparent_if(transparent),
                    )?
                }
                project::ExportFormat::Psd => {
                    if width.is_some() || height.is_some() {
                        bail!(
                            "a PSD is one picture at the stage size: --width and --height do not apply"
                        );
                    }
                    project::export_psd(
                        &path,
                        &out,
                        frame.unwrap_or(0),
                        flare_runtime::Backdrop::transparent_if(transparent),
                    )?
                }
                project::ExportFormat::Gif
                | project::ExportFormat::Apng
                | project::ExportFormat::AnimatedWebp
                | project::ExportFormat::Mov
                | project::ExportFormat::Avi
                | project::ExportFormat::Mkv
                | project::ExportFormat::Webm
                | project::ExportFormat::Mpeg
                | project::ExportFormat::Flv
                | project::ExportFormat::Mp4 => {
                    if frame.is_some() || width.is_some() || height.is_some() {
                        bail!(
                            "a GIF or a video holds every frame at the stage size: --frame, --width and --height are for PNG and the other still formats"
                        );
                    }
                    let backdrop = flare_runtime::Backdrop::transparent_if(transparent);
                    match format {
                        project::ExportFormat::Gif => project::export_gif(&path, &out, backdrop)?,
                        project::ExportFormat::Apng => project::export_apng(&path, &out, backdrop)?,
                        project::ExportFormat::AnimatedWebp => {
                            project::export_animated_webp(&path, &out, backdrop)?
                        }
                        project::ExportFormat::Mov => project::export_mov(&path, &out, backdrop)?,
                        project::ExportFormat::Avi => {
                            project::export_movie(&path, &out, "avi", backdrop)?
                        }
                        project::ExportFormat::Mkv => {
                            project::export_movie(&path, &out, "mkv", backdrop)?
                        }
                        project::ExportFormat::Webm => {
                            project::export_movie(&path, &out, "webm", backdrop)?
                        }
                        project::ExportFormat::Mpeg => {
                            project::export_movie(&path, &out, "mpeg", backdrop)?
                        }
                        project::ExportFormat::Flv => {
                            project::export_movie(&path, &out, "flv", backdrop)?
                        }
                        _ => project::export_mp4(&path, &out, backdrop)?,
                    }
                }
                _ => bail!("unreachable: this format is a still image"),
            },
        },
        Command::Place(args) => project::place(&args)?,
    };
    let stdout = std::io::stdout();
    let mut stdout = stdout.lock();
    serde_json::to_writer_pretty(&mut stdout, &output)?;
    writeln!(stdout)?;
    Ok(())
}

//! Freeze Effects for Export with a renderer: `flare_tools::freeze` says which keyframes to
//! freeze and makes the edit, and this looks at each of their frames between the two. Every
//! surface calls [`freeze_effects`]; the window runs it on the pixels worker, since drawing a
//! picture of every frame of a tween takes far too long for a click (see PERFORMANCE.md).
//!
//! Each frame is the layer alone, as exports see it but without the camera (which still moves
//! the frozen keyframes, as it moved the originals). Frames that draw the same as the one before
//! (a held drawing) become one keyframe, so a still picture is drawn once.

use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::{BitmapId, Rgba8, SceneId};
use flare_document::{
    Bitmap, Document, MAX_BITMAP_PIXELS, MAX_BITMAP_SIDE, MAX_TOTAL_BITMAP_BYTES,
};
use flare_eval::Frame;
use flare_render::Viewport;
use flare_tools::freeze::{
    self, FreezeError, FreezeTarget, FreezeWork, FrozenLook, FrozenStep, flatten,
};
use glamx::{DAffine2, DVec2};

/// The most pixels to a stage unit a frozen picture is drawn at, along each side.
pub const MAX_FREEZE_SCALE: u32 = 4;
/// How far past what a layer draws its picture reaches, in stage units, for anti-aliased edges.
const MARGIN: f64 = 2.0;

/// The edit that freezes the keyframes `targets` select, pictures drawn `scale` pixels to a stage
/// unit and named `name` in the library.
pub fn freeze_effects(
    document: &Document,
    scene: SceneId,
    targets: &[FreezeTarget],
    scale: u32,
    name: &str,
) -> Result<Vec<Command>, FreezeError> {
    if !(1..=MAX_FREEZE_SCALE).contains(&scale) {
        return Err(FreezeError::Invalid(format!(
            "the scale is 1 to {MAX_FREEZE_SCALE} pixels to a stage unit"
        )));
    }
    let work = freeze::plan(document, scene, targets)?;
    let timeline = document
        .scenes()
        .iter()
        .find(|s| s.id() == scene)
        .map(|s| s.timeline())
        .ok_or(FreezeError::NoSuchLayer)?;
    let mut budget = MAX_TOTAL_BITMAP_BYTES
        .saturating_sub(document.bitmaps().iter().map(Bitmap::byte_len).sum::<u64>());
    let mut steps = Vec::with_capacity(work.len());
    for job in &work {
        let mut made: Vec<(u64, FrozenStep)> = Vec::new();
        for frame in job.frames() {
            let evaluated = flare_eval::evaluate_frame_of_layer_without_camera(
                document, scene, frame, job.layer,
            )
            .map_err(|e| FreezeError::Invalid(format!("frame {}: {e}", frame + 1)))?;
            let signature = evaluated.signature();
            if let Some((last, step)) = made.last_mut()
                && *last == signature
            {
                step.frames = step.frames.saturating_add(1);
                continue;
            }
            let into_layer = flare_eval::link_matrix(timeline, job.layer, frame).inverse();
            let look = if job.pixels {
                picture(
                    document,
                    &evaluated,
                    job,
                    scale,
                    name,
                    into_layer,
                    &mut budget,
                )
                .map_err(|e| FreezeError::Invalid(format!("frame {}: {e}", frame + 1)))?
            } else {
                FrozenLook::Elements(flatten(&evaluated, into_layer))
            };
            made.push((
                signature,
                FrozenStep {
                    frames: NonZeroU32::MIN,
                    look,
                },
            ));
        }
        steps.push(made.into_iter().map(|(_, step)| step).collect());
    }
    freeze::freeze_commands(document, scene, &work, steps)
}

/// What the layer draws in `evaluated`, effects and all, as one picture trimmed to what is not
/// clear; `Empty` when nothing is. Each picture is taken from `budget`, the bytes the library
/// still has room for.
fn picture(
    document: &Document,
    evaluated: &Frame<'_>,
    job: &FreezeWork,
    scale: u32,
    name: &str,
    into_layer: DAffine2,
    budget: &mut u64,
) -> Result<FrozenLook, String> {
    let Some(area) = drawn_area(document, evaluated, job) else {
        return Ok(FrozenLook::Empty);
    };
    let wanted = f64::from(scale);
    // A picture past what a bitmap may be is drawn coarser rather than refused.
    let fit = (f64::from(MAX_BITMAP_SIDE) / area.width.max(area.height))
        .min((MAX_BITMAP_PIXELS as f64 / (area.width * area.height)).sqrt());
    let density = wanted.min(fit);
    let width = ((area.width * density).ceil() as u32).clamp(1, MAX_BITMAP_SIDE);
    let height = ((area.height * density).ceil() as u32).clamp(1, MAX_BITMAP_SIDE);
    let image = flare_render::render_viewport(evaluated, &area, width, height, Rgba8::TRANSPARENT)
        .map_err(|e| e.to_string())?;
    let (w, h) = (width as usize, height as usize);
    let rgba = image.rgba();
    let Some([left, top, right, bottom]) = opaque_bounds(rgba, w, h) else {
        return Ok(FrozenLook::Empty);
    };
    let mut pixels = Vec::with_capacity((right - left) * (bottom - top) * 4);
    for row in top..bottom {
        pixels.extend_from_slice(&rgba[(row * w + left) * 4..(row * w + right) * 4]);
    }
    let bytes = pixels.len() as u64;
    if bytes > *budget {
        return Err("the pictures would not fit in the library; freeze fewer frames".into());
    }
    *budget -= bytes;
    let bitmap = Bitmap::new(
        BitmapId::new(),
        name,
        (right - left) as u32,
        (bottom - top) as u32,
        pixels,
    )
    .map_err(|e| e.to_string())?;
    let (per_x, per_y) = (
        area.width / f64::from(width),
        area.height / f64::from(height),
    );
    let placed = DAffine2::from_scale_angle_translation(
        DVec2::new(per_x, per_y),
        0.0,
        DVec2::new(area.x + left as f64 * per_x, area.y + top as f64 * per_y),
    );
    Ok(FrozenLook::Picture {
        bitmap,
        matrix: into_layer * placed,
    })
}

/// The part of the stage the layer's picture covers: what it draws, widened by how far its
/// effects spread it, and the whole stage when they make something of their own (snow). Held to
/// the stage and as much again around it. `None` when it covers nothing.
fn drawn_area(document: &Document, evaluated: &Frame<'_>, job: &FreezeWork) -> Option<Viewport> {
    let stage = document.stage();
    let (sw, sh) = (f64::from(stage.width()), f64::from(stage.height()));
    let graph = document
        .scenes()
        .iter()
        .flat_map(|s| s.timeline().layers())
        .find(|l| l.id() == job.layer)
        .and_then(|l| l.effects());
    let reach = graph.map_or(0.0, |g| g.reach()) + MARGIN;
    let mut area =
        flare_render::ink_bounds(evaluated, 0).map(|v| [v.x, v.y, v.x + v.width, v.y + v.height]);
    for picture in &evaluated.bitmaps {
        let (w, h) = (
            f64::from(picture.bitmap.width()),
            f64::from(picture.bitmap.height()),
        );
        for corner in [[0.0, 0.0], [w, 0.0], [0.0, h], [w, h]] {
            let p = picture.transform.transform_point2(DVec2::from(corner));
            if !(p.x.is_finite() && p.y.is_finite()) {
                continue;
            }
            area = Some(match area {
                Some([x0, y0, x1, y1]) => [x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y)],
                None => [p.x, p.y, p.x, p.y],
            });
        }
    }
    let mut area = area.map(|[x0, y0, x1, y1]| [x0 - reach, y0 - reach, x1 + reach, y1 + reach]);
    if graph.is_some_and(|g| g.nodes().iter().any(|n| n.kind().is_animated())) {
        area = Some(match area {
            Some([x0, y0, x1, y1]) => [x0.min(0.0), y0.min(0.0), x1.max(sw), y1.max(sh)],
            None => [0.0, 0.0, sw, sh],
        });
    }
    let [x0, y0, x1, y1] = area?;
    let (x0, y0) = (x0.max(-sw).floor(), y0.max(-sh).floor());
    let (x1, y1) = (x1.min(2.0 * sw).ceil(), y1.min(2.0 * sh).ceil());
    (x1 > x0 && y1 > y0).then_some(Viewport {
        x: x0,
        y: y0,
        width: x1 - x0,
        height: y1 - y0,
    })
}

/// The smallest box, `[left, top, right, bottom)` in pixels, holding every pixel that is not
/// fully clear; `None` when all are.
fn opaque_bounds(rgba: &[u8], w: usize, h: usize) -> Option<[usize; 4]> {
    let mut found: Option<[usize; 4]> = None;
    for row in 0..h {
        let line = rgba.get(row * w * 4..(row + 1) * w * 4)?;
        let (line, _) = line.as_chunks::<4>();
        let Some(first) = line.iter().position(|p| p[3] != 0) else {
            continue;
        };
        let last = line.iter().rposition(|p| p[3] != 0).unwrap_or(first);
        found = Some(match found {
            Some([l, t, r, _]) => [l.min(first), t, r.max(last + 1), row + 1],
            None => [first, row, last + 1, row + 1],
        });
    }
    found
}

/// The edit that unfreezes the frozen runs `targets` touch (see `flare_tools::freeze::unfreeze`).
/// Here so every surface finds both halves in one place; it draws nothing.
pub fn unfreeze_effects(
    document: &Document,
    scene: SceneId,
    targets: &[FreezeTarget],
) -> Result<Vec<Command>, FreezeError> {
    freeze::unfreeze(document, scene, targets)
}

#[cfg(test)]
#[path = "freeze_tests.rs"]
mod tests;

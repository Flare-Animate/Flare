//! Drawings as lines: the onion-skin outlines and Outline Mode.

use flare_core::Rgba8;
use flare_document::{Shape, Stroke as Stroke2};
use flare_eval::Frame;

use crate::{Image, RenderError, Viewport, render_viewport};

/// `frame` as outlines only: each shape becomes its path stroked `line_width` wide (in the
/// shape's own units, so it stays about that wide however it is scaled) with no fill. These are
/// what onion-skin outlines draw instead of translucent copies.
fn outlined(frame: &Frame<'_>, line_width: f64, color: Option<Rgba8>) -> Vec<Shape> {
    frame
        .shapes
        .iter()
        .map(|drawn| outline_of(drawn, line_width, color))
        .collect()
}

fn outline_of(drawn: &flare_eval::DrawnShape<'_>, line_width: f64, color: Option<Rgba8>) -> Shape {
    let scale = drawn.transform.matrix2.determinant().abs().sqrt().max(1e-6);
    let width = (line_width / scale).clamp(1e-6, flare_document::MAX_STROKE_WIDTH);
    let path = drawn.shape.path().to_vec();
    match (
        Shape::new(drawn.shape.id(), path, Rgba8::TRANSPARENT),
        Stroke2::new(width, color.unwrap_or(drawn.outline)),
    ) {
        (Ok(shape), Ok(stroke)) => shape.with_stroke(stroke),
        _ => drawn.shape.as_ref().clone(),
    }
}

/// The shapes of `frame` drawn by the scene layers in `sheets` (counted from 1, as
/// [`flare_eval::DrawnShape::layer`]) turned into `line_width` lines in their layer's color, as
/// Outline Mode draws them, in their places; the other layers' are left as they are. A layer
/// shown as outlines, as Animate's outline square beside each layer does.
pub fn outline_layers(frame: &mut Frame<'_>, sheets: &[u32], line_width: f64) {
    for drawn in &mut frame.shapes {
        if drawn.layer != 0 && sheets.contains(&drawn.layer) {
            drawn.shape = std::borrow::Cow::Owned(outline_of(drawn, line_width, None));
            drawn.fill_bitmap = None;
        }
    }
}

/// [`render_onion_viewport`] with the ghosts drawn as thin outlines rather than faded pictures,
/// `line_width` stage units wide, so earlier and later frames show as guide lines over the
/// current one.
pub fn render_onion_outlines_viewport(
    ghosts: &[(&Frame<'_>, f32, Option<Rgba8>)],
    current: &Frame<'_>,
    viewport: &Viewport,
    width: u32,
    height: u32,
    background: Rgba8,
    line_width: f64,
) -> Result<Image, RenderError> {
    let empty = Frame::default();
    let mut image = render_viewport(&empty, viewport, width, height, background)?;
    for (frame, opacity, tint) in ghosts {
        // Untinted outlines are the blue they always were.
        let color = tint.unwrap_or(Rgba8::opaque(70, 150, 255));
        let shapes = outlined(frame, line_width, Some(color));
        let lines = as_lines(frame, &shapes, true);
        let ghost = render_viewport(&lines, viewport, width, height, Rgba8::TRANSPARENT)?;
        image.composite(&ghost.faded(opacity.max(0.35)))?;
    }
    image.composite(&render_viewport(
        current,
        viewport,
        width,
        height,
        Rgba8::TRANSPARENT,
    )?)?;
    Ok(image)
}

/// `frame`'s shapes replaced by `shapes`, same placement. Masks are kept only when `clips` is set.
fn as_lines<'a>(frame: &Frame<'a>, shapes: &'a [Shape], clips: bool) -> Frame<'a> {
    Frame {
        placed: Vec::new(),
        // Outline view shows only paths: a picture has none.
        bitmaps: Vec::new(),
        shapes: frame
            .shapes
            .iter()
            .zip(shapes)
            .map(|(drawn, shape)| flare_eval::DrawnShape {
                path: drawn.path.clone(),
                shape: std::borrow::Cow::Borrowed(shape),
                phase: drawn.phase,
                transform: drawn.transform,
                clips: if clips {
                    drawn.clips.clone()
                } else {
                    Vec::new()
                },
                outline: drawn.outline,
                // Outline view paints no fills, so no picture either.
                fill_bitmap: None,
                view_alpha: drawn.view_alpha,
                sheet: drawn.sheet,
                layer: drawn.layer,
            })
            .collect(),
        clips: if clips {
            frame.clips.clone()
        } else {
            Vec::new()
        },
        warnings: frame.warnings.clone(),
        // Outline view shows the paths alone, as Animate's does with its filters.
        effects: Vec::new(),
    }
}

/// Outline Mode: every shape of `frame` as a `line_width` line (stage units) in the color of the
/// layer it is on, no fills. Masks do not hide anything, as in Animate, so everything can be found.
pub fn render_outline_mode_viewport(
    frame: &Frame<'_>,
    viewport: &Viewport,
    width: u32,
    height: u32,
    background: Rgba8,
    line_width: f64,
) -> Result<Image, RenderError> {
    let shapes = outlined(frame, line_width, None);
    render_viewport(
        &as_lines(frame, &shapes, false),
        viewport,
        width,
        height,
        background,
    )
}

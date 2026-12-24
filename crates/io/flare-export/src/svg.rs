//! One frame of the stage as an SVG picture: each shape a path with its fill, gradient, stroke and
//! masks, each picture a PNG inside the file, all in the order they draw. What SVG cannot say (a
//! dashed or dotted stroke is drawn solid) is listed in the notes, never dropped silently.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::svg_fill::gradient_def;
use base64::Engine as _;
use flare_core::{BitmapId, Rgba8};
use flare_document::{Bitmap, ColorTransform, PathSegment, Shape, StrokeStyle, warp_mesh};
use flare_eval::{DrawnBitmap, DrawnShape, Frame};

/// An SVG file's text, and what the file leaves out of the frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Svg {
    pub text: String,
    pub notes: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum SvgError {
    #[error("a picture in the frame could not be written as PNG: {0}")]
    Png(#[from] png::EncodingError),
}

/// Writes `frame` as an SVG of `width` by `height` over `background`.
pub fn frame_svg(
    frame: &Frame<'_>,
    width: u32,
    height: u32,
    background: Rgba8,
) -> Result<Svg, SvgError> {
    let mut body = String::new();
    let mut defs = String::new();
    let mut notes: Vec<String> = Vec::new();
    let mut ids = Ids::default();
    let mut pictures: HashMap<(BitmapId, u64), String> = HashMap::new();

    if background.a > 0 {
        writeln!(
            body,
            r#"<rect width="{width}" height="{height}" {}/>"#,
            paint("fill", background, 1.0)
        )
        .ok();
    }
    for (index, clip) in frame.clips.iter().enumerate() {
        writeln!(defs, r#"<clipPath id="clip{index}">"#).ok();
        for member in clip {
            let path = path_data(member.shape.path());
            writeln!(
                defs,
                r#"<path d="{path}" transform="{}"/>"#,
                matrix(&member.transform.to_cols_array())
            )
            .ok();
        }
        defs.push_str("</clipPath>\n");
    }

    let mut next_picture = 0;
    for (index, drawn) in frame.shapes.iter().enumerate() {
        while let Some(picture) = frame.bitmaps.get(next_picture) {
            if picture.after_shapes > index {
                break;
            }
            picture_element(picture, &mut body, &mut defs, &mut ids, &mut pictures)?;
            next_picture += 1;
        }
        let mut shape = ShapeOut {
            body: &mut body,
            defs: &mut defs,
            ids: &mut ids,
            pictures: &mut pictures,
            notes: &mut notes,
        };
        shape_element(drawn, &mut shape)?;
    }
    for picture in &frame.bitmaps[next_picture..] {
        picture_element(picture, &mut body, &mut defs, &mut ids, &mut pictures)?;
    }

    let mut text = format!(
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink""#,
            r#" width="{width}" height="{height}" viewBox="0 0 {width} {height}">"#,
            "\n"
        ),
        width = width,
        height = height
    );
    if !defs.is_empty() {
        text.push_str("<defs>\n");
        text.push_str(&defs);
        text.push_str("</defs>\n");
    }
    text.push_str(&body);
    text.push_str("</svg>\n");
    notes.sort();
    notes.dedup();
    Ok(Svg { text, notes })
}

/// Counters for the ids of the definitions a frame needs, so each is unique in the file.
#[derive(Default)]
struct Ids {
    gradients: usize,
    patterns: usize,
    fill_clips: usize,
    pictures: usize,
}

/// Where a shape writes: its drawing, its definitions, and what the file leaves out.
struct ShapeOut<'a> {
    body: &'a mut String,
    defs: &'a mut String,
    ids: &'a mut Ids,
    pictures: &'a mut HashMap<(BitmapId, u64), String>,
    notes: &'a mut Vec<String>,
}

fn shape_element(drawn: &DrawnShape<'_>, out: &mut ShapeOut<'_>) -> Result<(), SvgError> {
    let shape: &Shape = &drawn.shape;
    // Elements a fill needs before the shape is drawn (a picture that is not tiled).
    let mut before = String::new();
    let fill = match (shape.bitmap_fill(), drawn.fill_bitmap) {
        // A bitmap fill whose picture is missing keeps the solid fill, as the renderer does.
        (Some(fill), Some(picture)) => {
            let href = picture_href(out.pictures, picture)?;
            let (w, h) = (picture.width(), picture.height());
            if fill.tiled() {
                let id = format!("pat{}", out.ids.patterns);
                out.ids.patterns += 1;
                writeln!(
                    out.defs,
                    r#"<pattern id="{id}" patternUnits="userSpaceOnUse" width="{w}" height="{h}" patternTransform="{}">"#,
                    matrix(&fill.transform().as_affine().to_cols_array())
                )
                .ok();
                writeln!(
                    out.defs,
                    r#"<image width="{w}" height="{h}" xlink:href="{href}" preserveAspectRatio="none"{}/>"#,
                    rendering(fill.smooth())
                )
                .ok();
                out.defs.push_str("</pattern>\n");
                format!(r#"fill="url(#{id})""#)
            } else {
                // One picture, in its own rectangle: placed in the shape's space and clipped to the
                // shape, so nothing of it shows beyond the outline.
                let clip = format!("fillclip{}", out.ids.fill_clips);
                out.ids.fill_clips += 1;
                writeln!(
                    out.defs,
                    r#"<clipPath id="{clip}"><path d="{}" transform="{}"/></clipPath>"#,
                    outline_data(shape),
                    matrix(&drawn.transform.to_cols_array())
                )
                .ok();
                let placed = drawn.transform * fill.transform().as_affine();
                writeln!(
                    before,
                    r#"<g clip-path="url(#{clip})"><image width="{w}" height="{h}" xlink:href="{href}"{} transform="{}"/></g>"#,
                    rendering(fill.smooth()),
                    matrix(&placed.to_cols_array())
                )
                .ok();
                r#"fill="none""#.to_owned()
            }
        }
        _ => match shape.gradient() {
            Some(gradient) => {
                let id = format!("grad{}", out.ids.gradients);
                out.ids.gradients += 1;
                gradient_def(&id, &gradient, out.defs);
                format!(r#"fill="url(#{id})""#)
            }
            None => paint("fill", shape.fill(), 1.0),
        },
    };
    // SVG cannot vary a stroke's width, so a stroke that varies is written as the outline it is
    // drawn as, filled in its colour, right after the shape (same clips and group).
    let variable = shape.stroke().and(shape.width_outline());
    let stroke = match shape.stroke() {
        Some(_) if variable.is_some() => String::new(),
        Some(stroke) => {
            if stroke.style() != StrokeStyle::Solid {
                out.notes.push(
                    "a dashed, dotted, stippled, hatched or otherwise patterned stroke is written as a solid line"
                        .to_owned(),
                );
            }
            let cap = match stroke.cap() {
                flare_document::Cap::Butt => "butt",
                flare_document::Cap::Round => "round",
                flare_document::Cap::Square => "square",
            };
            let join = match stroke.join() {
                flare_document::Join::Round => "round",
                flare_document::Join::Bevel => "bevel",
                flare_document::Join::Miter => "miter",
            };
            format!(
                r#" {} stroke-width="{}" stroke-linecap="{cap}" stroke-linejoin="{join}""#,
                paint("stroke", stroke.color(), stroke.opacity()),
                stroke.width()
            )
        }
        None => String::new(),
    };
    let mut element = format!(
        r#"<path d="{}" {fill}{stroke} transform="{}"/>"#,
        outline_data(shape),
        matrix(&drawn.transform.to_cols_array())
    );
    if let (Some(outline), Some(stroke)) = (variable, shape.stroke()) {
        element.push('\n');
        element.push_str(&format!(
            r#"<path d="{}" {} transform="{}"/>"#,
            path_data(&outline),
            paint("fill", stroke.color(), stroke.opacity()),
            matrix(&drawn.transform.to_cols_array())
        ));
    }
    out.body.push_str(&before);
    out.body.push_str(&wrap_in_masks(&element, &drawn.clips));
    out.body.push('\n');
    Ok(())
}

/// The picture as a data URI, written once per bitmap in the file.
fn picture_href(
    pictures: &mut HashMap<(BitmapId, u64), String>,
    picture: &Bitmap,
) -> Result<String, SvgError> {
    let identity = ColorTransform::default();
    let key = (picture.id(), identity.fingerprint());
    if let Some(href) = pictures.get(&key) {
        return Ok(href.clone());
    }
    let href = png_data_uri(picture, &identity)?;
    pictures.insert(key, href.clone());
    Ok(href)
}

/// The `image-rendering` attribute for a picture: smooth when it is sampled, pixels when not.
fn rendering(smooth: bool) -> &'static str {
    if smooth {
        ""
    } else {
        r#" image-rendering="pixelated""#
    }
}

/// The data of a shape's outline, bent through its Asset Warp pins when it has them.
fn outline_data(shape: &Shape) -> String {
    path_data(&shape.drawn_path())
}

fn picture_element(
    picture: &DrawnBitmap<'_>,
    body: &mut String,
    defs: &mut String,
    ids: &mut Ids,
    pictures: &mut HashMap<(BitmapId, u64), String>,
) -> Result<(), SvgError> {
    // A picture inside an instance with a color effect is written recolored, once per color.
    let color = picture.color;
    let key = (picture.bitmap.id(), color.fingerprint());
    let href = match pictures.get(&key) {
        Some(href) => href.clone(),
        None => {
            let href = png_data_uri(picture.bitmap, &color)?;
            pictures.insert(key, href.clone());
            href
        }
    };
    let (width, height) = (picture.bitmap.width(), picture.bitmap.height());
    match picture.warp.filter(|warp| !warp.is_empty()) {
        // A bent picture is its mesh: the picture once in the definitions, and each cell of it
        // shown under the transform the warp gives it, clipped to the cell.
        Some(warp) => {
            let id = format!("pic{}", ids.pictures);
            ids.pictures += 1;
            writeln!(
                defs,
                r##"<image id="{id}" width="{width}" height="{height}" xlink:href="{href}"/>"##
            )
            .ok();
            for (index, cell) in warp_mesh(warp, f64::from(width), f64::from(height))
                .into_iter()
                .enumerate()
            {
                let [x0, y0, x1, y1] = cell.rest;
                let clip = format!("{id}cell{index}");
                writeln!(
                    defs,
                    r##"<clipPath id="{clip}"><rect x="{x0}" y="{y0}" width="{}" height="{}"/></clipPath>"##,
                    x1 - x0,
                    y1 - y0
                )
                .ok();
                let placed = picture.transform * cell.map;
                let element = format!(
                    r##"<use xlink:href="#{id}" opacity="{}" transform="{}" clip-path="url(#{clip})"/>"##,
                    picture.opacity,
                    matrix(&placed.to_cols_array())
                );
                body.push_str(&wrap_in_masks(&element, &picture.clips));
                body.push('\n');
            }
        }
        None => {
            let element = format!(
                r#"<image width="{width}" height="{height}" xlink:href="{href}" opacity="{}" transform="{}"/>"#,
                picture.opacity,
                matrix(&picture.transform.to_cols_array())
            );
            body.push_str(&wrap_in_masks(&element, &picture.clips));
            body.push('\n');
        }
    }
    Ok(())
}

/// The element inside one group per mask it is clipped by, outermost first.
fn wrap_in_masks(element: &str, clips: &[usize]) -> String {
    let mut out = element.to_owned();
    for index in clips.iter().rev() {
        out = format!(r#"<g clip-path="url(#clip{index})">{out}</g>"#);
    }
    out
}

/// A `fill`, `stop-color` or `stroke` attribute for `color` with `opacity` on top of its alpha.
fn paint(attribute: &str, color: Rgba8, opacity: f64) -> String {
    let alpha = f64::from(color.a) / 255.0 * opacity.clamp(0.0, 1.0);
    if attribute == "fill" && color.a == 0 {
        return r#"fill="none""#.to_owned();
    }
    let hex = format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b);
    let opacity_attr = match attribute {
        "fill" => "fill-opacity",
        "stroke" => "stroke-opacity",
        _ => "stop-opacity",
    };
    format!(r#"{attribute}="{hex}" {opacity_attr}="{alpha}""#)
}

/// SVG path data for `segments`.
fn path_data(segments: &[PathSegment]) -> String {
    let point = |p: &flare_core::DocumentPoint| {
        let v = p.as_vec();
        format!("{} {}", v.x, v.y)
    };
    let mut out = String::new();
    for segment in segments {
        match segment {
            PathSegment::MoveTo(p) => write!(out, "M{} ", point(p)).ok(),
            PathSegment::LineTo(p) => write!(out, "L{} ", point(p)).ok(),
            PathSegment::CubicTo(a, b, c) => {
                write!(out, "C{} {} {} ", point(a), point(b), point(c)).ok()
            }
            PathSegment::Close => write!(out, "Z ").ok(),
        };
    }
    out.trim_end().to_owned()
}

/// `matrix(a b c d e f)` for an affine transform's six columns.
fn matrix(cols: &[f64; 6]) -> String {
    format!(
        "matrix({} {} {} {} {} {})",
        cols[0], cols[1], cols[2], cols[3], cols[4], cols[5]
    )
}

/// A picture's pixels, changed by `color`, as a PNG in a data URI.
fn png_data_uri(bitmap: &Bitmap, color: &ColorTransform) -> Result<String, SvgError> {
    let recolored: Option<Vec<u8>> = (!color.is_identity()).then(|| {
        bitmap
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|[r, g, b, a]| color.apply(Rgba8::new(*r, *g, *b, *a)).to_array())
            .collect()
    });
    let pixels = recolored.as_deref().unwrap_or(bitmap.pixels());
    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, bitmap.width(), bitmap.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(pixels)?;
    }
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png_bytes)
    ))
}

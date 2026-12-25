//! A span's elements to and from their stored form.

use crate::StorageError;
use flare_core::{BitmapId, DocumentPoint, InstanceId, Rgba8, ShapeId, SymbolId, Transform2D};
use flare_document::{
    BitmapFill, Cap, Content, Gradient, GradientKind, GradientStop, Instance, Join, Shape, Spread,
    Stroke, StrokeStyle,
};
use glamx::DAffine2;

use super::color::ColorWire;
use super::fills::{BitmapFillWire, GradientWire, StopWire};
use super::primitive::{build_primitive, wire_primitive};
use super::timeline::{
    ContentWire, SegmentWire, StrokeWire, TextWire, cap_from, cap_name, join_from, join_name,
};
use super::uuid;
use super::warp::{build_warp, wire_warp};
use super::width::{build_width, wire_width};

pub(super) fn wire_content(content: &Content) -> ContentWire {
    match content {
        Content::Empty => ContentWire::Empty,
        Content::Shape(shape) => ContentWire::Shape {
            id: shape.id().as_uuid().to_string(),
            path: shape.path().iter().map(SegmentWire::of).collect(),
            rgba: shape.fill().to_array(),
            stroke: shape.stroke().map(|stroke| StrokeWire {
                width: stroke.width(),
                rgba: stroke.color().to_array(),
                cap: (stroke.cap() != Cap::Round).then(|| cap_name(stroke.cap()).to_owned()),
                join: (stroke.join() != Join::Round).then(|| join_name(stroke.join()).to_owned()),
                style: (stroke.style() != StrokeStyle::Solid)
                    .then(|| stroke.style().name().to_owned()),
            }),
            text: shape.text().map(TextWire::of),
            gradient: shape.gradient().map(|g| Box::new(gradient_wire(&g))),
            merged: shape.is_merged(),
            bitmap_fill: shape.bitmap_fill().map(|fill| {
                Box::new(BitmapFillWire {
                    bitmap: fill.bitmap().as_uuid().to_string(),
                    matrix: fill.transform().as_affine().to_cols_array(),
                    tiled: fill.tiled(),
                    smooth: fill.smooth(),
                })
            }),
            warp: shape.warp().map(|warp| Box::new(wire_warp(warp))),
            width: shape.width().map(wire_width),
            primitive: shape.live_primitive().as_ref().map(wire_primitive),
        },
        Content::Instance(instance) => ContentWire::Instance {
            id: instance.id().as_uuid().to_string(),
            symbol: instance.symbol().as_uuid().to_string(),
            matrix: instance.transform().as_affine().to_cols_array(),
            play: Some(instance.playback().mode.name().to_owned()),
            first_frame: instance.playback().first_frame,
            color: ColorWire::of(instance.color_effect()),
            deformer: super::deform::DeformerWire::of(instance.deformer()),
            silent: instance.silent(),
            pivot: instance.pivot().map(|p| [p.as_vec().x, p.as_vec().y]),
        },
        Content::Bitmap(bitmap) => ContentWire::Bitmap {
            id: bitmap.id().as_uuid().to_string(),
            bitmap: bitmap.bitmap().as_uuid().to_string(),
            matrix: bitmap.transform().as_affine().to_cols_array(),
            opacity: bitmap.opacity(),
            warp: bitmap.warp().map(|warp| Box::new(wire_warp(warp))),
        },
        Content::Camera(camera) => ContentWire::Camera {
            center: camera.center().as_vec().to_array(),
            zoom: camera.zoom(),
            rotation: camera.rotation(),
        },
        Content::Armature(armature) => ContentWire::Armature {
            joints: super::armature::wire_joints(armature),
        },
    }
}

fn gradient_wire(g: &Gradient) -> GradientWire {
    GradientWire {
        from: [g.from().as_vec().x, g.from().as_vec().y],
        to: [g.to().as_vec().x, g.to().as_vec().y],
        start: g.start().to_array(),
        end: g.end().to_array(),
        kind: (g.kind() == GradientKind::Radial).then(|| "radial".to_owned()),
        spread: match g.spread() {
            Spread::Pad => None,
            Spread::Reflect => Some("reflect".to_owned()),
            Spread::Repeat => Some("repeat".to_owned()),
        },
        stops: if g.stops().len() == 2 && g.kind() == GradientKind::Linear {
            Vec::new()
        } else {
            g.stops()
                .iter()
                .map(|stop| StopWire {
                    offset: stop.offset(),
                    rgba: stop.color().to_array(),
                })
                .collect()
        },
    }
}

fn gradient_from_wire(g: GradientWire) -> Result<Gradient, StorageError> {
    let point = |p: [f64; 2]| {
        DocumentPoint::new(p[0], p[1])
            .map_err(|_| StorageError::Corrupt("non-finite gradient".into()))
    };
    let color = |c: [u8; 4]| Rgba8::new(c[0], c[1], c[2], c[3]);
    let kind = match g.kind.as_deref() {
        None => GradientKind::Linear,
        Some("radial") => GradientKind::Radial,
        Some(other) => {
            return Err(StorageError::Corrupt(format!(
                "unknown gradient kind {other:?}"
            )));
        }
    };
    let spread = match g.spread.as_deref() {
        None => Spread::Pad,
        Some("reflect") => Spread::Reflect,
        Some("repeat") => Spread::Repeat,
        Some(other) => return Err(StorageError::Corrupt(format!("unknown spread {other:?}"))),
    };
    let stops: Vec<GradientStop> = if g.stops.is_empty() {
        vec![
            GradientStop::new(0.0, color(g.start)),
            GradientStop::new(1.0, color(g.end)),
        ]
    } else {
        g.stops
            .iter()
            .map(|stop| GradientStop::new(stop.offset, color(stop.rgba)))
            .collect()
    }
    .into_iter()
    .collect::<Result<_, _>>()
    .map_err(|error: flare_document::GradientError| StorageError::Corrupt(error.to_string()))?;
    Gradient::new(kind, point(g.from)?, point(g.to)?, spread, &stops)
        .map_err(|error| StorageError::Corrupt(error.to_string()))
}

pub(super) fn build_content(content: ContentWire) -> Result<Content, StorageError> {
    let content = match content {
        ContentWire::Empty => Content::Empty,
        ContentWire::Shape {
            id,
            path,
            rgba,
            stroke,
            gradient,
            text,
            merged,
            bitmap_fill,
            warp,
            width,
            primitive,
        } => {
            let path = path
                .iter()
                .map(SegmentWire::build)
                .collect::<Result<_, _>>()?;
            let fill = Rgba8::new(rgba[0], rgba[1], rgba[2], rgba[3]);
            let corrupt =
                |error: flare_document::ShapeError| StorageError::Corrupt(error.to_string());
            let mut shape =
                Shape::new(ShapeId::from_uuid(uuid(&id)?), path, fill).map_err(corrupt)?;
            if let Some(stroke) = stroke {
                let [r, g, b, a] = stroke.rgba;
                let cap = cap_from(stroke.cap.as_deref())?;
                let join = join_from(stroke.join.as_deref())?;
                let style = match stroke.style.as_deref() {
                    None => StrokeStyle::Solid,
                    Some(name) => StrokeStyle::parse(name).ok_or_else(|| {
                        StorageError::Corrupt(format!("unknown stroke style {name:?}"))
                    })?,
                };
                let stroke = Stroke::new(stroke.width, Rgba8::new(r, g, b, a))
                    .map_err(corrupt)?
                    .with_cap(cap)
                    .with_join(join)
                    .with_style(style);
                shape = shape.with_stroke(stroke);
            }
            if let Some(g) = gradient {
                shape = shape.with_gradient(gradient_from_wire(*g)?);
            }
            if let Some(fill) = bitmap_fill {
                let transform = Transform2D::new(DAffine2::from_cols_array(&fill.matrix))
                    .map_err(|_| StorageError::Corrupt("non-finite bitmap fill".into()))?;
                let fill = BitmapFill::new(
                    BitmapId::from_uuid(uuid(&fill.bitmap)?),
                    transform,
                    fill.tiled,
                    fill.smooth,
                )
                .map_err(|error| StorageError::Corrupt(error.to_string()))?;
                shape = shape.with_bitmap_fill(fill);
            }
            if let Some(text) = text {
                shape = shape.with_text(text.build()?);
            }
            if let Some(warp) = warp {
                shape = shape.with_warp(build_warp(*warp)?);
            }
            if let Some(profile) = width.map(build_width).transpose()?.flatten() {
                shape = shape.with_width(profile);
            }
            if let Some(primitive) = primitive {
                shape = shape.with_primitive(build_primitive(primitive));
            }
            Content::Shape(shape.merged(merged))
        }
        ContentWire::Instance {
            id,
            symbol,
            matrix,
            play,
            first_frame,
            color,
            deformer,
            silent,
            pivot,
        } => {
            let pivot = pivot
                .map(|[x, y]| flare_core::DocumentPoint::new(x, y))
                .transpose()
                .map_err(|error| StorageError::Corrupt(error.to_string()))?;
            let instance = build_instance(&id, &symbol, matrix, play.as_deref(), first_frame)?;
            let effect = color.map(ColorWire::build).transpose()?.unwrap_or_default();
            let deformer = deformer
                .map(super::deform::DeformerWire::build)
                .transpose()?;
            Content::Instance(
                instance
                    .with_color_effect(effect)
                    .map_err(|error| StorageError::Corrupt(error.to_string()))?
                    .with_deformer(deformer)
                    .with_silent(silent)
                    .with_pivot(pivot),
            )
        }
        ContentWire::Bitmap {
            id,
            bitmap,
            matrix,
            opacity,
            warp,
        } => {
            let transform = Transform2D::new(DAffine2::from_cols_array(&matrix))
                .map_err(|_| StorageError::Corrupt("non-finite transform".into()))?;
            let picture = flare_document::BitmapInstance::new(
                InstanceId::from_uuid(uuid(&id)?),
                flare_core::BitmapId::from_uuid(uuid(&bitmap)?),
                transform,
            )
            .with_opacity(opacity);
            Content::Bitmap(match warp {
                Some(warp) => picture.with_warp(build_warp(*warp)?),
                None => picture,
            })
        }
        ContentWire::Camera {
            center,
            zoom,
            rotation,
        } => {
            let center = DocumentPoint::new(center[0], center[1])
                .map_err(|_| StorageError::Corrupt("non-finite camera".into()))?;
            Content::Camera(
                flare_document::Camera::new(center, zoom, rotation)
                    .map_err(|e| StorageError::Corrupt(e.to_string()))?,
            )
        }
        ContentWire::Armature { joints } => {
            Content::Armature(super::armature::build_armature(joints)?)
        }
    };
    Ok(content)
}

/// An instance from its stored fields; a play mode that is not one is a damaged file.
pub(super) fn build_instance(
    id: &str,
    symbol: &str,
    matrix: [f64; 6],
    play: Option<&str>,
    first_frame: u32,
) -> Result<Instance, StorageError> {
    let transform = Transform2D::new(DAffine2::from_cols_array(&matrix))
        .map_err(|_| StorageError::Corrupt("non-finite transform".into()))?;
    // No name means the default, a loop; a name that is not a mode is a damaged file, not
    // something to guess at.
    let mode = match play {
        None => flare_document::PlayMode::default(),
        Some(name) => flare_document::PlayMode::from_name(name)
            .ok_or_else(|| StorageError::Corrupt(format!("unknown play mode {name:?}")))?,
    };
    Ok(Instance::new(
        InstanceId::from_uuid(uuid(id)?),
        SymbolId::from_uuid(uuid(symbol)?),
        transform,
    )
    .with_playback(flare_document::Playback { mode, first_frame }))
}

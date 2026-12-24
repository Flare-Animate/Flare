//! The stored form of a Rectangle or Oval Primitive's parameters. Only a live primitive is stored
//! (the outline it draws is in the shape's path), and files written before primitives existed
//! have none, so their shapes read as ordinary ones.

use flare_document::Primitive;
use serde::{Deserialize, Serialize};

/// A primitive as stored: its kind, then its numbers. Read values are held to their ranges.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum PrimitiveWire {
    Rect {
        w: f64,
        h: f64,
        radii: [f64; 4],
    },
    Oval {
        w: f64,
        h: f64,
        start: f64,
        end: f64,
        inner: f64,
        closed: bool,
    },
}

pub(super) fn wire_primitive(primitive: &Primitive) -> PrimitiveWire {
    match *primitive {
        Primitive::Rect { w, h, radii } => PrimitiveWire::Rect { w, h, radii },
        Primitive::Oval {
            w,
            h,
            start,
            end,
            inner,
            closed,
        } => PrimitiveWire::Oval {
            w,
            h,
            start,
            end,
            inner,
            closed,
        },
    }
}

pub(super) fn build_primitive(wire: PrimitiveWire) -> Primitive {
    let primitive = match wire {
        PrimitiveWire::Rect { w, h, radii } => Primitive::Rect { w, h, radii },
        PrimitiveWire::Oval {
            w,
            h,
            start,
            end,
            inner,
            closed,
        } => Primitive::Oval {
            w,
            h,
            start,
            end,
            inner,
            closed,
        },
    };
    primitive.sanitized()
}

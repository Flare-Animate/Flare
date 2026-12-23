//! The stored form of an Asset Warp: each pin's rest and current place, and the bitmap mesh's
//! grid. Files written before warps existed have none and read as before.

use flare_core::DocumentPoint;
use flare_document::{Warp, WarpPin};
use serde::{Deserialize, Serialize};

use crate::StorageError;

/// A warp as stored: `[rest x, rest y, at x, at y]` for each pin, and the mesh's grid.
#[derive(Serialize, Deserialize)]
pub(super) struct WarpWire {
    pub(super) grid: u8,
    pub(super) pins: Vec<[f64; 4]>,
}

pub(super) fn wire_warp(warp: &Warp) -> WarpWire {
    WarpWire {
        grid: warp.grid(),
        pins: warp
            .pins()
            .iter()
            .map(|pin| {
                let (rest, at) = (pin.rest().as_vec(), pin.at().as_vec());
                [rest.x, rest.y, at.x, at.y]
            })
            .collect(),
    }
}

/// The warp a stored one holds. A pin that is not finite, or a count or mesh out of range, is
/// corrupt.
pub(super) fn build_warp(wire: WarpWire) -> Result<Warp, StorageError> {
    let point = |x: f64, y: f64| {
        DocumentPoint::new(x, y).map_err(|_| StorageError::Corrupt("non-finite warp pin".into()))
    };
    let pins = wire
        .pins
        .iter()
        .map(|[rx, ry, ax, ay]| Ok(WarpPin::placed(point(*rx, *ry)?).moved_to(point(*ax, *ay)?)))
        .collect::<Result<Vec<_>, StorageError>>()?;
    Warp::new(pins, wire.grid).map_err(|error| StorageError::Corrupt(error.to_string()))
}

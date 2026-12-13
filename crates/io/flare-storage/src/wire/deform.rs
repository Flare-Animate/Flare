//! Deformers to and from their stored form.

use flare_document::{Bend, Deformer, Grid};
use glamx::DVec2;
use serde::{Deserialize, Serialize};

use crate::StorageError;

/// A deformer as stored: its rest pose and its posed points. Absent in files from before
/// deformers, and on what has none.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum DeformerWire {
    Grid {
        min: [f64; 2],
        size: [f64; 2],
        columns: usize,
        rows: usize,
        points: Vec<[f64; 2]>,
    },
    Bend {
        rest: Vec<[f64; 2]>,
        points: Vec<[f64; 2]>,
    },
}

fn pairs(points: &[DVec2]) -> Vec<[f64; 2]> {
    points.iter().map(|p| [p.x, p.y]).collect()
}

fn vectors(points: Vec<[f64; 2]>) -> Vec<DVec2> {
    points.into_iter().map(|[x, y]| DVec2::new(x, y)).collect()
}

impl DeformerWire {
    pub(super) fn of(deformer: Option<&Deformer>) -> Option<Self> {
        Some(match deformer? {
            Deformer::Grid(grid) => {
                let (min, size) = grid.area();
                Self::Grid {
                    min: [min.x, min.y],
                    size: [size.x, size.y],
                    columns: grid.columns(),
                    rows: grid.rows(),
                    points: pairs(grid.points()),
                }
            }
            Deformer::Bend(bend) => Self::Bend {
                rest: pairs(bend.rest()),
                points: pairs(bend.points()),
            },
        })
    }

    /// The deformer; one that does not check out (a count out of range, a point that is not
    /// finite) is a damaged file.
    pub(super) fn build(self) -> Result<Deformer, StorageError> {
        let corrupt =
            |error: flare_document::DeformerError| StorageError::Corrupt(error.to_string());
        Ok(match self {
            Self::Grid {
                min,
                size,
                columns,
                rows,
                points,
            } => Deformer::Grid(
                Grid::new(DVec2::from(min), DVec2::from(size), columns, rows)
                    .and_then(|grid| grid.with_points(vectors(points)))
                    .map_err(corrupt)?,
            ),
            Self::Bend { rest, points } => Deformer::Bend(
                Bend::new(vectors(rest))
                    .and_then(|bend| bend.with_points(vectors(points)))
                    .map_err(corrupt)?,
            ),
        })
    }
}

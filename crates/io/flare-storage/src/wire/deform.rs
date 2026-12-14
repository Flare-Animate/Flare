//! Deformers to and from their stored form.

use flare_document::{Bend, BendVertex, Deformer, Grid, GridHandles, VertexKind};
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
        /// Each point's own handles, row by row, `null` where it has none; absent when no point
        /// has any, and in files from before grid points had handles.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        handles: Option<Vec<Option<GridHandlesWire>>>,
    },
    Bend {
        rest: Vec<[f64; 2]>,
        points: Vec<[f64; 2]>,
        /// How the line turns at each point; absent when every point is smooth on its own, and
        /// in files from before points had kinds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vertices: Option<Vec<VertexWire>>,
    },
}

/// A bend line's point as stored: its kind and its two handles.
#[derive(Serialize, Deserialize)]
pub(super) struct VertexWire {
    kind: KindWire,
    #[serde(default, skip_serializing_if = "is_zero")]
    handle_in: [f64; 2],
    #[serde(default, skip_serializing_if = "is_zero")]
    handle_out: [f64; 2],
}

/// A grid point's handles as stored: toward each of its four neighbours.
#[derive(Serialize, Deserialize)]
pub(super) struct GridHandlesWire {
    left: [f64; 2],
    right: [f64; 2],
    up: [f64; 2],
    down: [f64; 2],
}

impl GridHandlesWire {
    fn of(h: GridHandles) -> Self {
        Self {
            left: [h.left.x, h.left.y],
            right: [h.right.x, h.right.y],
            up: [h.up.x, h.up.y],
            down: [h.down.x, h.down.y],
        }
    }

    fn build(self) -> GridHandles {
        GridHandles {
            left: DVec2::from(self.left),
            right: DVec2::from(self.right),
            up: DVec2::from(self.up),
            down: DVec2::from(self.down),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum KindWire {
    Auto,
    Corner,
    Smooth,
    Cusp,
}

fn is_zero(v: &[f64; 2]) -> bool {
    *v == [0.0, 0.0]
}

impl VertexWire {
    fn of(v: BendVertex) -> Self {
        Self {
            kind: match v.kind {
                VertexKind::Auto => KindWire::Auto,
                VertexKind::Corner => KindWire::Corner,
                VertexKind::Smooth => KindWire::Smooth,
                VertexKind::Cusp => KindWire::Cusp,
            },
            handle_in: [v.handle_in.x, v.handle_in.y],
            handle_out: [v.handle_out.x, v.handle_out.y],
        }
    }

    fn build(self) -> BendVertex {
        let kind = match self.kind {
            KindWire::Auto => VertexKind::Auto,
            KindWire::Corner => VertexKind::Corner,
            KindWire::Smooth => VertexKind::Smooth,
            KindWire::Cusp => VertexKind::Cusp,
        };
        BendVertex::new(
            kind,
            DVec2::from(self.handle_in),
            DVec2::from(self.handle_out),
        )
    }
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
                    handles: {
                        let handles = grid.handles();
                        handles.iter().any(Option::is_some).then(|| {
                            handles
                                .into_iter()
                                .map(|h| h.map(GridHandlesWire::of))
                                .collect()
                        })
                    },
                }
            }
            Deformer::Bend(bend) => {
                let vertices = bend.vertices();
                Self::Bend {
                    rest: pairs(bend.rest()),
                    points: pairs(bend.points()),
                    vertices: vertices
                        .iter()
                        .any(|v| v.kind != VertexKind::Auto)
                        .then(|| vertices.into_iter().map(VertexWire::of).collect()),
                }
            }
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
                handles,
            } => Deformer::Grid(
                Grid::new(DVec2::from(min), DVec2::from(size), columns, rows)
                    .and_then(|grid| grid.with_points(vectors(points)))
                    .and_then(|grid| match handles {
                        Some(handles) => grid.with_handles(
                            handles
                                .into_iter()
                                .map(|h| h.map(GridHandlesWire::build))
                                .collect(),
                        ),
                        None => Ok(grid),
                    })
                    .map_err(corrupt)?,
            ),
            Self::Bend {
                rest,
                points,
                vertices,
            } => Deformer::Bend(
                Bend::new(vectors(rest))
                    .and_then(|bend| bend.with_points(vectors(points)))
                    .and_then(|bend| match vertices {
                        Some(vertices) => bend
                            .with_vertices(vertices.into_iter().map(VertexWire::build).collect()),
                        None => Ok(bend),
                    })
                    .map_err(corrupt)?,
            ),
        })
    }
}

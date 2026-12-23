//! A bitmap bent by Asset Warp, as a mesh: the warp's grid of vertices over the picture, and for
//! each cell of it the affine transform that carries the cell's rectangle to where the warp put
//! its corners. A renderer draws each cell as a piece of the picture under that transform.

use glamx::{DAffine2, DVec2};

use super::{Warp, warp_points};

/// One cell of a bent picture: `rest` is its rectangle in the picture's own pixels as
/// `[x0, y0, x1, y1]`, and `map` carries that rectangle to where the warp put it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshCell {
    pub rest: [f64; 4],
    pub map: DAffine2,
}

/// The cells of a picture `width` by `height` pixels under `warp`: the grid has the warp's cells
/// along its longer side and the same spacing across. Each cell's rectangle reaches half a pixel
/// past its edges, so no seam shows between neighbours. Empty for an empty picture or a warp with
/// no pins.
pub fn mesh(warp: &Warp, width: f64, height: f64) -> Vec<MeshCell> {
    if warp.is_empty() || !(width > 0.0 && height > 0.0) {
        return Vec::new();
    }
    let grid = f64::from(warp.grid());
    let (cols, rows) = if width >= height {
        (grid, (grid * height / width).round().max(1.0))
    } else {
        ((grid * width / height).round().max(1.0), grid)
    };
    let (cols, rows) = (cols as usize, rows as usize);
    let mut rest = Vec::with_capacity((cols + 1) * (rows + 1));
    for j in 0..=rows {
        for i in 0..=cols {
            rest.push(DVec2::new(
                i as f64 * width / cols as f64,
                j as f64 * height / rows as f64,
            ));
        }
    }
    let moved = warp_points(warp.pins(), &rest);
    let index = |i: usize, j: usize| j * (cols + 1) + i;
    let mut cells = Vec::with_capacity(cols * rows);
    for j in 0..rows {
        for i in 0..cols {
            let (a, b, c) = (
                rest[index(i, j)],
                rest[index(i + 1, j)],
                rest[index(i, j + 1)],
            );
            let (x, y, z) = (
                moved[index(i, j)],
                moved[index(i + 1, j)],
                moved[index(i, j + 1)],
            );
            if let Some(map) = affine_through([a, b, c], [x, y, z]) {
                cells.push(MeshCell {
                    rest: [
                        a.x.min(b.x) - SEAM,
                        a.y.min(c.y) - SEAM,
                        b.x.max(c.x) + SEAM,
                        c.y.max(b.y) + SEAM,
                    ],
                    map,
                });
            }
        }
    }
    cells
}

/// The half pixel a cell reaches past its edges.
const SEAM: f64 = 0.5;

/// The affine map sending each of `from` to the matching point of `to`, or `None` when the three
/// `from` points are on one line.
fn affine_through(from: [DVec2; 3], to: [DVec2; 3]) -> Option<DAffine2> {
    let (e1, e2) = (from[1] - from[0], from[2] - from[0]);
    let (f1, f2) = (to[1] - to[0], to[2] - to[0]);
    let det = e1.x * e2.y - e2.x * e1.y;
    if det.abs() < f64::EPSILON {
        return None;
    }
    // The linear part is F E^-1, with E and F holding the edges of the two triangles.
    let m = DAffine2::from_cols(
        DVec2::new(
            (f1.x * e2.y - f2.x * e1.y) / det,
            (f1.y * e2.y - f2.y * e1.y) / det,
        ),
        DVec2::new(
            (f2.x * e1.x - f1.x * e2.x) / det,
            (f2.y * e1.x - f1.y * e2.x) / det,
        ),
        DVec2::ZERO,
    );
    let translation = to[0] - m.transform_vector2(from[0]);
    Some(DAffine2::from_cols(m.x_axis, m.y_axis, translation))
}

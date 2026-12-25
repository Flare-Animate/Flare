//! Asset Warp, drawn. A shape's outline is bent by the document (`Shape::drawn_path`) and filled
//! and stroked like any path. A picture is drawn cell by cell over the warp's mesh: each cell of
//! the picture is painted under the transform that carries it to where the warp put it.

use flare_document::{Bitmap, MeshCell, Warp, warp_mesh};
use vello_cpu::kurbo::{Affine, Rect};

/// The mesh of a picture of `bitmap`'s size under `warp`, as drawing cells: each cell's rectangle
/// in the picture's pixels and the transform that places it.
pub(crate) fn mesh_cells(bitmap: &Bitmap, warp: &Warp) -> Vec<(Affine, Rect)> {
    warp_mesh(warp, f64::from(bitmap.width()), f64::from(bitmap.height()))
        .into_iter()
        .map(cell)
        .collect()
}

fn cell(cell: MeshCell) -> (Affine, Rect) {
    let [x0, y0, x1, y1] = cell.rest;
    (
        Affine::new(cell.map.to_cols_array()),
        Rect::new(x0, y0, x1, y1),
    )
}

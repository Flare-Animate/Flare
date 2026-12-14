//! A deformer grid: columns and rows of points over a rest rectangle, which the artwork follows.
//! Each point may have handles of its own, as a bend line's do, to curve the grid's lines through
//! it.

use std::sync::Arc;

use glamx::DVec2;

use super::{DeformerError, MAX_COORDINATE, MAX_GRID, MIN_GRID, catmull_rom, checked};

/// Points in `columns` by `rows`, evenly spread over a rectangle when at rest. Inside the
/// rectangle the artwork follows the points smoothly; outside it moves as the nearest edge does,
/// so a stroke that pokes out stays joined.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    min: DVec2,
    size: DVec2,
    columns: usize,
    rows: usize,
    /// Row by row from the top left.
    points: Arc<[DVec2]>,
    /// Each point's own handles, in the same order; none when every point takes the ones its
    /// neighbours give it.
    handles: Option<Arc<[Option<GridHandles>]>>,
}

/// Where the grid's lines leave a point toward its four neighbours, as offsets from the point,
/// like a bend line point's handles.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GridHandles {
    pub left: DVec2,
    pub right: DVec2,
    pub up: DVec2,
    pub down: DVec2,
}

impl GridHandles {
    pub fn is_finite(&self) -> bool {
        [self.left, self.right, self.up, self.down]
            .iter()
            .all(|h| h.is_finite() && h.abs().max_element() <= MAX_COORDINATE)
    }

    /// The handles `t` of the way (0 to 1) toward `other`'s.
    #[must_use]
    pub fn between(self, other: Self, t: f64) -> Self {
        Self {
            left: self.left.lerp(other.left, t),
            right: self.right.lerp(other.right, t),
            up: self.up.lerp(other.up, t),
            down: self.down.lerp(other.down, t),
        }
    }
}

impl Grid {
    /// A grid at rest over the rectangle from `min`, `size` wide and high.
    ///
    /// # Errors
    /// A count out of `MIN_GRID..=MAX_GRID`, or a rectangle that is empty or out of range.
    pub fn new(
        min: DVec2,
        size: DVec2,
        columns: usize,
        rows: usize,
    ) -> Result<Self, DeformerError> {
        let counts = MIN_GRID..=MAX_GRID;
        if !counts.contains(&columns) || !counts.contains(&rows) {
            return Err(DeformerError::GridSize);
        }
        let far = min + size;
        if !(min.is_finite() && far.is_finite())
            || min.abs().max_element() > MAX_COORDINATE
            || far.abs().max_element() > MAX_COORDINATE
        {
            return Err(DeformerError::OutOfRange);
        }
        if size.x <= 1e-6 || size.y <= 1e-6 {
            return Err(DeformerError::EmptyArea);
        }
        let mut grid = Self {
            min,
            size,
            columns,
            rows,
            points: Arc::from([]),
            handles: None,
        };
        grid.points = grid.rest_points().into();
        Ok(grid)
    }

    /// The same grid posed with `points`, row by row from the top left.
    ///
    /// # Errors
    /// Not `columns × rows` points, or one out of range.
    pub fn with_points(mut self, points: Vec<DVec2>) -> Result<Self, DeformerError> {
        let expected = self.columns * self.rows;
        if points.len() != expected {
            return Err(DeformerError::PointCount {
                expected,
                got: points.len(),
            });
        }
        self.points = checked(points)?;
        Ok(self)
    }

    pub fn columns(&self) -> usize {
        self.columns
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    /// The rest rectangle's top left corner and size.
    pub fn area(&self) -> (DVec2, DVec2) {
        (self.min, self.size)
    }

    pub fn points(&self) -> &[DVec2] {
        &self.points
    }

    /// The point in `column` and `row` when at rest.
    pub fn rest_point(&self, column: usize, row: usize) -> DVec2 {
        let step = DVec2::new(
            column as f64 / (self.columns - 1) as f64,
            row as f64 / (self.rows - 1) as f64,
        );
        self.min + self.size * step
    }

    /// Every point at rest, row by row.
    pub fn rest_points(&self) -> Vec<DVec2> {
        (0..self.rows)
            .flat_map(|row| (0..self.columns).map(move |column| (column, row)))
            .map(|(column, row)| self.rest_point(column, row))
            .collect()
    }

    /// The same grid at rest.
    #[must_use]
    pub fn rest(&self) -> Self {
        Self {
            points: self.rest_points().into(),
            handles: None,
            ..self.clone()
        }
    }

    /// The same grid with each point's own handles as `handles` says, row by row; `None` for a
    /// point that takes its neighbours'. All `None` is kept as none.
    ///
    /// # Errors
    /// Not one for each point, or a handle out of range.
    pub fn with_handles(
        mut self,
        handles: Vec<Option<GridHandles>>,
    ) -> Result<Self, DeformerError> {
        if handles.len() != self.points.len() {
            return Err(DeformerError::PointCount {
                expected: self.points.len(),
                got: handles.len(),
            });
        }
        if !handles.iter().flatten().all(GridHandles::is_finite) {
            return Err(DeformerError::OutOfRange);
        }
        self.handles = handles.iter().any(Option::is_some).then(|| handles.into());
        Ok(self)
    }

    /// Each point's own handles, row by row; `None` where it has none.
    pub fn handles(&self) -> Vec<Option<GridHandles>> {
        self.handles
            .as_deref()
            .map_or_else(|| vec![None; self.points.len()], <[_]>::to_vec)
    }

    /// The handles each point shows: its own, or the ones its neighbours give it.
    pub fn shown_handles(&self) -> Vec<GridHandles> {
        let own = self.handles();
        (0..self.rows)
            .flat_map(|row| (0..self.columns).map(move |column| (column, row)))
            .zip(own)
            .map(|((column, row), own)| own.unwrap_or_else(|| self.auto_handles(column, row)))
            .collect()
    }

    /// The handles a point gets from its neighbours: those of a smooth curve through them.
    fn auto_handles(&self, column: usize, row: usize) -> GridHandles {
        let (c, r) = (column as isize, row as isize);
        let across = (self.at(c + 1, r) - self.at(c - 1, r)) / 6.0;
        let down = (self.at(c, r + 1) - self.at(c, r - 1)) / 6.0;
        GridHandles {
            left: -across,
            right: across,
            up: -down,
            down,
        }
    }

    pub fn is_rest(&self) -> bool {
        self.handles.is_none()
            && self
                .points
                .iter()
                .zip(self.rest_points())
                .all(|(p, r)| p.distance(r) < 1e-9)
    }

    /// Whether `other` rests where this does, with as many columns and rows.
    pub fn same_rest(&self, other: &Self) -> bool {
        (self.columns, self.rows, self.min, self.size)
            == (other.columns, other.rows, other.min, other.size)
    }

    /// A posed point; outside the grid, the nearest edge point, carried on in a straight line,
    /// so the grid has a value everywhere and is smooth across its cells.
    fn at(&self, column: isize, row: isize) -> DVec2 {
        let (last_c, last_r) = (self.columns as isize - 1, self.rows as isize - 1);
        if column < 0 {
            return 2.0 * self.at(0, row) - self.at(1, row);
        }
        if column > last_c {
            return 2.0 * self.at(last_c, row) - self.at(last_c - 1, row);
        }
        if row < 0 {
            return 2.0 * self.at(column, 0) - self.at(column, 1);
        }
        if row > last_r {
            return 2.0 * self.at(column, last_r) - self.at(column, last_r - 1);
        }
        self.points[row as usize * self.columns + column as usize]
    }

    /// Where the grid takes `p`. Outside the rest rectangle a point moves by as much as the
    /// nearest point on its edge.
    pub fn map(&self, p: DVec2) -> DVec2 {
        let far = self.min + self.size;
        let inside = p.clamp(self.min, far);
        let moved = self.map_inside(inside);
        moved + (p - inside)
    }

    fn map_inside(&self, p: DVec2) -> DVec2 {
        let cells = DVec2::new((self.columns - 1) as f64, (self.rows - 1) as f64);
        let at = (p - self.min) / self.size * cells;
        let column = (at.x.floor() as isize).clamp(0, self.columns as isize - 2);
        let row = (at.y.floor() as isize).clamp(0, self.rows as isize - 2);
        let (u, v) = (at.x - column as f64, at.y - row as f64);
        if let Some(handles) = self.handles.as_deref() {
            return self.patch(handles, column, row).at(u, v);
        }
        let across = |r: isize| {
            catmull_rom(
                self.at(column - 1, r),
                self.at(column, r),
                self.at(column + 1, r),
                self.at(column + 2, r),
                u,
            )
        };
        catmull_rom(
            across(row - 1),
            across(row),
            across(row + 1),
            across(row + 2),
            v,
        )
    }

    /// The cell from `column`, `row` as a Bézier patch: the smooth one through the points around
    /// it, with each edge's handles swapped for the points' own and the inside moved with them.
    fn patch(&self, handles: &[Option<GridHandles>], column: isize, row: isize) -> Patch {
        // A smooth curve's four controls from four points it passes, the middle two its ends.
        let controls = |q: [DVec2; 4]| {
            [
                q[1],
                q[1] + (q[2] - q[0]) / 6.0,
                q[2] - (q[3] - q[1]) / 6.0,
                q[2],
            ]
        };
        // Down each column of four points first, then across each row of the result.
        let mut down = [[DVec2::ZERO; 4]; 4];
        for (a, column_controls) in down.iter_mut().enumerate() {
            let c = column - 1 + a as isize;
            *column_controls = controls([
                self.at(c, row - 1),
                self.at(c, row),
                self.at(c, row + 1),
                self.at(c, row + 2),
            ]);
        }
        let mut net = [[DVec2::ZERO; 4]; 4];
        for j in 0..4 {
            let across = controls([down[0][j], down[1][j], down[2][j], down[3][j]]);
            for i in 0..4 {
                net[i][j] = across[i];
            }
        }
        let auto = net;
        let own = |dc: usize, dr: usize| {
            let index = (row as usize + dr) * self.columns + column as usize + dc;
            handles.get(index).copied().flatten()
        };
        let corner = |i: usize, j: usize| auto[i][j];
        // net[i][j]: i across (u), j down (v); corners at 0 and 3.
        let edges = [
            ((0, 0), (1, 0), (0, 1), own(0, 0).map(|h| (h.right, h.down))),
            ((3, 0), (2, 0), (3, 1), own(1, 0).map(|h| (h.left, h.down))),
            ((0, 3), (1, 3), (0, 2), own(0, 1).map(|h| (h.right, h.up))),
            ((3, 3), (2, 3), (3, 2), own(1, 1).map(|h| (h.left, h.up))),
        ];
        for ((ci, cj), (ui, uj), (vi, vj), handles) in edges {
            let Some((along_u, along_v)) = handles else {
                continue;
            };
            let at = corner(ci, cj);
            net[ui][uj] = at + along_u;
            net[vi][vj] = at + along_v;
        }
        // Each inner control moves as the two edge controls beside it did.
        for (inner, u_edge, v_edge) in [
            ((1, 1), (1, 0), (0, 1)),
            ((2, 1), (2, 0), (3, 1)),
            ((1, 2), (1, 3), (0, 2)),
            ((2, 2), (2, 3), (3, 2)),
        ] {
            let moved = (net[u_edge.0][u_edge.1] - auto[u_edge.0][u_edge.1])
                + (net[v_edge.0][v_edge.1] - auto[v_edge.0][v_edge.1]);
            net[inner.0][inner.1] = auto[inner.0][inner.1] + moved;
        }
        Patch(net)
    }
}

/// A bicubic Bézier patch, its controls `[across][down]`.
struct Patch([[DVec2; 4]; 4]);

impl Patch {
    fn at(&self, u: f64, v: f64) -> DVec2 {
        let weights = |t: f64| {
            let s = 1.0 - t;
            [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]
        };
        let (wu, wv) = (weights(u), weights(v));
        let mut out = DVec2::ZERO;
        for (i, column) in self.0.iter().enumerate() {
            for (j, control) in column.iter().enumerate() {
                out += *control * (wu[i] * wv[j]);
            }
        }
        out
    }
}

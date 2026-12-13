//! A deformer grid: columns and rows of points over a rest rectangle, which the artwork follows.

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
            ..self.clone()
        }
    }

    pub fn is_rest(&self) -> bool {
        self.points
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
}

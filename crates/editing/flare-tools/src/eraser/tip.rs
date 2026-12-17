//! The shape of the Eraser's tip. A round tip's area is `eraser_outline`; a square one, which
//! keeps its sides to the axes as Animate's does, sweeps along the drag as a chain of hexagons
//! (each the hull of the square at two neighbouring points), all wound the same way so the cut
//! takes their union.

use flare_input::InputSample;
use glamx::DVec2;

use super::{MAX_ERASER_SIZE, eraser_outline};

/// The most points of a drag a square tip sweeps along; the rest are left off.
pub const MAX_SQUARE_POINTS: usize = 4_000;

/// The shape of the Eraser's tip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TipShape {
    #[default]
    Round,
    Square,
}

impl TipShape {
    /// The name the command line and the MCP server take.
    pub fn name(self) -> &'static str {
        match self {
            Self::Round => "round",
            Self::Square => "square",
        }
    }

    /// The shape `name` names, ignoring case.
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Round, Self::Square]
            .into_iter()
            .find(|s| s.name().eq_ignore_ascii_case(name.trim()))
    }
}

/// The closed outlines a tip of `shape`, `size` across, covers along `samples`. Round gives the
/// one outline of [`eraser_outline`]; Square gives one hexagon per stretch (a square for a press
/// that does not move). Empty for a size that is not a positive number.
pub fn tip_outlines(
    shape: TipShape,
    samples: &[InputSample],
    size: f64,
    pressure: bool,
) -> Vec<Vec<DVec2>> {
    match shape {
        TipShape::Round => {
            let outline = eraser_outline(samples, size, pressure);
            if outline.is_empty() {
                vec![]
            } else {
                vec![outline]
            }
        }
        TipShape::Square => {
            if !(size.is_finite() && size > 0.0) {
                return Vec::new();
            }
            let half = size.min(MAX_ERASER_SIZE) / 2.0;
            let points: Vec<DVec2> = samples
                .iter()
                .take(MAX_SQUARE_POINTS)
                .map(|s| DVec2::new(s.x, s.y))
                .filter(|p| p.is_finite())
                .collect();
            let corners = |p: DVec2| {
                [
                    p + DVec2::new(-half, -half),
                    p + DVec2::new(half, -half),
                    p + DVec2::new(half, half),
                    p + DVec2::new(-half, half),
                ]
            };
            match points.as_slice() {
                [] => Vec::new(),
                [p] => vec![corners(*p).to_vec()],
                _ => points
                    .windows(2)
                    .map(|w| {
                        let mut all = corners(w[0]).to_vec();
                        all.extend(corners(w[1]));
                        hull(all)
                    })
                    .collect(),
            }
        }
    }
}

/// The convex hull of `points`, counter-clockwise (Andrew's monotone chain).
fn hull(mut points: Vec<DVec2>) -> Vec<DVec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |o: DVec2, a: DVec2, b: DVec2| (a - o).perp_dot(b - o);
    let mut out: Vec<DVec2> = Vec::new();
    for pass in 0..2 {
        let start = out.len();
        let iter: Box<dyn Iterator<Item = &DVec2>> = if pass == 0 {
            Box::new(points.iter())
        } else {
            Box::new(points.iter().rev())
        };
        for &p in iter {
            while out.len() >= start + 2 && cross(out[out.len() - 2], out[out.len() - 1], p) <= 0.0
            {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
    }
    out
}

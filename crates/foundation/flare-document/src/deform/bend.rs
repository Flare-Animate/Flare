//! A bend line: points along the artwork that it follows, as a rubber hose arm follows its
//! elbow and hand.

use std::sync::Arc;

use glamx::DVec2;

use super::vertex::{BendVertex, VertexKind, bezier};
use super::{DeformerError, MAX_BEND_POINTS, MIN_BEND_POINTS, checked};

#[path = "bend_fold.rs"]
mod fold;

/// A line of points through the artwork, a straight one usually when put on. Posed, the points
/// make a smooth curve, and the artwork goes along it: what lay a distance from the rest line, on
/// one side, lies as far from the curve on the same side, so a hose arm keeps its thickness. The
/// part between two rest points stays between the same two posed points, stretched or squeezed.
#[derive(Debug, Clone, PartialEq)]
pub struct Bend {
    rest: Arc<[DVec2]>,
    points: Arc<[DVec2]>,
    /// How the curve passes each point; none when every point is [`VertexKind::Auto`].
    vertices: Option<Arc<[BendVertex]>>,
}

impl Bend {
    /// A bend line at rest through `rest`, in order.
    ///
    /// # Errors
    /// A count out of `MIN_BEND_POINTS..=MAX_BEND_POINTS`, a point repeated after itself, or
    /// one out of range.
    pub fn new(rest: Vec<DVec2>) -> Result<Self, DeformerError> {
        if !(MIN_BEND_POINTS..=MAX_BEND_POINTS).contains(&rest.len()) {
            return Err(DeformerError::BendSize);
        }
        if rest.windows(2).any(|pair| pair[0].distance(pair[1]) < 1e-6) {
            return Err(DeformerError::RepeatedPoint);
        }
        let rest = checked(rest)?;
        Ok(Self {
            points: Arc::clone(&rest),
            rest,
            vertices: None,
        })
    }

    /// A straight bend line at rest from `from` to `to`, with `count` points evenly along it.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn straight(from: DVec2, to: DVec2, count: usize) -> Result<Self, DeformerError> {
        if !(MIN_BEND_POINTS..=MAX_BEND_POINTS).contains(&count) {
            return Err(DeformerError::BendSize);
        }
        let last = (count - 1) as f64;
        Self::new((0..count).map(|i| from.lerp(to, i as f64 / last)).collect())
    }

    /// The same line posed with `points`, in order.
    ///
    /// # Errors
    /// Not as many points as at rest, or one out of range.
    pub fn with_points(mut self, points: Vec<DVec2>) -> Result<Self, DeformerError> {
        if points.len() != self.rest.len() {
            return Err(DeformerError::PointCount {
                expected: self.rest.len(),
                got: points.len(),
            });
        }
        self.points = checked(points)?;
        Ok(self)
    }

    /// The same line with each point passed as `vertices` says, in order; all
    /// [`VertexKind::Auto`] is kept as none.
    ///
    /// # Errors
    /// Not as many as the points, or a handle out of range.
    pub fn with_vertices(mut self, vertices: Vec<BendVertex>) -> Result<Self, DeformerError> {
        if vertices.len() != self.rest.len() {
            return Err(DeformerError::PointCount {
                expected: self.rest.len(),
                got: vertices.len(),
            });
        }
        if !vertices.iter().all(BendVertex::is_finite) {
            return Err(DeformerError::OutOfRange);
        }
        self.vertices =
            (!vertices.iter().all(|v| v.kind == VertexKind::Auto)).then(|| vertices.into());
        Ok(self)
    }

    /// How the curve passes each point, in order.
    pub fn vertices(&self) -> Vec<BendVertex> {
        self.vertices.as_deref().map_or_else(
            || vec![BendVertex::default(); self.rest.len()],
            <[_]>::to_vec,
        )
    }

    /// Each point with the handles its curve shows there, whatever its kind: a point without
    /// handles of its own gets the ones its neighbours give it (none at a corner).
    pub fn shown_vertices(&self) -> Vec<BendVertex> {
        let pieces = self.pieces();
        let points = &self.points;
        self.vertices()
            .into_iter()
            .enumerate()
            .map(|(k, v)| {
                let into = k
                    .checked_sub(1)
                    .and_then(|i| pieces.get(i))
                    .map_or(DVec2::ZERO, |c| c[2] - points[k]);
                let out = pieces.get(k).map_or(DVec2::ZERO, |c| c[1] - points[k]);
                BendVertex::new(v.kind, into, out)
            })
            .collect()
    }

    /// The posed curve's pieces as cubic Béziers, one from each point to the next: an
    /// [`VertexKind::Auto`] point gets the handles a curve through its neighbours would have
    /// (the same curve as a Catmull-Rom spline), a corner none, the others their own.
    pub fn pieces(&self) -> Vec<[DVec2; 4]> {
        let points = &self.points;
        let vertices = self.vertices();
        let last = points.len() as isize - 1;
        let ghost = |i: isize| -> DVec2 {
            if i < 0 {
                2.0 * points[0] - points[1]
            } else if i > last {
                2.0 * points[last as usize] - points[last as usize - 1]
            } else {
                points[i as usize]
            }
        };
        let handles = |k: usize| -> (DVec2, DVec2) {
            let v = vertices[k];
            match v.kind {
                VertexKind::Auto => {
                    let k = k as isize;
                    let tangent = (ghost(k + 1) - ghost(k - 1)) / 6.0;
                    (-tangent, tangent)
                }
                VertexKind::Corner => (DVec2::ZERO, DVec2::ZERO),
                VertexKind::Smooth | VertexKind::Cusp => (v.handle_in, v.handle_out),
            }
        };
        (0..points.len() - 1)
            .map(|k| {
                let (_, out) = handles(k);
                let (into, _) = handles(k + 1);
                [
                    points[k],
                    points[k] + out,
                    points[k + 1] + into,
                    points[k + 1],
                ]
            })
            .collect()
    }

    pub fn rest(&self) -> &[DVec2] {
        &self.rest
    }

    pub fn points(&self) -> &[DVec2] {
        &self.points
    }

    /// The same line at rest.
    #[must_use]
    pub fn rest_pose(&self) -> Self {
        Self {
            points: Arc::clone(&self.rest),
            rest: Arc::clone(&self.rest),
            vertices: None,
        }
    }

    pub fn is_rest(&self) -> bool {
        self.vertices.is_none()
            && self
                .points
                .iter()
                .zip(self.rest.iter())
                .all(|(p, r)| p.distance(*r) < 1e-9)
    }
}

/// How finely each posed piece of the curve is measured, to go along it by length.
const SAMPLES: usize = 32;

/// One posed piece of the curve, measured: its controls, and at even steps of its parameter the
/// length run so far.
#[derive(Debug, Clone)]
struct Piece {
    controls: [DVec2; 4],
    runs: Vec<f64>,
    /// The curvature (positive turning left) at even steps of length along the piece.
    bends: Vec<f64>,
}

/// How many steps of length a piece's curvature is measured at.
const BENDS: usize = 64;

impl Piece {
    fn new(controls: [DVec2; 4]) -> Self {
        let mut run = 0.0;
        let mut last = controls[0];
        let runs = (0..=SAMPLES)
            .map(|i| {
                let at = bezier(controls, i as f64 / SAMPLES as f64);
                run += at.distance(last);
                last = at;
                run
            })
            .collect();
        let mut piece = Self {
            controls,
            runs,
            bends: Vec::new(),
        };
        piece.bends = (0..=BENDS)
            .map(|i| piece.curvature(piece.parameter(i as f64 / BENDS as f64)))
            .collect();
        piece
    }

    /// The curvature at parameter `t`, positive turning left.
    fn curvature(&self, t: f64) -> f64 {
        let (first, second) = self.derivatives(t);
        let speed = first.length();
        if speed > 1e-9 {
            first.perp_dot(second) / (speed * speed * speed)
        } else {
            0.0
        }
    }

    fn length(&self) -> f64 {
        self.runs.last().copied().unwrap_or(0.0)
    }

    /// The curve's parameter `along` (0 to 1) of its length.
    fn parameter(&self, along: f64) -> f64 {
        let wanted = along * self.length();
        let i = self.runs.partition_point(|r| *r < wanted).clamp(1, SAMPLES);
        let (a, b) = (self.runs[i - 1], self.runs[i]);
        let f = if b > a { (wanted - a) / (b - a) } else { 0.0 };
        (i as f64 - 1.0 + f) / SAMPLES as f64
    }

    /// The first and second derivatives at parameter `t`.
    fn derivatives(&self, t: f64) -> (DVec2, DVec2) {
        let [p0, p1, p2, p3] = self.controls;
        let u = 1.0 - t;
        let first = 3.0 * (u * u * (p1 - p0) + 2.0 * u * t * (p2 - p1) + t * t * (p3 - p2));
        let second = 6.0 * (u * (p2 - 2.0 * p1 + p0) + t * (p3 - 2.0 * p2 + p1));
        (first, second)
    }
}

/// A bend line with its posed curve measured, ready to move many points.
#[derive(Debug, Clone)]
pub struct Prepared {
    rest: Arc<[DVec2]>,
    pieces: Vec<Piece>,
    points: Arc<[DVec2]>,
}

impl Prepared {
    pub(super) fn new(bend: &Bend) -> Self {
        Self {
            rest: Arc::clone(&bend.rest),
            pieces: bend.pieces().into_iter().map(Piece::new).collect(),
            points: Arc::clone(&bend.points),
        }
    }

    /// Where the line takes `p`: as far from the posed curve as it was from the line. Where the
    /// curve turns tighter than `p` is deep, the inside folds to a crease where it would cross
    /// itself (`bend_fold.rs`); where it turns back on itself without crossing (a hairpin), what
    /// lay farther from the line than the curve's radius is drawn in short of its centre instead,
    /// so the inside never spikes or leaves holes.
    pub fn map(&self, p: DVec2) -> DVec2 {
        let (piece, along, side) = self.on_rest(p);
        let (at, tangent, curvature) = self.on_posed(piece, along);
        let normal = DVec2::new(-tangent.y, tangent.x);
        if !self.turns_past(piece, along, side) {
            return at + normal * side;
        }
        if let Some(crease) = self.fold(piece, along, side) {
            return crease;
        }
        if side * curvature <= 0.0 || side.abs() * curvature.abs() < 1.0 {
            return at + normal * side;
        }
        let sharpest = self.sharpest(piece, along, side, curvature);
        at + normal * inside_of_bend(side, sharpest)
    }

    /// The sharpest turn the curve makes on `side` of it within a reach as long as `side` is
    /// deep, around `along` on piece `k`: a point deep inside a bend is held back by the bend's
    /// tightest part nearby, so neighbouring points fold in together instead of crossing.
    fn sharpest(&self, k: usize, along: f64, side: f64, curvature: f64) -> f64 {
        let piece = &self.pieces[k];
        let length = piece.length();
        if length <= 1e-12 || side == 0.0 {
            return curvature;
        }
        let reach = 2.0 * side.abs() / length;
        // Only turns toward the point's side hold it back; a turn farther off counts for less,
        // so the hold changes smoothly from point to point.
        let mut sharpest = if curvature * side > 0.0 {
            curvature.abs()
        } else {
            0.0
        };
        for (i, bend) in piece.bends.iter().enumerate() {
            let offset = (i as f64 / BENDS as f64 - along) / reach;
            if offset.abs() < 1.0 && bend * side > 0.0 {
                sharpest = sharpest.max(bend.abs() * (1.0 - offset * offset));
            }
        }
        sharpest * side.signum()
    }

    /// Which rest piece `p` is nearest, how far along it (0 to 1, beyond at the two ends), and
    /// how far to its left (negative to its right).
    fn on_rest(&self, p: DVec2) -> (usize, f64, f64) {
        let last = self.rest.len() - 2;
        let mut best = (0, 0.0, 0.0, f64::INFINITY);
        for (k, pair) in self.rest.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let d = b - a;
            let raw = (p - a).dot(d) / d.length_squared();
            // Only the first piece reaches back past the start, and only the last past the end.
            let low = if k == 0 { f64::NEG_INFINITY } else { 0.0 };
            let high = if k == last { f64::INFINITY } else { 1.0 };
            let t = raw.clamp(low, high);
            let foot = a + d * t;
            let distance = p.distance(foot);
            if distance < best.3 {
                let dir = d.normalize();
                let side = (p - foot).dot(DVec2::new(-dir.y, dir.x));
                best = (k, t, side, distance);
            }
        }
        (best.0, best.1, best.2)
    }

    /// The posed curve's point, unit direction and curvature (positive turning left) `along`
    /// (0 to 1 by length) its piece `k`; beyond the ends it carries on straight.
    fn on_posed(&self, k: usize, along: f64) -> (DVec2, DVec2, f64) {
        let piece = &self.pieces[k];
        let length = piece.length();
        if length <= 1e-12 {
            return (piece.controls[0], self.fallback_direction(k), 0.0);
        }
        let direction = |t: f64| {
            let (d, _) = piece.derivatives(t);
            if d.length_squared() > 1e-18 {
                d.normalize()
            } else {
                let ahead = bezier(piece.controls, (t + 0.01).min(1.0))
                    - bezier(piece.controls, (t - 0.01).max(0.0));
                if ahead.length_squared() > 1e-18 {
                    ahead.normalize()
                } else {
                    self.fallback_direction(k)
                }
            }
        };
        // Only past the line's ends does it carry on straight; at a point between two pieces
        // the curve's own bend still counts, or the inside of a bend there would spike out.
        if along < 0.0 {
            let dir = direction(0.0);
            return (piece.controls[0] + dir * along * length, dir, 0.0);
        }
        if along > 1.0 {
            let dir = direction(1.0);
            return (piece.controls[3] + dir * (along - 1.0) * length, dir, 0.0);
        }
        let t = if along >= 1.0 {
            1.0
        } else {
            piece.parameter(along)
        };
        (bezier(piece.controls, t), direction(t), piece.curvature(t))
    }

    /// A piece pulled to nothing still needs a way to face: its two posed ends', or the rest
    /// piece's.
    fn fallback_direction(&self, k: usize) -> DVec2 {
        let posed = self.points[k + 1] - self.points[k];
        let rest = self.rest[k + 1] - self.rest[k];
        if posed.length_squared() > 1e-18 {
            posed.normalize()
        } else {
            rest.normalize()
        }
    }
}

/// How far from the curve a point `side` from the line lands where the curve turns by
/// `curvature`. Outside the bend, and within half the radius inside it, as far as it was; deeper
/// inside it nears the centre without reaching it, smoothly.
fn inside_of_bend(side: f64, curvature: f64) -> f64 {
    if side * curvature <= 0.0 {
        return side;
    }
    // Kept a little short of the centre, so the folded inside stays a smooth curve.
    let radius = 0.8 / curvature.abs();
    let depth = side.abs();
    if depth <= radius * 0.5 {
        return side;
    }
    side.signum() * (radius - radius * radius / (4.0 * depth))
}

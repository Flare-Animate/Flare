//! A bend line: points along the artwork that it follows, as a rubber hose arm follows its
//! elbow and hand.

use std::sync::Arc;

use glamx::DVec2;

use super::vertex::{BendVertex, VertexKind, bezier};
use super::{DeformerError, MAX_BEND_POINTS, MIN_BEND_POINTS, checked};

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
const SAMPLES: usize = 24;

/// A bend line with its posed curve measured, ready to move many points.
#[derive(Debug, Clone)]
pub struct Prepared {
    rest: Arc<[DVec2]>,
    /// Per posed piece: the curve's points at even steps, and the length run to each.
    pieces: Vec<Vec<(DVec2, f64)>>,
    points: Arc<[DVec2]>,
}

impl Prepared {
    pub(super) fn new(bend: &Bend) -> Self {
        let points = Arc::clone(&bend.points);
        let pieces = bend
            .pieces()
            .into_iter()
            .map(|controls| {
                let mut run = 0.0;
                let mut last = controls[0];
                (0..=SAMPLES)
                    .map(|i| {
                        let at = bezier(controls, i as f64 / SAMPLES as f64);
                        run += at.distance(last);
                        last = at;
                        (at, run)
                    })
                    .collect()
            })
            .collect();
        Self {
            rest: Arc::clone(&bend.rest),
            pieces,
            points,
        }
    }

    /// Where the line takes `p`.
    pub fn map(&self, p: DVec2) -> DVec2 {
        let (piece, along, side) = self.on_rest(p);
        let (at, tangent) = self.on_posed(piece, along);
        let normal = DVec2::new(-tangent.y, tangent.x);
        at + normal * side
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

    /// The posed curve's point and unit direction `along` (0 to 1 by length) its piece `k`;
    /// beyond the ends it carries on straight.
    fn on_posed(&self, k: usize, along: f64) -> (DVec2, DVec2) {
        let samples = &self.pieces[k];
        let length = samples.last().map_or(0.0, |s| s.1);
        let direction = |i: usize, j: usize| {
            let d = samples[j].0 - samples[i].0;
            if d.length_squared() > 1e-18 {
                d.normalize()
            } else {
                self.fallback_direction(k)
            }
        };
        if length <= 1e-12 {
            return (samples[0].0, self.fallback_direction(k));
        }
        if along <= 0.0 {
            let dir = direction(0, 1);
            return (samples[0].0 + dir * along * length, dir);
        }
        if along >= 1.0 {
            let dir = direction(SAMPLES - 1, SAMPLES);
            return (samples[SAMPLES].0 + dir * (along - 1.0) * length, dir);
        }
        let wanted = along * length;
        let i = samples.partition_point(|s| s.1 < wanted).clamp(1, SAMPLES);
        let (a, b) = (samples[i - 1], samples[i]);
        let f = if b.1 > a.1 {
            (wanted - a.1) / (b.1 - a.1)
        } else {
            0.0
        };
        (a.0.lerp(b.0, f), direction(i - 1, i))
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

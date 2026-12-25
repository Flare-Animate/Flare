//! Rulers that guide a freehand stroke, as perspective and ellipse rulers in drawing programs
//! (Lazy Nezumi's among them) do: the hand draws freely and every sample is moved onto the track
//! the ruler gives through where the stroke started.
//!
//! - **Parallel lines**: straight lines at one angle.
//! - **Perspective**: straight lines through one, two or three vanishing points. Which point a
//!   stroke heads for is decided by the direction it first moves in, so one ruler draws all three
//!   families of a two- or three-point perspective.
//! - **Ellipses**: concentric ellipses (circles at a ratio of 1) about a centre, turned by the
//!   angle.

use flare_input::InputSample;
use glamx::DVec2;

/// How far a stroke moves on screen, in pixels, before a ruler of lines decides which line it
/// follows. Until then the stroke stays where it started.
pub const LOCK_DISTANCE_PX: f64 = 6.0;
/// The most vanishing points a perspective ruler has.
pub const MAX_VANISHING_POINTS: usize = 3;
/// The flattest ellipse, as its short axis over its long one.
pub const MIN_RATIO: f64 = 0.05;
/// How far a line the stage shows runs from the pointer each way, in stage units.
const PREVIEW_REACH: f64 = 100_000.0;
/// How many straight pieces an ellipse is shown with.
const ELLIPSE_PIECES: usize = 96;

/// Which ruler guides the stroke.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GuideKind {
    #[default]
    Off,
    Parallel,
    Perspective,
    Ellipse,
}

impl GuideKind {
    pub const ALL: [Self; 4] = [Self::Off, Self::Parallel, Self::Perspective, Self::Ellipse];

    /// The name the command line, the MCP server and the preferences use.
    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Parallel => "parallel",
            Self::Perspective => "perspective",
            Self::Ellipse => "ellipse",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }
}

/// A ruler and where it stands on the stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub kind: GuideKind,
    /// Degrees counter-clockwise, up positive as on a protractor: the parallel lines' angle, or
    /// how far the ellipses' long axis is turned from level.
    pub angle: f64,
    /// The vanishing points, the first [`Guide::vanishing`] of them used; the first is also the
    /// ellipses' centre. In stage units.
    pub points: [DVec2; MAX_VANISHING_POINTS],
    /// How many vanishing points a perspective has, 1 to [`MAX_VANISHING_POINTS`].
    pub vanishing: usize,
    /// The ellipses' short axis over their long one, [`MIN_RATIO`] to 1.
    pub ratio: f64,
}

impl Default for Guide {
    fn default() -> Self {
        Self::placed_on(DVec2::new(550.0, 400.0))
    }
}

impl Guide {
    /// A ruler that is off, its points placed for a stage `extent` wide and high: the centre in
    /// the middle, a two-point perspective's points at the sides of the horizon through it, and
    /// a third far below.
    pub fn placed_on(extent: DVec2) -> Self {
        let center = extent / 2.0;
        Self {
            kind: GuideKind::Off,
            angle: 0.0,
            points: [
                DVec2::new(-extent.x * 0.25, center.y),
                DVec2::new(extent.x * 1.25, center.y),
                DVec2::new(center.x, extent.y * 3.0),
            ],
            vanishing: 2,
            ratio: 0.5,
        }
        .with_center(center)
    }

    /// The ruler with its first point, the ellipses' centre, at `center`.
    fn with_center(mut self, center: DVec2) -> Self {
        self.points[0] = center;
        self
    }

    /// The points that can be dragged on the stage for this ruler: the centre of the ellipses, or
    /// the vanishing points in use. Parallel lines have none.
    pub fn handles(&self) -> &[DVec2] {
        match self.kind {
            GuideKind::Off | GuideKind::Parallel => &[],
            GuideKind::Ellipse => &self.points[..1],
            GuideKind::Perspective => &self.points[..self.vanishing.clamp(1, MAX_VANISHING_POINTS)],
        }
    }

    /// Moves handle `index` to `to`; anything not finite, or no such handle, changes nothing.
    pub fn move_handle(&mut self, index: usize, to: DVec2) {
        if index < self.handles().len() && to.is_finite() {
            // Far beyond any stage, and kept small enough for the geometry to stay exact.
            self.points[index] = to.clamp(DVec2::splat(-1.0e6), DVec2::splat(1.0e6));
        }
    }

    /// The handle nearest `at`, if one is within `reach` stage units.
    pub fn handle_near(&self, at: DVec2, reach: f64) -> Option<usize> {
        self.handles()
            .iter()
            .enumerate()
            .map(|(i, p)| (i, p.distance(at)))
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// The direction of the parallel lines, or of the ellipses' long axis, on the stage, whose y
    /// runs down.
    fn direction(&self) -> DVec2 {
        let turn = self.angle.to_radians();
        let d = DVec2::new(turn.cos(), -turn.sin());
        if d.is_finite() { d } else { DVec2::X }
    }

    fn ratio(&self) -> f64 {
        if self.ratio.is_finite() {
            self.ratio.clamp(MIN_RATIO, 1.0)
        } else {
            1.0
        }
    }

    /// `p` in the ellipses' own frame, where they are circles about the origin.
    fn circle_point(&self, p: DVec2) -> DVec2 {
        let d = self.direction();
        let q = p - self.points[0];
        DVec2::new(q.dot(d), q.dot(d.perp()) / self.ratio())
    }

    fn stage_point(&self, q: DVec2) -> DVec2 {
        let d = self.direction();
        self.points[0] + d * q.x + d.perp() * (q.y * self.ratio())
    }

    /// The tracks this ruler would guide a stroke along through `at`, as lines of stage points
    /// for drawing over the stage: one for parallel lines and ellipses, one a vanishing point
    /// for a perspective.
    pub fn preview(&self, at: DVec2) -> Vec<Vec<DVec2>> {
        match self.kind {
            GuideKind::Off => Vec::new(),
            GuideKind::Parallel => {
                let d = self.direction() * PREVIEW_REACH;
                vec![vec![at - d, at + d]]
            }
            GuideKind::Perspective => self
                .handles()
                .iter()
                .filter_map(|vp| {
                    let d = (at - *vp).try_normalize()?;
                    Some(vec![*vp, at + d * PREVIEW_REACH])
                })
                .collect(),
            GuideKind::Ellipse => {
                let radius = self.circle_point(at).length();
                if !(radius.is_finite() && radius > 0.0) {
                    return Vec::new();
                }
                let line = (0..=ELLIPSE_PIECES)
                    .map(|i| {
                        let t = std::f64::consts::TAU * i as f64 / ELLIPSE_PIECES as f64;
                        self.stage_point(DVec2::new(t.cos(), t.sin()) * radius)
                    })
                    .collect();
                vec![line]
            }
        }
    }
}

/// The track a stroke has been put on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Track {
    Line { origin: DVec2, direction: DVec2 },
    Ellipse { radius: f64 },
}

/// One stroke guided by a ruler: made when the pen goes down, fed every sample.
#[derive(Clone, Debug)]
pub struct Guided {
    guide: Guide,
    lock_distance: f64,
    start: Option<InputSample>,
    track: Option<Track>,
}

impl Guided {
    /// A stroke guided by `guide` at a `zoom` of that many screen pixels a stage unit.
    pub fn new(guide: Guide, zoom: f64) -> Self {
        let zoom = if zoom.is_finite() && zoom > 0.0 {
            zoom
        } else {
            1.0
        };
        Self {
            guide,
            lock_distance: LOCK_DISTANCE_PX / zoom,
            start: None,
            track: None,
        }
    }

    pub fn is_on(&self) -> bool {
        self.guide.kind != GuideKind::Off
    }

    /// Where `sample` goes on the ruler's track, or `None` while a ruler of lines has not yet
    /// seen enough of the stroke to choose its line.
    pub fn push(&mut self, sample: InputSample) -> Option<InputSample> {
        if !self.is_on() {
            return Some(sample);
        }
        let at = DVec2::new(sample.x, sample.y);
        let Some(start) = self.start else {
            self.start = Some(sample);
            if self.guide.kind == GuideKind::Ellipse {
                self.track = Some(Track::Ellipse {
                    radius: self.guide.circle_point(at).length(),
                });
            }
            return Some(sample);
        };
        let from = DVec2::new(start.x, start.y);
        if self.track.is_none() {
            let moved = at - from;
            if moved.length() < self.lock_distance {
                return None;
            }
            self.track = self.choose_line(from, moved);
        }
        let onto = match self.track? {
            Track::Line { origin, direction } => origin + direction * (at - origin).dot(direction),
            Track::Ellipse { radius } => {
                let q = self.guide.circle_point(at);
                match q.try_normalize() {
                    Some(round) => self.guide.stage_point(round * radius),
                    None => from,
                }
            }
        };
        Some(InputSample {
            x: onto.x,
            y: onto.y,
            ..sample
        })
    }

    /// The line through `from` that a stroke that first moved by `moved` follows: for a
    /// perspective, the one to the vanishing point most in line with the move.
    fn choose_line(&self, from: DVec2, moved: DVec2) -> Option<Track> {
        let heading = moved.try_normalize()?;
        let direction = match self.guide.kind {
            GuideKind::Off | GuideKind::Ellipse => return None,
            GuideKind::Parallel => self.guide.direction(),
            GuideKind::Perspective => self
                .guide
                .handles()
                .iter()
                .filter_map(|vp| (*vp - from).try_normalize())
                .max_by(|a, b| a.dot(heading).abs().total_cmp(&b.dot(heading).abs()))
                // A stroke started on a vanishing point heads where it moved.
                .unwrap_or(heading),
        };
        Some(Track::Line {
            origin: from,
            direction,
        })
    }
}

/// `samples` as `guide` lays them, a whole stroke at once at 100% zoom.
pub fn guide_all(samples: &[InputSample], guide: Guide) -> Vec<InputSample> {
    let mut guided = Guided::new(guide, 1.0);
    if !guided.is_on() {
        return samples.to_vec();
    }
    samples.iter().filter_map(|s| guided.push(*s)).collect()
}

#[cfg(test)]
mod tests;

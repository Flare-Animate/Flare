//! A stroke's width points: their order, their limits and how they are edited.

use std::sync::Arc;

use thiserror::Error;

use super::monotone::monotone;
use super::preset::ProfilePreset;

/// Most width points one profile keeps.
pub const MAX_WIDTH_POINTS: usize = 64;
/// Widest a side may be, as a factor of the stroke's nominal half-width.
pub const MAX_WIDTH_FACTOR: f32 = 16.0;
/// Width points closer than this (in `t`) are one point.
const MERGE: f32 = 1e-3;

/// A point on a stroke where its width is set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WidthPoint {
    /// Position along the subpath, `0..=1` by arc length.
    pub t: f32,
    /// Half-width on the left of the direction of travel, as a factor of the nominal half-width.
    pub left: f32,
    /// Half-width on the right, as a factor of the nominal half-width.
    pub right: f32,
}

impl WidthPoint {
    pub const fn new(t: f32, left: f32, right: f32) -> WidthPoint {
        WidthPoint { t, left, right }
    }

    /// The point with its values in range, or the reason it is not: commands use this, so a bad
    /// value is refused rather than changed.
    pub fn checked(self) -> Result<WidthPoint, WidthError> {
        if !(self.t.is_finite() && self.left.is_finite() && self.right.is_finite()) {
            return Err(WidthError::NotFinite);
        }
        let factor = 0.0..=MAX_WIDTH_FACTOR;
        if !(0.0..=1.0).contains(&self.t)
            || !factor.contains(&self.left)
            || !factor.contains(&self.right)
        {
            return Err(WidthError::OutOfRange);
        }
        Ok(self)
    }

    /// The point with its values clamped into range (a file's values are never refused, only kept
    /// within bounds); `None` when its position is not a number.
    fn sanitized(self) -> Option<WidthPoint> {
        let factor = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, MAX_WIDTH_FACTOR)
            } else {
                1.0
            }
        };
        self.t.is_finite().then(|| WidthPoint {
            t: self.t.clamp(0.0, 1.0),
            left: factor(self.left),
            right: factor(self.right),
        })
    }
}

/// Why a width edit is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum WidthError {
    #[error("a width point needs finite values")]
    NotFinite,
    #[error(
        "a width point's position must be between 0 and 1, and each width between 0 and {MAX_WIDTH_FACTOR} (a factor of the stroke's width)"
    )]
    OutOfRange,
    #[error("a stroke keeps at most {MAX_WIDTH_POINTS} width points")]
    TooMany,
    #[error("there is no width point {0}")]
    NoSuchPoint(usize),
}

/// A stroke's width points: sorted by position, at least one, at most [`MAX_WIDTH_POINTS`], with
/// factors in `0..=MAX_WIDTH_FACTOR`. It is never uniform: a profile that is all nominal width is
/// no profile at all, so [`WidthProfile::new`] answers `None` for it. `Arc`-shared, so copying a
/// shape never copies its points.
#[derive(Debug, Clone, PartialEq)]
pub struct WidthProfile {
    points: Arc<[WidthPoint]>,
}

impl WidthProfile {
    /// A profile from points that are kept within bounds (a file's values). `None` when they are
    /// none, or make a uniform stroke.
    pub fn new(points: Vec<WidthPoint>) -> Option<WidthProfile> {
        let profile = WidthProfile::sanitized(points);
        (!profile.is_uniform()).then_some(profile)
    }

    /// A profile from points an edit gives, refused when one is out of range or there are too
    /// many. `Ok(None)` when they make a uniform stroke, which is stored as no profile.
    pub fn checked(points: Vec<WidthPoint>) -> Result<Option<WidthProfile>, WidthError> {
        if points.len() > MAX_WIDTH_POINTS {
            return Err(WidthError::TooMany);
        }
        let points = points
            .into_iter()
            .map(WidthPoint::checked)
            .collect::<Result<Vec<_>, _>>()?;
        let profile = WidthProfile::sanitized(points);
        Ok((!profile.is_uniform()).then_some(profile))
    }

    /// Sorted, the last of two points at one place kept, bounded. May be uniform.
    fn sanitized(points: Vec<WidthPoint>) -> WidthProfile {
        let mut pts: Vec<WidthPoint> = points
            .into_iter()
            .take(MAX_WIDTH_POINTS * 4)
            .filter_map(WidthPoint::sanitized)
            .collect();
        pts.sort_by(|a, b| a.t.total_cmp(&b.t));
        let mut out: Vec<WidthPoint> = Vec::with_capacity(pts.len());
        for p in pts {
            match out.last_mut() {
                Some(last) if p.t - last.t < MERGE => *last = WidthPoint { t: last.t, ..p },
                _ => out.push(p),
            }
        }
        out.truncate(MAX_WIDTH_POINTS);
        WidthProfile { points: out.into() }
    }

    pub fn points(&self) -> &[WidthPoint] {
        &self.points
    }

    /// No points, or every side of every point at the nominal width.
    pub fn is_uniform(&self) -> bool {
        self.points
            .iter()
            .all(|p| (p.left - 1.0).abs() < 1e-4 && (p.right - 1.0).abs() < 1e-4)
    }

    /// The widest either side gets, as a factor of the nominal half-width. The interpolation
    /// never exceeds its points, so this bounds the outline.
    pub fn max_factor(&self) -> f32 {
        self.points
            .iter()
            .fold(0.0f32, |m, p| m.max(p.left).max(p.right))
    }

    /// The half-width factors `(left, right)` at `t` along a subpath.
    pub fn at(&self, t: f32) -> (f32, f32) {
        let t = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        (
            monotone(&self.points, t, |p| p.left),
            monotone(&self.points, t, |p| p.right),
        )
    }

    /// The index of the point at `t` (within the merge distance), if there is one.
    pub fn index_at(&self, t: f32) -> Option<usize> {
        self.points.iter().position(|p| (p.t - t).abs() < MERGE)
    }

    /// With point `p` added (replacing one already at its place); `None` when the result is
    /// uniform.
    pub fn with_point(&self, p: WidthPoint) -> Option<WidthProfile> {
        let mut v: Vec<WidthPoint> = self
            .points
            .iter()
            .copied()
            .filter(|q| (q.t - p.t).abs() >= MERGE)
            .collect();
        v.push(p);
        WidthProfile::new(v)
    }

    /// With point `index` replaced by `p`, kept between its neighbours so the order, and so the
    /// indices, stay the same. `None` when the result is uniform.
    pub fn with_replaced(
        &self,
        index: usize,
        p: WidthPoint,
    ) -> Result<Option<WidthProfile>, WidthError> {
        let mut v = self.points.to_vec();
        let lo = index
            .checked_sub(1)
            .and_then(|i| v.get(i))
            .map_or(0.0, |q| q.t + MERGE * 1.5);
        let hi = v.get(index + 1).map_or(1.0, |q| q.t - MERGE * 1.5);
        let slot = v.get_mut(index).ok_or(WidthError::NoSuchPoint(index))?;
        let t = if lo <= hi { p.t.clamp(lo, hi) } else { slot.t };
        *slot = WidthPoint { t, ..p };
        Ok(WidthProfile::new(v))
    }

    /// Without point `index`; `None` when what is left is uniform.
    pub fn without(&self, index: usize) -> Result<Option<WidthProfile>, WidthError> {
        if index >= self.points.len() {
            return Err(WidthError::NoSuchPoint(index));
        }
        let v: Vec<WidthPoint> = self
            .points
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != index)
            .map(|(_, p)| *p)
            .collect();
        Ok(WidthProfile::new(v))
    }

    /// The profile `t` of the way from `a` to `b`; `None` is uniform. Profiles with the same number
    /// of points blend point by point; others blend their widths at every point of either, so any
    /// two profiles tween.
    pub fn lerp(
        a: Option<&WidthProfile>,
        b: Option<&WidthProfile>,
        t: f32,
    ) -> Option<WidthProfile> {
        let l = |x: f32, y: f32| x + (y - x) * t;
        match (a, b) {
            (None, None) => None,
            (Some(x), Some(y)) if x.points.len() == y.points.len() => WidthProfile::new(
                x.points
                    .iter()
                    .zip(y.points.iter())
                    .map(|(p, q)| {
                        WidthPoint::new(l(p.t, q.t), l(p.left, q.left), l(p.right, q.right))
                    })
                    .collect(),
            ),
            _ => {
                let at = |p: Option<&WidthProfile>, s: f32| p.map_or((1.0, 1.0), |p| p.at(s));
                let mut ts: Vec<f32> = a
                    .into_iter()
                    .chain(b)
                    .flat_map(|p| p.points.iter().map(|q| q.t))
                    .collect();
                ts.sort_by(f32::total_cmp);
                ts.dedup_by(|x, y| (*x - *y).abs() < MERGE);
                WidthProfile::new(
                    ts.into_iter()
                        .map(|s| {
                            let ((al, ar), (bl, br)) = (at(a, s), at(b, s));
                            WidthPoint::new(s, l(al, bl), l(ar, br))
                        })
                        .collect(),
                )
            }
        }
    }

    /// The built-in profile this one is, if it is one.
    pub fn preset(&self) -> Option<ProfilePreset> {
        ProfilePreset::ALL
            .into_iter()
            .find(|p| p.profile().as_ref() == Some(self))
    }
}

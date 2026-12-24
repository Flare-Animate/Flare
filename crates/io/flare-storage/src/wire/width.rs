//! The stored form of a stroke's width points: `[position, left, right]` for each point. A shape
//! with a uniform stroke has none, and files written before variable widths existed have none, so
//! both read as uniform.

use flare_document::{MAX_WIDTH_POINTS, WidthPoint, WidthProfile};

use crate::StorageError;

pub(super) fn wire_width(profile: &WidthProfile) -> Vec<[f32; 3]> {
    profile
        .points()
        .iter()
        .map(|p| [p.t, p.left, p.right])
        .collect()
}

/// The profile stored points make. Too many points, or a value that is not a number, is corrupt;
/// a profile that is uniform after all reads as no profile.
pub(crate) fn build_width(points: Vec<[f32; 3]>) -> Result<Option<WidthProfile>, StorageError> {
    if points.len() > MAX_WIDTH_POINTS {
        return Err(StorageError::Corrupt("too many width points".into()));
    }
    if points.iter().flatten().any(|v| !v.is_finite()) {
        return Err(StorageError::Corrupt("non-finite width point".into()));
    }
    Ok(WidthProfile::new(
        points
            .into_iter()
            .map(|[t, left, right]| WidthPoint::new(t, left, right))
            .collect(),
    ))
}

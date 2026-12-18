//! The steadying and the ruler a brush request asks for, as the command line and the MCP server
//! name them: a mode and a string length, and a ruler by name with its points, angle and
//! roundness. Both surfaces read them here, so they accept and refuse the same things.

use flare_input::{MAX_STRING_LENGTH, SteadyMode};
use glamx::DVec2;

use super::RequestError;
use crate::guide::{Guide, GuideKind, MAX_VANISHING_POINTS, MIN_RATIO};

/// The string's length when none is given, in stage units: the desktop's at 100% zoom.
pub const DEFAULT_STRING_LENGTH: f64 = 40.0;

/// How a request steadies the hand; all `None` is the moving average of the brush's level.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HandRequest {
    /// `off`, `average`, `catch-up` or `string`. A stroke handed over whole has no pauses, so
    /// `catch-up` draws as `average`.
    pub steady: Option<String>,
    /// The string's length in stage units, 1 to [`MAX_STRING_LENGTH`].
    pub string_length: Option<f64>,
    pub guide: Option<GuideRequest>,
}

/// A ruler as a request names it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuideRequest {
    /// `off`, `parallel`, `perspective` or `ellipse`.
    pub kind: String,
    /// A perspective's vanishing points (1 to 3), or the ellipses' centre (1); parallel lines
    /// take none.
    pub points: Vec<(f64, f64)>,
    /// Degrees, up positive: the lines' angle, or how far the ellipses are turned.
    pub angle: Option<f64>,
    /// The ellipses' short axis over their long one, [`MIN_RATIO`] to 1; 1 is circles.
    pub ratio: Option<f64>,
}

impl HandRequest {
    /// The mode and the string length in stage units.
    pub(super) fn steady(&self) -> Result<(SteadyMode, f64), RequestError> {
        let mode = match self.steady.as_deref() {
            None => SteadyMode::Average,
            Some(name) => SteadyMode::from_key(name)
                .ok_or_else(|| RequestError::UnknownSteady(name.to_owned()))?,
        };
        let length = self.string_length.unwrap_or(DEFAULT_STRING_LENGTH);
        if !(1.0..=MAX_STRING_LENGTH).contains(&length) {
            return Err(RequestError::OutOfRange {
                setting: "string length",
                range: format!("1 to {MAX_STRING_LENGTH}"),
            });
        }
        Ok((mode, length))
    }

    pub(super) fn guide(&self) -> Result<Guide, RequestError> {
        let Some(request) = &self.guide else {
            return Ok(Guide::default());
        };
        let kind = GuideKind::from_key(&request.kind)
            .ok_or_else(|| RequestError::UnknownGuide(request.kind.clone()))?;
        let mut guide = Guide {
            kind,
            ..Guide::default()
        };
        let wanted = match kind {
            GuideKind::Off | GuideKind::Parallel => 0..=0,
            GuideKind::Perspective => 1..=MAX_VANISHING_POINTS,
            GuideKind::Ellipse => 1..=1,
        };
        if !wanted.contains(&request.points.len()) {
            return Err(RequestError::GuidePoints(format!(
                "the {} ruler takes {} to {} points, not {}",
                kind.key(),
                wanted.start(),
                wanted.end(),
                request.points.len()
            )));
        }
        for (i, &(x, y)) in request.points.iter().enumerate() {
            let at = DVec2::new(x, y);
            if !at.is_finite() || at.abs().max_element() > 1.0e6 {
                return Err(RequestError::GuidePoints(format!(
                    "ruler point {i} must be finite numbers within a million units"
                )));
            }
            guide.points[i] = at;
        }
        guide.vanishing = request.points.len().max(1);
        if let Some(angle) = request.angle {
            if !(-360.0..=360.0).contains(&angle) {
                return Err(RequestError::OutOfRange {
                    setting: "ruler angle",
                    range: "-360 to 360".to_owned(),
                });
            }
            guide.angle = angle;
        }
        if let Some(ratio) = request.ratio {
            if !(MIN_RATIO..=1.0).contains(&ratio) {
                return Err(RequestError::OutOfRange {
                    setting: "ruler ratio",
                    range: format!("{MIN_RATIO} to 1"),
                });
            }
            guide.ratio = ratio;
        }
        Ok(guide)
    }
}

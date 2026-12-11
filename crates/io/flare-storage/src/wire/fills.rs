//! The stored form of a shape's fills beyond a solid colour: gradients with their stops and
//! spread, and a picture from the library. Older files have neither and read as before.

use serde::{Deserialize, Serialize};

/// A gradient. `start` and `end` are the colours of its first and last stop, so a reader that
/// knows only two-colour linear gradients still reads one. The other fields are absent for a
/// two-colour linear pad gradient, as files written before they existed have it.
#[derive(Serialize, Deserialize)]
pub(super) struct GradientWire {
    pub(super) from: [f64; 2],
    pub(super) to: [f64; 2],
    pub(super) start: [u8; 4],
    pub(super) end: [u8; 4],
    /// `radial` for a radial gradient; absent for a linear one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) kind: Option<String>,
    /// `reflect` or `repeat`; absent for pad.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) spread: Option<String>,
    /// Every stop in order. Absent in files written before stops existed, where `start` and `end`
    /// are the two stops.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) stops: Vec<StopWire>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct StopWire {
    pub(super) offset: f64,
    pub(super) rgba: [u8; 4],
}

/// A shape filled with a picture from the library.
#[derive(Serialize, Deserialize)]
pub(super) struct BitmapFillWire {
    pub(super) bitmap: String,
    pub(super) matrix: [f64; 6],
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) tiled: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) smooth: bool,
}

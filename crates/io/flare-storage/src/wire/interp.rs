//! A keyframe's tween easing to and from its stored form: its flare-tween interpolation, and an
//! ease per part of a classic tween.

use serde::{Deserialize, Serialize};

use crate::StorageError;

/// A keyframe's flare-tween interpolation. Absent in files written before it existed, which load
/// with their plain `ease`.
#[derive(Serialize, Deserialize)]
pub(super) struct InterpWire {
    pub(super) interpolation: String,
    pub(super) easing: String,
    pub(super) handle_kind: String,
    pub(super) handles: [f64; 4],
    pub(super) params: [f64; 3],
}

impl InterpWire {
    pub(super) fn from_interp(i: &flare_document::SpanInterp) -> Self {
        let p = i.params();
        Self {
            interpolation: i.interpolation().name().into(),
            easing: i.easing().name().into(),
            handle_kind: i.handle_kind().name().into(),
            handles: i.handles(),
            params: [p.back_overshoot, p.elastic_amplitude, p.elastic_period],
        }
    }

    pub(super) fn build(&self) -> Result<flare_document::SpanInterp, StorageError> {
        let bad = |what: &str| StorageError::Corrupt(format!("unknown {what} in a tween"));
        let params = flare_tween::Params {
            back_overshoot: self.params[0],
            elastic_amplitude: self.params[1],
            elastic_period: self.params[2],
        };
        flare_document::SpanInterp::new(
            flare_tween::Interpolation::parse(&self.interpolation).ok_or_else(|| bad("family"))?,
            flare_tween::Easing::parse(&self.easing).ok_or_else(|| bad("easing"))?,
            flare_tween::HandleKind::parse(&self.handle_kind).ok_or_else(|| bad("handle kind"))?,
            self.handles,
            params,
        )
        .map_err(|e| StorageError::Corrupt(e.to_string()))
    }
}

/// An ease per part of a classic tween (position, rotation, scale, color); a part left out
/// follows the keyframe's own.
#[derive(Serialize, Deserialize)]
pub(super) struct EasesWire {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    position: Option<InterpWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rotation: Option<InterpWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scale: Option<InterpWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<InterpWire>,
}

impl EasesWire {
    pub(super) fn of(eases: &flare_document::PropertyEases) -> Self {
        let wire = |i: Option<flare_document::SpanInterp>| i.as_ref().map(InterpWire::from_interp);
        Self {
            position: wire(eases.position),
            rotation: wire(eases.rotation),
            scale: wire(eases.scale),
            color: wire(eases.color),
        }
    }

    pub(super) fn build(&self) -> Result<flare_document::PropertyEases, StorageError> {
        let ease = |w: &Option<InterpWire>| w.as_ref().map(InterpWire::build).transpose();
        Ok(flare_document::PropertyEases {
            position: ease(&self.position)?,
            rotation: ease(&self.rotation)?,
            scale: ease(&self.scale)?,
            color: ease(&self.color)?,
        })
    }
}

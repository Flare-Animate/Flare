//! AniCraft's Asset Warp (ADR 0079) and the reading of a shape's path, as Flare's warp: the
//! pins and the outline as drawn, each moved by the element's transform.

use flare_core::DocumentPoint;
use flare_document::{MAX_WARP_GRID, MAX_WARP_PINS, MIN_WARP_GRID, Warp, WarpPin};
use glamx::{DAffine2, DVec2};

use super::convert::Converter;
use super::path::{self, Cmd};
use super::wire::{self, PathRef};
use crate::xfl::Severity;

impl Converter<'_> {
    /// A path of the file's table, or written in place, with its fingerprint.
    pub(super) fn read_path(&mut self, path: &PathRef, location: &str) -> Option<path::Parsed> {
        match path {
            PathRef::Table(i) => match self.paths.get(*i as usize) {
                Some(Some(parsed)) => Some(parsed.clone()),
                _ => {
                    self.note(
                        Severity::Unsupported,
                        location,
                        format!("path {i} is not readable"),
                    );
                    None
                }
            },
            PathRef::Inline(data) => match path::parse_with_fingerprint(data) {
                Ok(parsed) => Some(parsed),
                Err(e) => {
                    self.note(Severity::Unsupported, location, e);
                    None
                }
            },
        }
    }

    /// A shape's warp, as Flare's: the outline as drawn (moved by the transform) and the pins,
    /// each `rest` and `at` moved by the transform too. A warp whose outline was edited since is
    /// stale, as AniCraft ignores it, and is dropped with a note; so is one Flare cannot hold.
    pub(super) fn warp(
        &mut self,
        wire: &wire::WarpWire,
        shown: u64,
        xf: DAffine2,
        location: &str,
    ) -> Option<(Vec<Cmd>, Warp)> {
        if wire.shown != shown {
            self.note(
                Severity::Warning,
                location,
                "a warp whose outline was edited since is dropped; the shape keeps its outline",
            );
            return None;
        }
        if wire.pins.len() > MAX_WARP_PINS {
            self.note(
                Severity::Unsupported,
                location,
                format!(
                    "a warp with {} pins is dropped; the shape keeps its outline (Flare holds {MAX_WARP_PINS})",
                    wire.pins.len()
                ),
            );
            return None;
        }
        let (mut rest, _) = self.read_path(&wire.rest, location)?;
        path::transform(&mut rest, xf.to_cols_array());
        let point = |p: &wire::PointWire| {
            let q = xf.transform_point2(DVec2::new(p.x, p.y));
            DocumentPoint::new(q.x, q.y).ok()
        };
        let mut pins = Vec::with_capacity(wire.pins.len());
        for pin in &wire.pins {
            match (point(&pin.rest), point(&pin.at)) {
                (Some(rest), Some(at)) => pins.push(WarpPin::placed(rest).moved_to(at)),
                _ => {
                    self.note(
                        Severity::Unsupported,
                        location,
                        "a warp pin is not a finite point; the shape keeps its outline",
                    );
                    return None;
                }
            }
        }
        let grid = wire
            .resolution
            .clamp(u32::from(MIN_WARP_GRID), u32::from(MAX_WARP_GRID)) as u8;
        if u32::from(grid) != wire.resolution {
            self.note(
                Severity::Info,
                location,
                format!(
                    "a warp's mesh of {} cells is set to {grid}, Flare's limit",
                    wire.resolution
                ),
            );
        }
        self.note(
            Severity::Info,
            location,
            "a warped shape is bent by Flare's per-point deformation of its pins, not AniCraft's mesh: \
             the pins land exactly, the outline between them can differ slightly",
        );
        let warp = Warp::new(pins, grid).ok()?;
        Some((rest, warp))
    }
}

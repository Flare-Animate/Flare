//! The outlines the Rectangle and Oval Primitives draw, centred on the origin. Ported from
//! AniCraft's `Path::corner_rect`, `Path::oval_part` and `Path::ellipse8` (MIT OR Apache-2.0,
//! Copyright (c) 2026 ArtCraft Team and the AniCraft contributors): the same segments in the same
//! order, so a primitive saved by AniCraft is found again by [`super::fit`] when it is imported.

use flare_core::DocumentPoint;
use glamx::DVec2;

use crate::shape::PathSegment;

/// Control-arm length for a quarter of a circle, as AniCraft writes it (a rounded corner).
const KAPPA: f64 = 0.552_284_8;
/// Control-arm length for a 45 degree arc: `4/3 * tan(pi/16)`.
const K45: f64 = 0.265_216_5;

/// Segments built with points in document units, converted once at the end.
#[derive(Default)]
struct Builder {
    segments: Vec<Seg>,
}

#[derive(Clone, Copy)]
enum Seg {
    Move(DVec2),
    Line(DVec2),
    Cubic(DVec2, DVec2, DVec2),
    Close,
}

impl Builder {
    fn move_to(&mut self, p: DVec2) {
        self.segments.push(Seg::Move(p));
    }
    fn line_to(&mut self, p: DVec2) {
        self.segments.push(Seg::Line(p));
    }
    fn cubic_to(&mut self, a: DVec2, b: DVec2, p: DVec2) {
        self.segments.push(Seg::Cubic(a, b, p));
    }
    fn close(&mut self) {
        self.segments.push(Seg::Close);
    }

    /// The segments as document path segments, or `None` when a point is not finite.
    fn finish(self) -> Option<Vec<PathSegment>> {
        let point = |p: DVec2| DocumentPoint::new(p.x, p.y).ok();
        self.segments
            .into_iter()
            .map(|seg| {
                Some(match seg {
                    Seg::Move(p) => PathSegment::MoveTo(point(p)?),
                    Seg::Line(p) => PathSegment::LineTo(point(p)?),
                    Seg::Cubic(a, b, p) => PathSegment::CubicTo(point(a)?, point(b)?, point(p)?),
                    Seg::Close => PathSegment::Close,
                })
            })
            .collect()
    }
}

/// The rectangle of size `w` by `h` centred on the origin, each corner rounded by its radius
/// (clockwise from the top-left; negative turns the corner inwards). Each radius is held to half
/// the shorter side.
pub(super) fn corner_rect(w: f64, h: f64, radii: [f64; 4]) -> Option<Vec<PathSegment>> {
    let (x, y) = (-w * 0.5, -h * 0.5);
    let (x1, y1) = (x + w, y + h);
    let most = ((x1 - x).min(y1 - y) * 0.5).max(0.0);
    let (right, down, left, up) = (DVec2::X, DVec2::Y, -DVec2::X, -DVec2::Y);
    // Each corner, the way its edge arrives and the way the next one leaves.
    let corners = [
        (DVec2::new(x1, y), right, down, radii[1]),
        (DVec2::new(x1, y1), down, left, radii[2]),
        (DVec2::new(x, y1), left, up, radii[3]),
        (DVec2::new(x, y), up, right, radii[0]),
    ];
    let held = |r: f64| {
        if r.is_finite() {
            r.clamp(-most, most)
        } else {
            0.0
        }
    };
    let mut b = Builder::default();
    let start = DVec2::new(x, y) + right * held(radii[0]).abs();
    b.move_to(start);
    let mut cur = start;
    for (at, arrive, leave, r) in corners {
        let r = held(r);
        let a = r.abs();
        let (from, to) = (at - arrive * a, at + leave * a);
        // The last edge back to a square first corner is the one `close` draws.
        if from.distance(cur) > 1e-6 && (a > 1e-6 || from.distance(start) > 1e-6) {
            b.line_to(from);
        }
        if a > 1e-6 {
            let k = a * KAPPA;
            // Outwards the arc leaves along its edge; inwards it turns round the corner itself.
            let (c1, c2) = if r > 0.0 {
                (from + arrive * k, to - leave * k)
            } else {
                (from + leave * k, to - arrive * k)
            };
            b.cubic_to(c1, c2, to);
        }
        cur = to;
    }
    b.close();
    b.finish()
}

/// The whole oval of radii `rx` and `ry` centred on the origin, as eight cubic arcs.
fn ellipse8(b: &mut Builder, rx: f64, ry: f64) {
    const STEP: f64 = std::f64::consts::FRAC_PI_4;
    b.move_to(DVec2::new(rx, 0.0));
    for i in 0..8 {
        let (s0, c0) = (f64::from(i) * STEP).sin_cos();
        let (s1, c1) = (f64::from(i + 1) * STEP).sin_cos();
        let end = if i == 7 {
            DVec2::new(rx, 0.0)
        } else {
            DVec2::new(rx * c1, ry * s1)
        };
        b.cubic_to(
            DVec2::new(rx * (c0 - K45 * s0), ry * (s0 + K45 * c0)),
            DVec2::new(rx * (c1 + K45 * s1), ry * (s1 - K45 * c1)),
            end,
        );
    }
    b.close();
}

/// An arc of `sweep` degrees (either way round) from `from` degrees, on the oval scaled by `k`,
/// in pieces of 45 degrees at most.
fn arc(b: &mut Builder, rx: f64, ry: f64, from: f64, sweep: f64, k: f64) {
    let at = |deg: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        DVec2::new(rx * k * c, ry * k * s)
    };
    let n = ((sweep.abs() / 45.0) - 1e-4).ceil().clamp(1.0, 8.0) as u32;
    let step = (sweep / f64::from(n)).to_radians();
    let arm = 4.0 / 3.0 * (step / 4.0).tan();
    for i in 0..n {
        let a0 = from.to_radians() + step * f64::from(i);
        let a1 = from.to_radians() + step * f64::from(i + 1);
        let ((s0, c0), (s1, c1)) = (a0.sin_cos(), a1.sin_cos());
        let end = if i + 1 == n {
            at(from + sweep)
        } else {
            DVec2::new(rx * k * c1, ry * k * s1)
        };
        b.cubic_to(
            DVec2::new(rx * k * (c0 - arm * s0), ry * k * (s0 + arm * c0)),
            DVec2::new(rx * k * (c1 + arm * s1), ry * k * (s1 - arm * c1)),
            end,
        );
    }
}

/// The part of the oval of radii `rx` by `ry` centred on the origin from `start` to `end` degrees
/// (clockwise on the screen from three o'clock; equal angles are the whole oval), with a hole of
/// `inner` (a share of the radius, 0 to 0.99). `closed` joins a part's ends through the centre (or
/// along the hole); otherwise the part is an open arc.
pub(super) fn oval_part(
    rx: f64,
    ry: f64,
    start: f64,
    end: f64,
    inner: f64,
    closed: bool,
) -> Option<Vec<PathSegment>> {
    let ok = |v: f64| if v.is_finite() { v } else { 0.0 };
    let (start, end) = (ok(start).rem_euclid(360.0), ok(end).rem_euclid(360.0));
    let inner = ok(inner).clamp(0.0, 0.99);
    let sweep = (end - start).rem_euclid(360.0);
    let whole = !(1e-3..=360.0 - 1e-3).contains(&sweep);
    let at = |deg: f64, k: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        DVec2::new(rx * k * c, ry * k * s)
    };
    let mut b = Builder::default();
    if whole {
        ellipse8(&mut b, rx, ry);
        if inner > 0.0 {
            // The hole runs the other way, so it is a hole under either fill rule.
            b.move_to(at(0.0, inner));
            arc(&mut b, rx, ry, 0.0, -360.0, inner);
            b.close();
        }
        return b.finish();
    }
    b.move_to(at(start, 1.0));
    arc(&mut b, rx, ry, start, sweep, 1.0);
    match (closed, inner > 0.0) {
        (true, true) => {
            b.line_to(at(start + sweep, inner));
            arc(&mut b, rx, ry, start + sweep, -sweep, inner);
            b.close();
        }
        (true, false) => {
            b.line_to(DVec2::ZERO);
            b.close();
        }
        (false, true) => {
            b.move_to(at(start, inner));
            arc(&mut b, rx, ry, start, sweep, inner);
        }
        (false, false) => {}
    }
    b.finish()
}

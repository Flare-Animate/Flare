//! The inside of a tight bend folds to a crease, as a bent strip of paper does: where the curve
//! turns tighter than a point is deep, the line that point lies on crosses itself, and what lies
//! past the crossing is pressed into it. The crossing is found on the inside line at the point's
//! depth, a little way along the curve either side of it.

use glamx::DVec2;

use super::Prepared;

/// How many steps the inside line is followed each way from a point.
const STEPS: usize = 40;
/// How far each way, in units of the point's depth.
const REACH: f64 = 10.0;

impl Prepared {
    /// The posed curve's point and its left normal `shift` along the curve (by length) from
    /// `along` on piece `k`, carrying on into the pieces next to it.
    fn posed_shifted(&self, k: usize, along: f64, shift: f64) -> (DVec2, DVec2) {
        let (mut k, mut run) = (k, along * self.pieces[k].length() + shift);
        while run < 0.0 && k > 0 {
            k -= 1;
            run += self.pieces[k].length();
        }
        while k + 1 < self.pieces.len() && run > self.pieces[k].length() {
            run -= self.pieces[k].length();
            k += 1;
        }
        let length = self.pieces[k].length();
        let along = if length > 1e-12 { run / length } else { 0.0 };
        let (at, tangent, _) = self.on_posed(k, along);
        (at, DVec2::new(-tangent.y, tangent.x))
    }

    /// Whether the curve turns toward `side` tighter than `side` is deep anywhere near `along`
    /// piece `k`: only then can the inside line at that depth cross itself there.
    pub(super) fn turns_past(&self, k: usize, along: f64, side: f64) -> bool {
        if side == 0.0 {
            return false;
        }
        let reach = REACH * side.abs();
        let here = along * self.pieces[k].length();
        // Each piece's span of length relative to `here`, from piece `k`'s start.
        let mut start = -self.pieces[..k]
            .iter()
            .map(super::Piece::length)
            .sum::<f64>();
        self.pieces.iter().any(|piece| {
            let (from, to) = (start - here, start - here + piece.length());
            start += piece.length();
            to >= -reach
                && from <= reach
                && piece
                    .bends
                    .iter()
                    .any(|bend| bend * side * side.abs() >= 1.0)
        })
    }

    /// Where a point `side` from the line, `along` piece `k`, is pressed to when the inside line
    /// at its depth loops round it: the loop's crossing. `None` when it does not loop there.
    pub(super) fn fold(&self, k: usize, along: f64, side: f64) -> Option<DVec2> {
        let reach = REACH * side.abs();
        let line: Vec<DVec2> = (0..=2 * STEPS)
            .map(|i| {
                let shift = reach * (i as f64 / STEPS as f64 - 1.0);
                let (at, normal) = self.posed_shifted(k, along, shift);
                at + normal * side
            })
            .collect();
        // A segment before the point against one after it; the widest crossing is the loop the
        // point is in.
        let mut found: Option<(usize, DVec2)> = None;
        for before in 0..STEPS {
            for after in STEPS..2 * STEPS {
                let span = after - before;
                // The two segments at the point meet there, which is no crossing.
                if span == 1 || found.is_some_and(|(widest, _)| widest >= span) {
                    continue;
                }
                if let Some(x) = crossing(
                    (line[before], line[before + 1]),
                    (line[after], line[after + 1]),
                ) {
                    found = Some((span, x));
                }
            }
        }
        found.map(|(_, x)| x)
    }
}

/// Where two segments cross, if they do.
fn crossing((a, b): (DVec2, DVec2), (c, d): (DVec2, DVec2)) -> Option<DVec2> {
    let (r, s) = (b - a, d - c);
    let denominator = r.perp_dot(s);
    if denominator.abs() < 1e-12 {
        return None;
    }
    let t = (c - a).perp_dot(s) / denominator;
    let u = (c - a).perp_dot(r) / denominator;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then(|| a + r * t)
}

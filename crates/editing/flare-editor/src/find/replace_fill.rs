//! Recolouring a shape's fills for a Replace of colours: the solid fill or the gradient stops that
//! match a colour, and nothing else. Kept apart from the planner so each file stays readable.

use flare_document::{Gradient, GradientStop, Shape};

use super::query::{rgb8, with_rgb};

/// `shape` with every fill colour matching `from` changed to `to`, keeping each place's alpha;
/// `None` when it no longer has a matching fill.
pub(super) fn recolour_fill(
    shape: &Shape,
    from: [u8; 3],
    to: [u8; 3],
) -> Result<Option<Shape>, ()> {
    if let Some(gradient) = shape.gradient() {
        let mut matched = false;
        let mut stops = Vec::with_capacity(gradient.stops().len());
        for stop in gradient.stops() {
            let color = if rgb8(stop.color()) == from {
                matched = true;
                with_rgb(stop.color(), to)
            } else {
                stop.color()
            };
            stops.push(GradientStop::new(stop.offset(), color).map_err(|_| ())?);
        }
        if !matched {
            return Ok(None);
        }
        let rebuilt = Gradient::new(
            gradient.kind(),
            gradient.from(),
            gradient.to(),
            gradient.spread(),
            &stops,
        )
        .map_err(|_| ())?;
        return Ok(Some(shape.clone().with_gradient(rebuilt)));
    }
    if shape.bitmap_fill().is_some() {
        return Ok(None);
    }
    if rgb8(shape.fill()) == from {
        Ok(Some(shape.clone().with_fill(with_rgb(shape.fill(), to))))
    } else {
        Ok(None)
    }
}

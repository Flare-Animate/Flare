//! The fill a drawing tool gives its shape when it is not a colour: a gradient at an angle, or a
//! picture from the library. The same `flare_tools::paint::painted_shape` the command line uses.

use flare_core::{BitmapId, Transform2D};
use flare_document::{Document, Shape, Spread};
use flare_tools::paint::{FillSpec, painted_shape, parse_stop};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::ops::parse_id;

/// A drawing tool's fill when it is a gradient or a library picture.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct DrawFill {
    /// Fill with a gradient laid across the shape at this angle in degrees (0 left to right, 90
    /// top to bottom). Needs two or more `stops`.
    pub fill_gradient: Option<f64>,
    /// With fill_gradient: how far it runs, as a percent of corner to corner along the angle (1
    /// to 400); defaults to 100, which reaches the bounds.
    pub gradient_length: Option<f64>,
    /// With fill_gradient: colour stops, each "OFFSET:#RRGGBB" or "OFFSET:#RRGGBBAA".
    pub stops: Option<Vec<String>>,
    /// Fill with a library picture, by its bitmap id, in place of the colour.
    pub fill_picture: Option<String>,
    /// With fill_picture: repeat the picture across the shape.
    pub tiled: Option<bool>,
    /// With fill_picture: sample the picture smoothly when it is scaled.
    pub smooth: Option<bool>,
}

impl DrawFill {
    /// The fill asked for, or `None` when the colour stands. Refuses a fill given with its
    /// options but not its kind, and a stop that does not parse.
    pub fn spec(&self) -> Result<Option<FillSpec>, String> {
        if let Some(degrees) = self.fill_gradient {
            let stops = self
                .stops
                .iter()
                .flatten()
                .map(|text| parse_stop(text))
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(Some(FillSpec::AngledGradient {
                degrees,
                length_percent: self.gradient_length.unwrap_or(100.0),
                spread: Spread::Pad,
                stops,
            }));
        }
        if self.stops.is_some() || self.gradient_length.is_some() {
            return Err("stops and gradient_length need fill_gradient".to_owned());
        }
        let Some(text) = self.fill_picture.as_deref() else {
            if self.tiled.is_some() || self.smooth.is_some() {
                return Err("tiled and smooth need fill_picture".to_owned());
            }
            return Ok(None);
        };
        Ok(Some(FillSpec::Bitmap {
            bitmap: BitmapId::from_uuid(parse_id(text, "fill_picture")?),
            transform: Transform2D::IDENTITY,
            tiled: self.tiled.unwrap_or(false),
            smooth: self.smooth.unwrap_or(false),
        }))
    }

    /// `shape` with the fill asked for, checked against `document`.
    pub fn apply(&self, document: &Document, shape: Shape) -> Result<Shape, String> {
        match self.spec()? {
            None => Ok(shape),
            Some(spec) => painted_shape(document, &shape, &spec).map_err(|e| e.to_string()),
        }
    }
}

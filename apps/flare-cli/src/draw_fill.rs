//! The fill a drawing command gives the shape it draws: a gradient laid at an angle across it, or
//! a picture from the library, as `flare fill` paints a shape already drawn. The change is
//! `flare_tools::paint::painted_shape`, the function the MCP server calls too.

use anyhow::{Result, anyhow};
use clap::Args;
use flare_core::{BitmapId, Transform2D};
use flare_document::{Document, GradientStop, Shape, Spread};
use flare_tools::paint::{FillSpec, painted_shape, parse_stop};
use uuid::Uuid;

/// A drawing command's fill when it is not a colour: `--fill-gradient` or `--fill-picture`.
#[derive(Args, Default)]
pub struct DrawFill {
    /// Fill with a gradient laid across the shape at this angle in degrees (0 left to right, 90
    /// top to bottom). Needs at least two `--stop`s.
    #[arg(long, allow_hyphen_values = true, conflicts_with = "fill_picture")]
    pub fill_gradient: Option<f64>,
    /// With --fill-gradient: how far it runs, as a percent of corner to corner along the angle
    /// (1 to 400); 100 reaches the bounds.
    #[arg(long, default_value_t = 100.0, requires = "fill_gradient")]
    pub gradient_length: f64,
    /// With --fill-gradient: one colour stop, OFFSET:#RRGGBB or OFFSET:#RRGGBBAA; repeat it.
    #[arg(long = "stop", value_parser = parse_stop, requires = "fill_gradient")]
    pub stops: Vec<GradientStop>,
    /// Fill with a library picture, by its bitmap id, in place of the colour.
    #[arg(long, conflicts_with = "fill_gradient")]
    pub fill_picture: Option<Uuid>,
    /// With --fill-picture: repeat the picture across the shape.
    #[arg(long, requires = "fill_picture")]
    pub tiled: bool,
    /// With --fill-picture: sample the picture smoothly when it is scaled.
    #[arg(long, requires = "fill_picture")]
    pub smooth: bool,
}

impl DrawFill {
    /// The fill asked for, or `None` when the colour stands.
    pub fn spec(&self) -> Option<FillSpec> {
        if let Some(degrees) = self.fill_gradient {
            return Some(FillSpec::AngledGradient {
                degrees,
                length_percent: self.gradient_length,
                spread: Spread::Pad,
                stops: self.stops.clone(),
            });
        }
        self.fill_picture.map(|id| FillSpec::Bitmap {
            bitmap: BitmapId::from_uuid(id),
            transform: Transform2D::IDENTITY,
            tiled: self.tiled,
            smooth: self.smooth,
        })
    }

    /// `shape` with the fill asked for, checked against `document`; refused as the desktop and
    /// the MCP server refuse it.
    pub fn apply(&self, document: &Document, shape: Shape) -> Result<Shape> {
        match self.spec() {
            None => Ok(shape),
            Some(spec) => painted_shape(document, &shape, &spec).map_err(|e| anyhow!("{e}")),
        }
    }
}

//! The wire form of a layer's link to the layer it follows (layer parenting).

use flare_core::{LayerId, Transform2D};
use flare_document::LayerLink;
use glamx::DAffine2;
use serde::{Deserialize, Serialize};

use crate::StorageError;

#[derive(Serialize, Deserialize)]
pub(super) struct LinkWire {
    /// The id of the layer followed.
    layer: String,
    /// The followed instance's matrix when the link was made, column by column.
    bind: [f64; 6],
}

impl LinkWire {
    pub(super) fn of(link: Option<LayerLink>) -> Option<Self> {
        link.map(|link| Self {
            layer: link.layer().as_uuid().to_string(),
            bind: link.bind().as_affine().to_cols_array(),
        })
    }

    pub(super) fn build(self) -> Result<LayerLink, StorageError> {
        let bind = Transform2D::new(DAffine2::from_cols_array(&self.bind))
            .map_err(|_| StorageError::Corrupt("non-finite layer link".into()))?;
        Ok(LayerLink::new(
            LayerId::from_uuid(super::uuid(&self.layer)?),
            bind,
        ))
    }
}

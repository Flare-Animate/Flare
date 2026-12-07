//! Shared foundation for all Flare crates: validated types and common utilities.
//!
//! Keep this crate free of GUI, GPU, database, async and I/O dependencies. Domain
//! logic (document model, commands, rendering) belongs in its own crate.
#![forbid(unsafe_code)]

pub mod arithmetic;
pub mod color;
pub mod convolve;
pub mod curves;
pub mod experimental;
pub mod fx_params;
pub mod geometry;
pub mod id;
pub mod image_ops;
pub mod resample;
pub mod shader;
pub mod swatches;
pub mod tantialias;
pub mod time;

pub use color::Rgba8;
pub use geometry::{DocumentPoint, NonFiniteCoordinate, Transform2D};
pub use id::{BitmapId, DocumentId, InstanceId, LayerId, SceneId, ShapeId, SoundId, SymbolId};
pub use shader::{MAX_SHADER_NODES, ShaderGraph, ShaderGraphError, ShaderInput, ShaderNode};
pub use time::{FrameRate, RateError};

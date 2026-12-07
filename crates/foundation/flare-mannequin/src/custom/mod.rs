//! A model of the person's own to stand in for the built-in body: a triangle mesh read from a
//! glTF, GLB or OBJ file, fitted to the figure (one unit tall on the floor, as the built-in body
//! is), and bound to the skeleton by the nearest bone, so the posed mannequin wears it as a skin.
//! It is a reference to draw from, as the built-in body is.
//!
//! Everything read is untrusted: the file's size, and the counts of vertices and triangles, are
//! bounded before anything is allocated for them, every number must be finite, and every index
//! must name a vertex. Only a model's triangles are kept: no materials, textures, animations or
//! files beside the one given. The model is kept as a small binary form ([`CustomModel::to_bytes`])
//! so a project can hold it.

mod gltf;
mod obj;
mod skinning;

use thiserror::Error;

use crate::math::Vec3;

pub(crate) use skinning::mesh_for;

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests;

/// The largest model file read, in bytes.
pub const MAX_MODEL_FILE_BYTES: usize = 8 * 1024 * 1024;
/// The most vertices a model keeps.
pub const MAX_VERTICES: usize = 100_000;
/// The most triangles a model keeps.
pub const MAX_TRIANGLES: usize = 100_000;
/// The longest model name, in characters.
pub const MAX_NAME_CHARS: usize = 128;
/// The magic and version a stored model starts with.
const MAGIC: &[u8; 5] = b"FLMD\x01";
/// The size of a stored model with the most vertices and triangles it may hold.
pub const MAX_STORED_BYTES: usize = MAGIC.len() + 8 + MAX_VERTICES * 12 + MAX_TRIANGLES * 12;

/// Why a model could not be read or kept.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ModelError {
    #[error("a model file is limited to {MAX_MODEL_FILE_BYTES} bytes")]
    TooLarge,
    #[error("the model has more than {MAX_VERTICES} vertices or {MAX_TRIANGLES} triangles")]
    TooManyPoints,
    #[error("the model has no triangles")]
    Empty,
    #[error("the model has no height to fit to the figure")]
    Flat,
    #[error("the model cannot be read: {0}")]
    Format(String),
    #[error("a model's name must be 1 to {MAX_NAME_CHARS} characters")]
    Name,
    #[error("the model uses {0}, which is not read; a model is one file of triangles")]
    Unsupported(String),
}

/// A triangle mesh fitted to the figure: one unit tall with its feet on the floor (y = 0),
/// centered on the figure's vertical, the front toward +z and the figure's left toward +x.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomModel {
    positions: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
}

impl CustomModel {
    /// Fits `triangles` of `positions` (any scale or place, y up) to the figure. A mesh whose
    /// triangles face inward is turned inside out, judged by its volume.
    pub(crate) fn fitted(
        positions: Vec<[f64; 3]>,
        triangles: Vec<[u32; 3]>,
    ) -> Result<Self, ModelError> {
        if positions.len() > MAX_VERTICES || triangles.len() > MAX_TRIANGLES {
            return Err(ModelError::TooManyPoints);
        }
        if triangles.is_empty() {
            return Err(ModelError::Empty);
        }
        let count = positions.len();
        let bad = |k: &u32| usize::try_from(*k).map_or(true, |k| k >= count);
        if triangles.iter().flatten().any(bad) {
            return Err(ModelError::Format(
                "a triangle names a vertex that is not there".to_owned(),
            ));
        }
        if positions.iter().flatten().any(|c| !c.is_finite()) {
            return Err(ModelError::Format(
                "a coordinate is not a number".to_owned(),
            ));
        }
        let (mut low, mut high) = ([f64::MAX; 3], [f64::MIN; 3]);
        for p in &positions {
            for k in 0..3 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        let height = high[1] - low[1];
        if !(height.is_finite() && height > 1e-12) {
            return Err(ModelError::Flat);
        }
        let scale = 1.0 / height;
        let (cx, cz) = ((low[0] + high[0]) / 2.0, (low[2] + high[2]) / 2.0);
        let fitted: Vec<[f32; 3]> = positions
            .iter()
            .map(|p| {
                [
                    ((p[0] - cx) * scale) as f32,
                    ((p[1] - low[1]) * scale) as f32,
                    ((p[2] - cz) * scale) as f32,
                ]
            })
            .collect();
        let mut triangles = triangles;
        if signed_volume(&fitted, &triangles) < 0.0 {
            for t in &mut triangles {
                t.swap(1, 2);
            }
        }
        if fitted.iter().flatten().any(|c| !c.is_finite()) {
            return Err(ModelError::Format(
                "the model is too large to fit".to_owned(),
            ));
        }
        Ok(Self {
            positions: fitted,
            triangles,
        })
    }

    /// A model from a file's bytes, by what the file starts with: a GLB (`glTF`), a glTF's JSON
    /// (`{`) or else a Wavefront OBJ.
    pub fn from_file(bytes: &[u8]) -> Result<Self, ModelError> {
        if bytes.len() > MAX_MODEL_FILE_BYTES {
            return Err(ModelError::TooLarge);
        }
        let trimmed = bytes.trim_ascii_start();
        if bytes.starts_with(b"glTF") {
            gltf::from_glb(bytes)
        } else if trimmed.first() == Some(&b'{') {
            gltf::from_json(trimmed)
        } else {
            obj::from_obj(bytes)
        }
    }

    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// The fitted vertices.
    pub fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }

    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    /// The model in its stored form: a magic and version, the counts, then the vertices and the
    /// triangles' indices, little-endian.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(
            MAGIC.len() + 8 + self.positions.len() * 12 + self.triangles.len() * 12,
        );
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(self.positions.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.triangles.len() as u32).to_le_bytes());
        for c in self.positions.iter().flatten() {
            out.extend_from_slice(&c.to_le_bytes());
        }
        for i in self.triangles.iter().flatten() {
            out.extend_from_slice(&i.to_le_bytes());
        }
        out
    }

    /// A model from its stored form, checked as a file is: sizes, counts, numbers and indices.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ModelError> {
        let format = |why: &str| ModelError::Format(why.to_owned());
        if bytes.len() > MAX_STORED_BYTES {
            return Err(ModelError::TooLarge);
        }
        let rest = bytes
            .strip_prefix(MAGIC)
            .ok_or_else(|| format("not a stored model"))?;
        let (counts, body) = rest
            .split_at_checked(8)
            .ok_or_else(|| format("a stored model is cut short"))?;
        let word = |at: usize| {
            u32::from_le_bytes([counts[at], counts[at + 1], counts[at + 2], counts[at + 3]])
        };
        let (vertices, triangles) = (word(0) as usize, word(4) as usize);
        if vertices > MAX_VERTICES || triangles > MAX_TRIANGLES {
            return Err(ModelError::TooManyPoints);
        }
        if body.len() != vertices * 12 + triangles * 12 {
            return Err(format("a stored model's size does not match its counts"));
        }
        let (points, indices) = body.split_at(vertices * 12);
        let float = |c: &[u8]| f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        let positions: Vec<[f32; 3]> = points
            .as_chunks::<12>()
            .0
            .iter()
            .map(|c| [float(&c[0..4]), float(&c[4..8]), float(&c[8..12])])
            .collect();
        if positions.iter().flatten().any(|c| !c.is_finite()) {
            return Err(format("a coordinate is not a number"));
        }
        let triangles: Vec<[u32; 3]> = indices
            .as_chunks::<12>()
            .0
            .iter()
            .map(|c| {
                let at = |k: usize| u32::from_le_bytes([c[k], c[k + 1], c[k + 2], c[k + 3]]);
                [at(0), at(4), at(8)]
            })
            .collect();
        if triangles.is_empty() {
            return Err(ModelError::Empty);
        }
        if triangles
            .iter()
            .flatten()
            .any(|k| usize::try_from(*k).map_or(true, |k| k >= positions.len()))
        {
            return Err(format("a triangle names a vertex that is not there"));
        }
        Ok(Self {
            positions,
            triangles,
        })
    }

    /// The vertices as figure-space points.
    pub(crate) fn points(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.positions
            .iter()
            .map(|p| Vec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2])))
    }
}

/// Six times the volume the triangles enclose; negative where they face inward.
fn signed_volume(points: &[[f32; 3]], triangles: &[[u32; 3]]) -> f64 {
    let at = |k: u32| {
        let p = points[k as usize];
        [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]
    };
    triangles
        .iter()
        .map(|t| {
            let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
            a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0])
        })
        .sum()
}

/// A name for a stored model: trimmed, 1 to [`MAX_NAME_CHARS`] characters.
pub fn checked_name(name: &str) -> Result<String, ModelError> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err(ModelError::Name);
    }
    Ok(name.to_owned())
}

//! Wavefront OBJ: the vertices (`v`) and the faces (`f`), each face of three or more corners cut
//! into a fan of triangles. Normals, texture coordinates, groups, materials and anything else are
//! left out.

use super::{CustomModel, MAX_TRIANGLES, MAX_VERTICES, ModelError};

fn bad(line: usize, why: &str) -> ModelError {
    ModelError::Format(format!("OBJ line {line}: {why}"))
}

pub(super) fn from_obj(bytes: &[u8]) -> Result<CustomModel, ModelError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| ModelError::Format("an OBJ file is text".to_owned()))?;
    let mut positions: Vec<[f64; 3]> = Vec::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let n = n + 1;
        let mut words = line.split_whitespace();
        match words.next() {
            Some("v") => {
                if positions.len() >= MAX_VERTICES {
                    return Err(ModelError::TooManyPoints);
                }
                let mut at = [0.0; 3];
                for slot in &mut at {
                    *slot = words
                        .next()
                        .and_then(|w| w.parse::<f64>().ok())
                        .filter(|v| v.is_finite())
                        .ok_or_else(|| bad(n, "a vertex needs three numbers"))?;
                }
                positions.push(at);
            }
            Some("f") => {
                let corners = words
                    .map(|w| corner(w, positions.len(), n))
                    .collect::<Result<Vec<u32>, _>>()?;
                if corners.len() < 3 {
                    return Err(bad(n, "a face needs three corners"));
                }
                for k in 1..corners.len() - 1 {
                    if triangles.len() >= MAX_TRIANGLES {
                        return Err(ModelError::TooManyPoints);
                    }
                    triangles.push([corners[0], corners[k], corners[k + 1]]);
                }
            }
            _ => {}
        }
    }
    CustomModel::fitted(positions, triangles)
}

/// The vertex a face corner (`7`, `7/1`, `7//2` or `7/1/2`) names; a negative number counts back
/// from the last vertex so far.
fn corner(word: &str, vertices: usize, line: usize) -> Result<u32, ModelError> {
    let index: i64 = word
        .split('/')
        .next()
        .and_then(|w| w.parse().ok())
        .ok_or_else(|| bad(line, "a face corner is a vertex number"))?;
    let resolved = if index > 0 {
        index - 1
    } else if index < 0 {
        i64::try_from(vertices).unwrap_or(i64::MAX) + index
    } else {
        return Err(bad(line, "vertex numbers start at 1"));
    };
    u32::try_from(resolved)
        .ok()
        .filter(|k| (*k as usize) < vertices)
        .ok_or_else(|| bad(line, "a face names a vertex that is not there"))
}

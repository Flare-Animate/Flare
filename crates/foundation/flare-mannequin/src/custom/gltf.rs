//! glTF 2.0, as a `.glb` or as a `.gltf` whose buffers are embedded (`data:` URIs): the triangle
//! meshes of the default scene, each placed by the transforms of the nodes above it. Positions
//! and indices only; sparse accessors, other primitive modes (lines, points), Draco and external
//! files are refused or left out, and the reasons say which.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use super::{CustomModel, MAX_MODEL_FILE_BYTES, MAX_TRIANGLES, MAX_VERTICES, ModelError};

/// The most nodes walked, and the deepest nesting, so a file cannot make a tree without end.
const MAX_NODES: usize = 10_000;
const MAX_DEPTH: usize = 64;

fn bad(why: &str) -> ModelError {
    ModelError::Format(format!("glTF: {why}"))
}

pub(super) fn from_glb(bytes: &[u8]) -> Result<CustomModel, ModelError> {
    let word = |at: usize| -> Result<u32, ModelError> {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .ok_or_else(|| bad("the file is cut short"))
    };
    if word(4)? != 2 {
        return Err(bad("only glTF version 2 is read"));
    }
    let end = (word(8)? as usize).min(bytes.len());
    let (mut at, mut json, mut bin) = (12, None, None);
    while at + 8 <= end {
        let (len, kind) = (word(at)? as usize, word(at + 4)?);
        let body = bytes
            .get(at + 8..at + 8 + len)
            .filter(|_| at + 8 + len <= end)
            .ok_or_else(|| bad("a chunk runs past the end of the file"))?;
        match kind {
            0x4E4F_534A if json.is_none() => json = Some(body),
            0x004E_4942 if bin.is_none() => bin = Some(body),
            _ => {}
        }
        at += 8 + len.next_multiple_of(4);
    }
    build(json.ok_or_else(|| bad("there is no JSON chunk"))?, bin)
}

pub(super) fn from_json(bytes: &[u8]) -> Result<CustomModel, ModelError> {
    build(bytes, None)
}

fn build(json: &[u8], bin: Option<&[u8]>) -> Result<CustomModel, ModelError> {
    let doc: Value =
        serde_json::from_slice(json).map_err(|e| bad(&format!("the JSON is not readable: {e}")))?;
    let buffers = buffers(&doc, bin)?;
    let mut sink = Sink::default();
    let scene_nodes: Vec<usize> = doc["scenes"]
        .as_array()
        .and_then(|scenes| scenes.get(doc["scene"].as_u64().unwrap_or(0) as usize))
        .and_then(|scene| scene["nodes"].as_array())
        .map(|nodes| {
            nodes
                .iter()
                .filter_map(|n| n.as_u64().map(|n| n as usize))
                .collect()
        })
        .unwrap_or_default();
    if scene_nodes.is_empty() {
        // No scene: every mesh as it is.
        for mesh in 0..doc["meshes"].as_array().map_or(0, Vec::len) {
            sink.mesh(&doc, &buffers, mesh, &IDENTITY)?;
        }
    } else {
        let mut walked = 0;
        for node in scene_nodes {
            sink.walk(&doc, &buffers, node, &IDENTITY, 0, &mut walked)?;
        }
    }
    if sink.skipped && sink.triangles.is_empty() {
        return Err(ModelError::Unsupported(
            "lines or points instead of triangles".to_owned(),
        ));
    }
    CustomModel::fitted(sink.positions, sink.triangles)
}

/// The data of each buffer: the GLB's own chunk, or a base64 `data:` URI.
fn buffers(doc: &Value, bin: Option<&[u8]>) -> Result<Vec<Vec<u8>>, ModelError> {
    let Some(list) = doc["buffers"].as_array() else {
        return Ok(Vec::new());
    };
    list.iter()
        .enumerate()
        .map(|(i, buffer)| match buffer["uri"].as_str() {
            None => match (i, bin) {
                (0, Some(bin)) => Ok(bin.to_vec()),
                _ => Err(bad("a buffer has no data")),
            },
            Some(uri) => {
                let (head, data) = uri
                    .strip_prefix("data:")
                    .and_then(|rest| rest.split_once(','))
                    .ok_or_else(|| {
                        ModelError::Unsupported("a buffer in a file of its own".to_owned())
                    })?;
                if !head.ends_with(";base64") {
                    return Err(bad("an embedded buffer is base64"));
                }
                if data.len() > MAX_MODEL_FILE_BYTES * 2 {
                    return Err(ModelError::TooLarge);
                }
                STANDARD
                    .decode(data)
                    .map_err(|_| bad("an embedded buffer is not base64"))
            }
        })
        .collect()
}

type Matrix = [f64; 16];
const IDENTITY: Matrix = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

/// The product `a * b` of two column-major matrices: a node's own matrix goes on the right of
/// its parent's.
fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [0.0; 16];
    for col in 0..4 {
        for row in 0..4 {
            out[col * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[col * 4 + k]).sum();
        }
    }
    out
}

fn numbers<const N: usize>(value: &Value) -> Option<[f64; N]> {
    let list = value.as_array().filter(|l| l.len() == N)?;
    let mut out = [0.0; N];
    for (slot, v) in out.iter_mut().zip(list) {
        *slot = v.as_f64().filter(|v| v.is_finite())?;
    }
    Some(out)
}

/// The matrix of a node: `matrix`, or translation, rotation (a quaternion) and scale.
fn local(node: &Value) -> Result<Matrix, ModelError> {
    if !node["matrix"].is_null() {
        return numbers::<16>(&node["matrix"]).ok_or_else(|| bad("a node's matrix is 16 numbers"));
    }
    let t = if node["translation"].is_null() {
        [0.0; 3]
    } else {
        numbers::<3>(&node["translation"]).ok_or_else(|| bad("a translation is 3 numbers"))?
    };
    let s = if node["scale"].is_null() {
        [1.0; 3]
    } else {
        numbers::<3>(&node["scale"]).ok_or_else(|| bad("a scale is 3 numbers"))?
    };
    let q = if node["rotation"].is_null() {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        numbers::<4>(&node["rotation"]).ok_or_else(|| bad("a rotation is 4 numbers"))?
    };
    let norm = q.iter().map(|c| c * c).sum::<f64>().sqrt();
    if norm < 1e-12 {
        return Err(bad("a rotation has no direction"));
    }
    let [x, y, z, w] = q.map(|c| c / norm);
    Ok([
        (1.0 - 2.0 * (y * y + z * z)) * s[0],
        2.0 * (x * y + z * w) * s[0],
        2.0 * (x * z - y * w) * s[0],
        0.0,
        2.0 * (x * y - z * w) * s[1],
        (1.0 - 2.0 * (x * x + z * z)) * s[1],
        2.0 * (y * z + x * w) * s[1],
        0.0,
        2.0 * (x * z + y * w) * s[2],
        2.0 * (y * z - x * w) * s[2],
        (1.0 - 2.0 * (x * x + y * y)) * s[2],
        0.0,
        t[0],
        t[1],
        t[2],
        1.0,
    ])
}

#[derive(Default)]
struct Sink {
    positions: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
    /// A primitive that was not triangles was left out.
    skipped: bool,
}

impl Sink {
    fn walk(
        &mut self,
        doc: &Value,
        buffers: &[Vec<u8>],
        node: usize,
        parent: &Matrix,
        depth: usize,
        walked: &mut usize,
    ) -> Result<(), ModelError> {
        *walked += 1;
        if depth > MAX_DEPTH || *walked > MAX_NODES {
            return Err(bad("the nodes nest too deep or there are too many"));
        }
        let node = doc["nodes"]
            .get(node)
            .ok_or_else(|| bad("a scene names a node that is not there"))?;
        let matrix = multiply(parent, &local(node)?);
        if let Some(mesh) = node["mesh"].as_u64() {
            self.mesh(doc, buffers, mesh as usize, &matrix)?;
        }
        for child in node["children"].as_array().into_iter().flatten() {
            let child = child
                .as_u64()
                .ok_or_else(|| bad("a child is a node number"))?;
            self.walk(doc, buffers, child as usize, &matrix, depth + 1, walked)?;
        }
        Ok(())
    }

    fn mesh(
        &mut self,
        doc: &Value,
        buffers: &[Vec<u8>],
        mesh: usize,
        matrix: &Matrix,
    ) -> Result<(), ModelError> {
        let mesh = doc["meshes"]
            .get(mesh)
            .ok_or_else(|| bad("a node names a mesh that is not there"))?;
        for primitive in mesh["primitives"].as_array().into_iter().flatten() {
            if primitive["mode"].as_u64().unwrap_or(4) != 4 {
                self.skipped = true;
                continue;
            }
            if primitive["extensions"]["KHR_draco_mesh_compression"].is_object() {
                return Err(ModelError::Unsupported("Draco compression".to_owned()));
            }
            let position = primitive["attributes"]["POSITION"]
                .as_u64()
                .ok_or_else(|| bad("a primitive has no positions"))?;
            let points = read_positions(doc, buffers, position as usize)?;
            let base = self.positions.len();
            if base + points.len() > MAX_VERTICES {
                return Err(ModelError::TooManyPoints);
            }
            let indices = match primitive["indices"].as_u64() {
                Some(accessor) => read_indices(doc, buffers, accessor as usize)?,
                None => (0..u32::try_from(points.len()).map_err(|_| ModelError::TooManyPoints)?)
                    .collect(),
            };
            if indices.len() % 3 != 0 {
                return Err(bad(
                    "a primitive's indices are not a whole number of triangles",
                ));
            }
            if self.triangles.len() + indices.len() / 3 > MAX_TRIANGLES {
                return Err(ModelError::TooManyPoints);
            }
            if indices.iter().any(|k| *k as usize >= points.len()) {
                return Err(bad("an index names a vertex that is not there"));
            }
            let base = u32::try_from(base).map_err(|_| ModelError::TooManyPoints)?;
            self.positions.extend(points.iter().map(|p| {
                [
                    matrix[0] * p[0] + matrix[4] * p[1] + matrix[8] * p[2] + matrix[12],
                    matrix[1] * p[0] + matrix[5] * p[1] + matrix[9] * p[2] + matrix[13],
                    matrix[2] * p[0] + matrix[6] * p[1] + matrix[10] * p[2] + matrix[14],
                ]
            }));
            self.triangles.extend(
                indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| [base + t[0], base + t[1], base + t[2]]),
            );
        }
        Ok(())
    }
}

/// The bytes an accessor reads from, and its count, component type and element type.
struct Accessor<'a> {
    data: &'a [u8],
    stride: usize,
    count: usize,
    component: u64,
}

fn accessor<'a>(
    doc: &Value,
    buffers: &'a [Vec<u8>],
    index: usize,
    element: &str,
    size: usize,
    max: usize,
) -> Result<Accessor<'a>, ModelError> {
    let a = doc["accessors"]
        .get(index)
        .ok_or_else(|| bad("an attribute names an accessor that is not there"))?;
    if a["sparse"].is_object() {
        return Err(ModelError::Unsupported("sparse accessors".to_owned()));
    }
    if a["type"].as_str() != Some(element) {
        return Err(bad("an accessor is not the type it is used as"));
    }
    let component = a["componentType"].as_u64().unwrap_or(0);
    let count = a["count"].as_u64().unwrap_or(0) as usize;
    if count > max {
        return Err(ModelError::TooManyPoints);
    }
    let view = doc["bufferViews"]
        .get(a["bufferView"].as_u64().unwrap_or(u64::MAX) as usize)
        .ok_or_else(|| bad("an accessor has no buffer view"))?;
    let buffer = buffers
        .get(view["buffer"].as_u64().unwrap_or(u64::MAX) as usize)
        .ok_or_else(|| bad("a buffer view names a buffer that is not there"))?;
    let stride = match view["byteStride"].as_u64() {
        Some(s) => s as usize,
        None => size,
    };
    if stride < size || stride > 252 {
        return Err(bad("a buffer view's stride is not usable"));
    }
    let start = (view["byteOffset"].as_u64().unwrap_or(0) as usize)
        .checked_add(a["byteOffset"].as_u64().unwrap_or(0) as usize)
        .ok_or_else(|| bad("an offset overflows"))?;
    let needed = if count == 0 {
        0
    } else {
        (count - 1)
            .checked_mul(stride)
            .and_then(|n| n.checked_add(size))
            .ok_or_else(|| bad("an accessor is too large"))?
    };
    let data = buffer
        .get(start..)
        .filter(|rest| rest.len() >= needed)
        .ok_or_else(|| bad("an accessor reads past the end of its buffer"))?;
    Ok(Accessor {
        data,
        stride,
        count,
        component,
    })
}

fn read_positions(
    doc: &Value,
    buffers: &[Vec<u8>],
    index: usize,
) -> Result<Vec<[f64; 3]>, ModelError> {
    let a = accessor(doc, buffers, index, "VEC3", 12, MAX_VERTICES)?;
    if a.component != 5126 {
        return Err(ModelError::Unsupported(
            "positions that are not 32-bit floats".to_owned(),
        ));
    }
    let float = |at: usize| {
        f64::from(f32::from_le_bytes([
            a.data[at],
            a.data[at + 1],
            a.data[at + 2],
            a.data[at + 3],
        ]))
    };
    Ok((0..a.count)
        .map(|i| {
            let at = i * a.stride;
            [float(at), float(at + 4), float(at + 8)]
        })
        .collect())
}

fn read_indices(doc: &Value, buffers: &[Vec<u8>], index: usize) -> Result<Vec<u32>, ModelError> {
    let size = |component| match component {
        5121 => Some(1),
        5123 => Some(2),
        5125 => Some(4),
        _ => None,
    };
    let kind = doc["accessors"]
        .get(index)
        .and_then(|a| a["componentType"].as_u64());
    let width = kind
        .and_then(size)
        .ok_or_else(|| bad("indices are bytes, shorts or ints"))?;
    let a = accessor(doc, buffers, index, "SCALAR", width, MAX_TRIANGLES * 3)?;
    Ok((0..a.count)
        .map(|i| {
            let at = i * a.stride;
            match width {
                1 => u32::from(a.data[at]),
                2 => u32::from(u16::from_le_bytes([a.data[at], a.data[at + 1]])),
                _ => {
                    u32::from_le_bytes([a.data[at], a.data[at + 1], a.data[at + 2], a.data[at + 3]])
                }
            }
        })
        .collect())
}

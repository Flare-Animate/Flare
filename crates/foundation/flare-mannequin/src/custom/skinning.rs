//! Binding a custom model to the skeleton: each vertex follows the bone nearest it, and near the
//! end of a bone it gives way smoothly to the joint at that end, as the built-in body's rings do.
//! The model is first scaled to the height of the built-in body for the proportions in use and
//! stood on the same floor, so the skeleton and the skin agree.

use super::CustomModel;
use crate::body::Build;
use crate::kinematics::Posed;
use crate::math::Vec3;
use crate::shape::body;
use crate::skeleton::Joint;
use crate::skin::{Bones, Mesh, Vertex, blend, only};

/// How far past a leaf joint (a head, wrist or ankle) its part reaches, as a share of the bone
/// that leads to it.
const LEAF_REACH: f64 = 0.7;
/// A bone's last share, from here to its end, is where it gives way to the joint at the end.
const GIVE_WAY: f64 = 0.7;

/// One bone: the part of the body between a joint and what hangs from it.
struct Bone {
    from: Joint,
    to: Option<Joint>,
    a: Vec3,
    b: Vec3,
}

fn bones(rest: &Posed) -> Vec<Bone> {
    let mut out = Vec::new();
    for joint in Joint::ALL {
        if let Some(parent) = joint.parent() {
            out.push(Bone {
                from: parent,
                to: Some(joint),
                a: rest.at(parent),
                b: rest.at(joint),
            });
        }
        let leaf = !Joint::ALL.iter().any(|j| j.parent() == Some(joint));
        if leaf {
            // The head, a hand or a foot goes on past its joint in the way the bone led there.
            let lead = joint
                .parent()
                .map_or(Vec3::new(0.0, 0.1, 0.0), |p| rest.at(joint) - rest.at(p));
            out.push(Bone {
                from: joint,
                to: None,
                a: rest.at(joint),
                b: rest.at(joint) + lead.scale(LEAF_REACH),
            });
        }
    }
    out
}

/// Where along `a`..`b` the point `p` is nearest (0 to 1), and how far it is from there.
fn nearest(p: Vec3, a: Vec3, b: Vec3) -> (f64, f64) {
    let along = b - a;
    let len2 = along.dot(along);
    let t = if len2 < 1e-12 {
        0.0
    } else {
        ((p - a).dot(along) / len2).clamp(0.0, 1.0)
    };
    ((t), (p - (a + along.scale(t))).length())
}

/// The surface of `model` as the mannequin of `build` wears it at rest.
pub(crate) fn mesh_for(model: &CustomModel, build: &Build, rest: &Posed) -> Mesh {
    // The built-in body's height decides the model's: its feet are on the floor at 0.
    let built = body(build, rest);
    let height = built
        .vertices
        .iter()
        .map(|v| v.rest.y)
        .fold(f64::MIN, f64::max)
        .max(0.05);
    let bones = bones(rest);
    let mut vertices: Vec<Vertex> = model
        .points()
        .map(|p| {
            let at = Vec3::new(p.x * height, p.y * height, p.z * height);
            let bound = bones
                .iter()
                .map(|bone| {
                    let (t, distance) = nearest(at, bone.a, bone.b);
                    (distance, t, bone)
                })
                .min_by(|x, y| x.0.total_cmp(&y.0));
            let bones: Bones = match bound {
                Some((
                    _,
                    t,
                    Bone {
                        from, to: Some(to), ..
                    },
                )) if t > GIVE_WAY => blend(*from, *to, (t - GIVE_WAY) / (1.0 - GIVE_WAY)),
                Some((_, _, bone)) => only(bone.from),
                None => only(Joint::Pelvis),
            };
            Vertex {
                rest: at,
                normal: Vec3::ZERO,
                bones,
                // A half keeps a surface clear of guide lines.
                guide: [0.5, 0.5, 0.5],
            }
        })
        .collect();
    let triangles = model.triangles().to_vec();
    let mut owners = Vec::with_capacity(triangles.len());
    for t in &triangles {
        let [a, b, c] = t.map(|k| k as usize);
        let face = (vertices[b].rest - vertices[a].rest).cross(vertices[c].rest - vertices[a].rest);
        for k in [a, b, c] {
            vertices[k].normal = vertices[k].normal + face;
        }
        let bones = vertices[a].bones;
        owners.push(if bones[0].1 >= bones[1].1 {
            bones[0].0
        } else {
            bones[1].0
        });
    }
    for v in &mut vertices {
        v.normal = v.normal.normalized().unwrap_or(Vec3::new(0.0, 0.0, 1.0));
    }
    Mesh {
        vertices,
        triangles,
        owners,
    }
}

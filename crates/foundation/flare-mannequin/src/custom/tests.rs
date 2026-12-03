use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::*;
use crate::{Angles, Body, Joint, Look, Mannequin, Placement, Pose, View};

type Mesh = (Vec<[f64; 3]>, Vec<[u32; 3]>);

/// A box with its faces outward, as triangles.
fn cube(lo: [f64; 3], hi: [f64; 3], base: u32) -> Mesh {
    let corner = |i: u32| {
        [
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        ]
    };
    let points: Vec<[f64; 3]> = (0..8).map(corner).collect();
    let middle = [
        (lo[0] + hi[0]) / 2.0,
        (lo[1] + hi[1]) / 2.0,
        (lo[2] + hi[2]) / 2.0,
    ];
    let mut triangles = Vec::new();
    for quad in [
        [0u32, 1, 3, 2],
        [4, 6, 7, 5],
        [0, 4, 5, 1],
        [2, 3, 7, 6],
        [0, 2, 6, 4],
        [1, 5, 7, 3],
    ] {
        for t in [[quad[0], quad[1], quad[2]], [quad[0], quad[2], quad[3]]] {
            let [a, b, c] = t.map(|k| points[k as usize]);
            let n = [
                (b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1]),
                (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]),
                (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]),
            ];
            let out = (0..3).map(|k| n[k] * (a[k] - middle[k])).sum::<f64>();
            let t = if out >= 0.0 { t } else { [t[0], t[2], t[1]] };
            triangles.push(t.map(|k| k + base));
        }
    }
    (points, triangles)
}

/// A body one unit tall with a left arm held out sideways.
fn person() -> CustomModel {
    let (mut points, mut triangles) = cube([-0.12, 0.0, -0.08], [0.12, 1.0, 0.08], 0);
    let (arm_points, arm_triangles) = cube([0.12, 0.74, -0.04], [0.55, 0.82, 0.04], 8);
    points.extend(arm_points);
    triangles.extend(arm_triangles);
    CustomModel::fitted(points, triangles).expect("a model")
}

fn obj_of((points, triangles): &Mesh) -> String {
    let mut text = String::from("# a box\no box\n");
    for p in points {
        text += &format!("v {} {} {}\n", p[0], p[1], p[2]);
    }
    for t in triangles {
        text += &format!("f {} {} {}\n", t[0] + 1, t[1] + 1, t[2] + 1);
    }
    text
}

#[test]
fn an_obj_is_fitted_to_one_unit_tall_on_the_floor_and_centered() {
    // Ten units tall, off to one side, quads with normals and texture numbers.
    let text = "v 100 5 -4\nv 102 5 -4\nv 102 15 -4\nv 100 15 -4\n\
                v 100 5 -2\nv 102 5 -2\nv 102 15 -2\nv 100 15 -2\n\
                vn 0 0 1\nvt 0 0\n\
                f 1/1/1 2/1/1 3/1/1 4/1/1\nf 5 -3 -2 -1\nusemtl a\ng b\nf 1 2 6 5\n";
    let model = CustomModel::from_file(text.as_bytes()).expect("a model");
    assert_eq!((model.vertex_count(), model.triangle_count()), (8, 6));
    let ys: Vec<f32> = model.positions().iter().map(|p| p[1]).collect();
    assert!(ys.iter().all(|y| (0.0..=1.0).contains(y)));
    assert!((ys.iter().cloned().fold(f32::MIN, f32::max) - 1.0).abs() < 1e-6);
    let xs: Vec<f32> = model.positions().iter().map(|p| p[0]).collect();
    assert!((xs.iter().sum::<f32>()).abs() < 1e-5, "centered across");
}

#[test]
fn inward_facing_triangles_are_turned_outward() {
    let (points, triangles) = cube([-1.0, 0.0, -1.0], [1.0, 2.0, 1.0], 0);
    let inside_out: Vec<[u32; 3]> = triangles.iter().map(|t| [t[0], t[2], t[1]]).collect();
    let right = CustomModel::fitted(points.clone(), triangles).expect("model");
    let wrong = CustomModel::fitted(points, inside_out).expect("model");
    assert_eq!(right.triangles(), wrong.triangles());
}

#[test]
fn a_glb_and_an_embedded_gltf_read_with_node_transforms() {
    let (points, triangles) = cube([0.0, 0.0, 0.0], [1.0, 1.0, 1.0], 0);
    let mut bin = Vec::new();
    for p in &points {
        for c in p {
            bin.extend_from_slice(&(*c as f32).to_le_bytes());
        }
    }
    for t in &triangles {
        for k in t {
            bin.extend_from_slice(&(*k as u16).to_le_bytes());
        }
    }
    let positions_len = points.len() * 12;
    let json = |uri: &str| {
        format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],
            "nodes":[{{"children":[1],"scale":[2,3,2]}},{{"mesh":0,"translation":[5,0,0]}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],
            "accessors":[{{"bufferView":0,"componentType":5126,"count":8,"type":"VEC3"}},
              {{"bufferView":1,"componentType":5123,"count":{},"type":"SCALAR"}}],
            "bufferViews":[{{"buffer":0,"byteLength":{positions_len}}},
              {{"buffer":0,"byteOffset":{positions_len},"byteLength":{}}}],
            "buffers":[{{{uri}"byteLength":{}}}]}}"#,
            triangles.len() * 3,
            triangles.len() * 6,
            bin.len()
        )
    };
    let uri = format!(
        r#""uri":"data:application/octet-stream;base64,{}","#,
        STANDARD.encode(&bin)
    );
    let gltf = CustomModel::from_file(json(&uri).as_bytes()).expect("a glTF");
    assert_eq!((gltf.vertex_count(), gltf.triangle_count()), (8, 12));
    // The node scale made it 3 tall by 2 across; fitted to one tall it is two thirds across.
    let xs: Vec<f32> = gltf.positions().iter().map(|p| p[0]).collect();
    let span =
        xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min);
    assert!((span - 2.0 / 3.0).abs() < 1e-5, "{span}");

    let json_text = json("");
    let mut json_bytes = json_text.into_bytes();
    while json_bytes.len() % 4 != 0 {
        json_bytes.push(b' ');
    }
    let mut padded = bin.clone();
    while padded.len() % 4 != 0 {
        padded.push(0);
    }
    let total = 12 + 8 + json_bytes.len() + 8 + padded.len();
    let mut glb = b"glTF".to_vec();
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total as u32).to_le_bytes());
    glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    glb.extend_from_slice(&json_bytes);
    glb.extend_from_slice(&(padded.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    glb.extend_from_slice(&padded);
    let from_glb = CustomModel::from_file(&glb).expect("a GLB");
    assert_eq!(from_glb, gltf, "the same model either way");
    // A GLB cut short is refused, not read as far as it goes.
    for cut in [4, 11, 20, glb.len() - 3] {
        assert!(CustomModel::from_file(&glb[..cut]).is_err(), "cut at {cut}");
    }
}

#[test]
fn files_that_are_not_models_are_refused_and_say_why() {
    let cases: [(&str, &[u8]); 9] = [
        ("no triangles", b"v 0 0 0\nv 1 1 1\n"),
        (
            "a face names a vertex",
            b"v 0 0 0\nv 1 1 1\nv 1 0 1\nf 1 2 9\n",
        ),
        (
            "vertex numbers start",
            b"v 0 0 0\nv 1 1 1\nv 1 0 1\nf 0 1 2\n",
        ),
        ("three numbers", b"v 0 0\n"),
        ("three numbers", b"v 0 0 nan\n"),
        ("three corners", b"v 0 0 0\nv 1 1 1\nf 1 2\n"),
        ("no height", b"v 0 1 0\nv 1 1 0\nv 1 1 1\nf 1 2 3\n"),
        ("text", &[0xff, 0xfe, 0x00]),
        ("not readable", b"{ not json"),
    ];
    for (said, bytes) in cases {
        let error = CustomModel::from_file(bytes).expect_err(said).to_string();
        assert!(error.contains(said), "{said}: {error}");
    }
}

#[test]
fn gltf_features_that_are_not_read_are_named() {
    let external = br#"{"asset":{"version":"2.0"},"buffers":[{"uri":"model.bin","byteLength":4}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":1,"type":"VEC3"}],
        "bufferViews":[{"buffer":0,"byteLength":12}]}"#;
    let error = CustomModel::from_file(external)
        .expect_err("external")
        .to_string();
    assert!(error.contains("file of its own"), "{error}");
    let lines = br#"{"asset":{"version":"2.0"},"meshes":[{"primitives":[{"mode":1,"attributes":{"POSITION":0}}]}]}"#;
    assert!(CustomModel::from_file(lines).is_err());
    let sparse =
        br#"{"asset":{"version":"2.0"},"buffers":[{"uri":"data:;base64,AAAA","byteLength":3}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
        "accessors":[{"componentType":5126,"count":1,"type":"VEC3","sparse":{}}]}"#;
    let error = CustomModel::from_file(sparse)
        .expect_err("sparse")
        .to_string();
    assert!(error.contains("sparse"), "{error}");
    let past =
        br#"{"asset":{"version":"2.0"},"buffers":[{"uri":"data:;base64,AAAA","byteLength":3}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":50,"type":"VEC3"}],
        "bufferViews":[{"buffer":0,"byteLength":3}]}"#;
    let error = CustomModel::from_file(past).expect_err("past").to_string();
    assert!(error.contains("past the end"), "{error}");
    let deep = format!(
        r#"{{"asset":{{"version":"2.0"}},"scenes":[{{"nodes":[0]}}],"nodes":[{{"children":[0]}}]{}}}"#,
        ""
    );
    assert!(
        CustomModel::from_file(deep.as_bytes()).is_err(),
        "a node that holds itself"
    );
}

#[test]
fn size_limits_are_checked_before_the_file_is_read() {
    let big = vec![b'#'; MAX_MODEL_FILE_BYTES + 1];
    assert_eq!(CustomModel::from_file(&big), Err(ModelError::TooLarge));
    let mut many = String::new();
    for i in 0..=MAX_VERTICES {
        many += &format!("v {i} 0 0\n");
    }
    assert_eq!(
        CustomModel::from_file(many.as_bytes()),
        Err(ModelError::TooManyPoints)
    );
}

#[test]
fn the_stored_form_round_trips_and_a_damaged_one_is_refused() {
    let model = person();
    let bytes = model.to_bytes();
    assert_eq!(CustomModel::from_bytes(&bytes).expect("reads"), model);
    assert!(CustomModel::from_bytes(&bytes[..bytes.len() - 1]).is_err());
    assert!(CustomModel::from_bytes(b"nope").is_err());
    assert!(CustomModel::from_bytes(b"").is_err());
    let mut wrong_magic = bytes.clone();
    wrong_magic[0] = b'X';
    assert!(CustomModel::from_bytes(&wrong_magic).is_err());
    // An index past the vertices.
    let mut bad_index = bytes.clone();
    let last = bad_index.len() - 4;
    bad_index[last..].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(CustomModel::from_bytes(&bad_index).is_err());
    // A coordinate that is not a number.
    let mut nan = bytes.clone();
    nan[13..17].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(CustomModel::from_bytes(&nan).is_err());
    // Counts larger than the body.
    let mut counts = bytes;
    counts[5..9].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(
        CustomModel::from_bytes(&counts),
        Err(ModelError::TooManyPoints)
    );
}

#[test]
fn names_are_checked() {
    assert_eq!(checked_name("  Hero ").as_deref(), Ok("Hero"));
    for bad in ["", "   ", "a\nb", &"x".repeat(MAX_NAME_CHARS + 1)] {
        assert_eq!(checked_name(bad), Err(ModelError::Name), "{bad:?}");
    }
}

#[test]
fn the_figure_wears_the_model_and_the_arm_follows_its_shoulder() {
    let model = person();
    let m = Mannequin::new(Body::Male);
    let (mesh, rest) = m.surface_with(Some(&model));
    assert_eq!(mesh.vertices.len(), model.vertex_count());
    let hand = (0..mesh.vertices.len())
        .max_by(|a, b| {
            mesh.vertices[*a]
                .rest
                .x
                .total_cmp(&mesh.vertices[*b].rest.x)
        })
        .expect("a vertex");
    let [(first, share), (second, _)] = mesh.vertices[hand].bones;
    let owner = if share >= 0.5 { first } else { second };
    assert!(
        matches!(
            owner,
            Joint::LeftShoulder | Joint::LeftElbow | Joint::LeftWrist
        ),
        "{owner:?}"
    );
    let foot = (0..mesh.vertices.len())
        .min_by(|a, b| {
            mesh.vertices[*a]
                .rest
                .y
                .total_cmp(&mesh.vertices[*b].rest.y)
        })
        .expect("a vertex");
    let mut pose = Pose::default();
    pose.set_checked(Joint::LeftShoulder, Angles::new(0.0, 0.0, 70.0))
        .expect("within limits");
    let raised = Mannequin { pose, ..m };
    let (_, posed) = raised.surface_with(Some(&model));
    let moved = (posed.points[hand] - rest.points[hand]).length();
    assert!(moved > 0.1, "the hand moved {moved}");
    let still = (posed.points[foot] - rest.points[foot]).length();
    assert!(still < 1e-9, "the foot stayed: {still}");
    assert!(
        rest.points
            .iter()
            .chain(&posed.points)
            .all(|p| p.is_finite()),
        "every point is a number"
    );
}

#[test]
fn it_renders_in_place_of_the_built_in_body_at_the_same_height() {
    let model = person();
    let m = Mannequin {
        view: View::new(0.0, 0.0, 0.0),
        ..Mannequin::new(Body::Female)
    };
    let placement = Placement::new([300.0, 500.0], 400.0).expect("placement");
    let look = Look {
        picked: None,
        guides: false,
        shadow: false,
    };
    let built = m.render(placement, 600, 600, look).expect("picture");
    let custom = m
        .render_with(Some(&model), placement, 600, 600, look)
        .expect("picture");
    assert_ne!(built, custom, "not the built-in body");
    let opaque = |p: &crate::Picture| p.rgba().chunks_exact(4).filter(|c| c[3] > 0).count();
    assert!(opaque(&custom) > 1000, "something is drawn");
    let (lo, hi) = m.bounds_with(Some(&model), placement, false);
    let (blo, bhi) = m.bounds(placement, false);
    assert!(
        ((hi[1] - lo[1]) - (bhi[1] - blo[1])).abs() < 4.0,
        "the same height"
    );
    assert_eq!(
        m.render_with(None, placement, 600, 600, look)
            .expect("picture"),
        built,
        "no model is the built-in body"
    );
}

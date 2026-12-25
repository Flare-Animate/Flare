#![allow(clippy::expect_used)]

use serde_json::Value;
use std::path::Path;
use std::process::{Command, Output};

mod anicraft;
mod bend_edge;
mod bitmap_compression;
mod bitmap_tween;
mod blend;
mod bones;
mod brush;
mod brush_stroke;
mod camera;
mod color_effects;
mod combine;
mod deformers;
mod draw_fill;
mod draw_shapes;
mod editing;
mod elements;
mod envelope;
mod erase;
mod explorer;
mod fills;
mod find;
mod flipnote;
mod formats;
mod frame_runs;
mod frames;
mod freeze;
mod fx;
mod game;
mod grow;
mod hint;
mod import_into;
mod keyframe_marks;
mod layer_depth;
mod layer_ops;
mod layer_parent;
mod layers_and_stage;
mod lip_sync;
mod lossless;
mod magic_wand;
mod magnet;
mod mannequin;
mod mannequin_models;
mod media;
mod merge_drawing;
mod moho;
mod move_corner;
mod movies;
mod multi_frame;
mod open;
mod polygon;
mod primitive;
mod raster_brush;
mod raster_layers;
mod rendering;
mod rig_project;
mod save_formats;
mod scripts;
mod shader_edit;
mod shortcuts;
mod smooth;
mod sound;
mod still_images;
mod stop_motion_project;
mod stopmotion;
mod strokes;
mod swf_import;
mod symbols;
mod text;
mod to_bitmap;
mod tour;
mod transparent;
mod tween;
mod vector_erase;
mod video_import;
mod video_sound;
mod warp;
mod wick;
mod width;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flare"))
        .args(args)
        .env("FLARE_CONFIG_DIR", settings_dir())
        .output()
        .expect("run cli")
}

/// One settings folder per test run, so the saved width profiles never reach the person's own
/// preferences.
fn settings_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("flare-cli-tests-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("settings folder");
    dir
}
fn json(args: &[&str]) -> Value {
    let output = run(args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("json")
}
fn path(dir: &Path) -> String {
    dir.join("t.flare").to_string_lossy().into_owned()
}
fn read_png(path: &str) -> (Vec<u8>, u32, u32) {
    let file = std::io::BufReader::new(std::fs::File::open(path).expect("open png"));
    let mut reader = png::Decoder::new(file).read_info().expect("info");
    let mut buf = vec![0; reader.output_buffer_size().expect("size")];
    let info = reader.next_frame(&mut buf).expect("frame");
    buf.truncate(info.buffer_size());
    (buf, info.width, info.height)
}
fn pixel(image: &(Vec<u8>, u32, u32), x: u32, y: u32) -> [u8; 4] {
    let i = ((y * image.1 + x) * 4) as usize;
    [image.0[i], image.0[i + 1], image.0[i + 2], image.0[i + 3]]
}

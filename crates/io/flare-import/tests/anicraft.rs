//! Import of `.anicraft` documents, from fixtures written in the format AniCraft saves (see
//! `tests/fixtures/anicraft`). Each test reads one fixture or a refused input and checks what
//! the Flare document holds and what was reported.

#![allow(clippy::expect_used)]

use std::path::{Path, PathBuf};

use flare_document::{Content, GradientKind, PathSegment};
use flare_import::{ImportError, Imported, import_foreign_path};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/anicraft")
        .join(name)
}

fn import(name: &str) -> Imported {
    import_foreign_path(&fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn notes(imported: &Imported) -> Vec<String> {
    imported
        .diagnostics
        .iter()
        .map(|d| format!("{:?} {}: {}", d.severity, d.location, d.message))
        .collect()
}

fn has_note(imported: &Imported, needle: &str) -> bool {
    imported
        .diagnostics
        .iter()
        .any(|d| d.message.contains(needle))
}

#[test]
fn the_stage_and_frame_rate_come_from_the_file() {
    let imported = import("basic.anicraft");
    let doc = &imported.document;
    assert_eq!(doc.stage().width(), 640);
    assert_eq!(doc.stage().height(), 480);
    let rate = doc.frame_rate();
    assert_eq!(
        f64::from(rate.numerator()) / f64::from(rate.denominator()),
        12.0
    );
}

#[test]
fn a_shape_keeps_its_path_moved_by_its_transform_fill_and_stroke() {
    let imported = import("basic.anicraft");
    let scene = &imported.document.scenes()[0];
    let layer = &scene.timeline().layers()[0];
    assert_eq!(layer.name(), "Ground");
    let span = &layer.spans()[0];
    assert_eq!(span.start(), 0);
    assert_eq!(span.duration().get(), 5);
    let Content::Shape(shape) = span.content() else {
        panic!("a shape, not {:?}", span.content());
    };
    // The rectangle's first point (0, 0) is moved by the element's translation (10, 20).
    let PathSegment::MoveTo(first) = shape.path()[0] else {
        panic!("a move first");
    };
    assert_eq!((first.as_vec().x, first.as_vec().y), (10.0, 20.0));
    assert_eq!(shape.fill(), flare_core::Rgba8::new(255, 0, 0, 255));
    let stroke = shape.stroke().expect("a stroke");
    assert_eq!(stroke.width(), 2.0);
}

#[test]
fn a_hidden_locked_child_layer_keeps_its_state_and_its_parent_is_named_by_id() {
    let imported = import("basic.anicraft");
    let layers = imported.document.scenes()[0].timeline().layers();
    let hidden = layers
        .iter()
        .find(|l| l.name() == "Hidden")
        .expect("hidden layer");
    assert!(!hidden.is_visible());
    assert!(hidden.is_locked());
    // Its parent, the folder, comes after it in the file, so it is not yet made: the layer is
    // placed at the top and the file's order is said in a note.
    assert!(hidden.parent().is_none());
    assert!(has_note(
        &imported,
        "its parent layer is not imported before it"
    ));
}

#[test]
fn a_folder_layer_has_no_frames_and_is_a_folder() {
    let imported = import("basic.anicraft");
    let layers = imported.document.scenes()[0].timeline().layers();
    let folder = layers.iter().find(|l| l.name() == "Parts").expect("folder");
    assert!(folder.is_folder());
    assert!(folder.spans().is_empty());
}

#[test]
fn a_classic_tween_becomes_linear_and_the_ease_is_reported() {
    let imported = import("basic.anicraft");
    let layers = imported.document.scenes()[0].timeline().layers();
    let hidden = layers
        .iter()
        .find(|l| l.name() == "Hidden")
        .expect("hidden layer");
    assert_eq!(hidden.spans()[0].tween(), flare_document::Tween::Linear);
    assert!(has_note(&imported, "its ease is not carried"));
}

#[test]
fn a_merged_drawing_keeps_its_merge_flag() {
    let imported = import("basic.anicraft");
    let layers = imported.document.scenes()[0].timeline().layers();
    let hidden = layers
        .iter()
        .find(|l| l.name() == "Hidden")
        .expect("hidden layer");
    let Content::Shape(shape) = hidden.spans()[0].content() else {
        panic!("a shape");
    };
    assert!(shape.is_merged());
    // The second keyframe is empty and holds nothing, so only one span is made.
    assert_eq!(hidden.spans().len(), 1);
}

#[test]
fn symbols_instances_groups_and_frames_with_several_elements_are_made() {
    let imported = import("library.anicraft");
    let doc = &imported.document;
    // Library: Hero, Head, Loop, and the symbols made for the frame and the group.
    let names: Vec<&str> = doc.symbols().iter().map(|s| s.name()).collect();
    assert!(names.contains(&"Hero"), "{names:?}");
    assert!(names.contains(&"Head"), "{names:?}");
    let layers = doc.scenes()[0].timeline().layers();
    let actors = &layers[0];
    // Frame 1: one instance of Hero, moved by its translation.
    let Content::Instance(hero) = actors.spans()[0].content() else {
        panic!("an instance of Hero");
    };
    assert_eq!(hero.transform().as_affine().translation.x, 5.0);
    // Frame 5: three elements, so one Graphic holding them in its own layers.
    assert_eq!(actors.spans()[1].start(), 4);
    let Content::Instance(bundle) = actors.spans()[1].content() else {
        panic!("the frame's contents as an instance");
    };
    let wrapper = doc
        .symbols()
        .iter()
        .find(|s| s.id() == bundle.symbol())
        .expect("symbol");
    assert_eq!(
        wrapper.timeline().layers().len(),
        2,
        "a shape and a group; the missing one is dropped"
    );
}

#[test]
fn a_symbol_that_holds_itself_is_cut_not_looped() {
    let imported = import("library.anicraft");
    // Loop holds an instance of itself: the file imports, and that instance is reported.
    assert!(has_note(&imported, "would loop"), "{:?}", notes(&imported));
}

#[test]
fn an_instance_of_a_symbol_missing_from_the_library_is_reported() {
    let imported = import("library.anicraft");
    assert!(
        has_note(&imported, "is not in the library"),
        "{:?}",
        notes(&imported)
    );
}

#[test]
fn gradients_are_kept_and_a_picture_fill_takes_its_picture_from_the_library() {
    let imported = import("paints.anicraft");
    let doc = &imported.document;
    // The frame holds five elements, so they are one Graphic: its layers hold the three fills,
    // and the text and the camera are reported.
    let Content::Instance(bundle) = doc.scenes()[0].timeline().layers()[0].spans()[0].content()
    else {
        panic!("the frame's contents as an instance");
    };
    let wrapper = doc
        .symbols()
        .iter()
        .find(|s| s.id() == bundle.symbol())
        .expect("symbol");
    let layers = wrapper.timeline().layers();
    assert_eq!(layers.len(), 3, "linear, radial and picture");
    let shape = |i: usize| match layers[i].spans()[0].content() {
        Content::Shape(shape) => shape.clone(),
        other => panic!("a shape at {i}, not {other:?}"),
    };
    assert_eq!(
        shape(0).gradient().expect("gradient").kind(),
        GradientKind::Linear
    );
    assert_eq!(
        shape(1).gradient().expect("gradient").kind(),
        GradientKind::Radial
    );
    assert!(shape(2).bitmap_fill().is_some(), "the picture fill");
    assert_eq!(doc.bitmaps().len(), 1);
}

#[test]
fn text_a_camera_and_sounds_are_reported_not_imported() {
    let imported = import("paints.anicraft");
    assert!(has_note(&imported, "text is not imported yet"));
    assert!(has_note(&imported, "a camera element is not imported"));
    assert!(has_note(&imported, "1 sound is not imported"));
}

#[test]
fn a_file_from_a_newer_anicraft_is_refused_with_its_version() {
    let err = import_foreign_path(&fixture("future.anicraft")).expect_err("refused");
    let ImportError::Foreign(message) = err else {
        panic!("a foreign-format refusal, not {err:?}");
    };
    assert!(message.contains("version 7"), "{message}");
}

#[test]
fn a_file_of_another_format_is_refused() {
    let err = import_foreign_path(&fixture("not_anicraft.anicraft")).expect_err("refused");
    assert!(matches!(err, ImportError::Foreign(m) if m.contains("not an AniCraft document")));
}

#[test]
fn bytes_that_are_not_json_are_refused_without_a_panic() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("broken.anicraft");
    std::fs::write(&path, b"\x00\xffnot json").expect("write");
    assert!(import_foreign_path(&path).is_err());
}

#[test]
fn a_file_over_the_size_limit_is_refused_before_it_is_parsed() {
    // The check is on the file's size, so a sparse file of the right name is enough.
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("huge.anicraft");
    let file = std::fs::File::create(&path).expect("create");
    // AniCraft files are read up to 64 MiB.
    file.set_len(64 * 1024 * 1024 + 1).expect("size");
    drop(file);
    assert!(matches!(
        import_foreign_path(&path),
        Err(ImportError::TooLarge(_))
    ));
}

#[test]
fn a_stroke_with_a_width_profile_keeps_its_points_and_a_uniform_one_has_none() {
    let imported = import("width.anicraft");
    let layers = imported.document.scenes()[0].timeline().layers();
    let Content::Shape(tapered) = layers[0].spans()[0].content() else {
        panic!("a shape");
    };
    let profile = tapered.width().expect("a width profile");
    assert_eq!(profile.points().len(), 3);
    assert_eq!(profile.at(0.5), (1.0, 1.0));
    assert_eq!(profile.at(0.0), (0.0, 0.0));
    // The profile's factors are of the stroke's width, which the element's scale has already set.
    assert_eq!(tapered.stroke().expect("a stroke").width(), 8.0);
    let Content::Shape(plain) = layers[1].spans()[0].content() else {
        panic!("a shape");
    };
    assert!(plain.width().is_none(), "a uniform stroke is no profile");
    assert!(!has_note(&imported, "width"), "{:?}", notes(&imported));
}

#[test]
fn a_paint_brush_line_is_a_clear_fill_stroke_with_its_width_profile() {
    // The Paint Brush (AniCraft's Y tool) lays a line with no fill and a stroke whose width
    // follows the pen: it must come in as a stroke with its profile, not as a fill.
    let imported = import("paint_brush.anicraft");
    let layers = imported.document.scenes()[0].timeline().layers();
    let Content::Shape(line) = layers[0].spans()[0].content() else {
        panic!("a shape");
    };
    assert_eq!(line.fill().a, 0, "no fill: the line is its stroke");
    let stroke = line.stroke().expect("a stroke");
    assert_eq!(stroke.width(), 6.0);
    assert_eq!(stroke.color(), flare_core::Rgba8::opaque(0, 0, 255));
    let profile = line.width().expect("a width profile");
    assert_eq!(profile.points().len(), 3);
    assert_eq!(profile.at(0.4), (1.0, 1.0));
    assert!(!has_note(&imported, "width"), "{:?}", notes(&imported));
}

#[test]
fn shape_hints_of_a_shape_tween_are_kept_and_the_rest_are_reported() {
    let imported = import("hints.anicraft");
    let layers = imported.document.scenes()[0].timeline().layers();
    let morph = &layers[0].spans()[0];
    assert_eq!(morph.tween(), flare_document::Tween::Shape);
    let hints = morph.hints();
    assert_eq!(hints.len(), 2, "{:?}", notes(&imported));
    assert_eq!(hints[0].start().as_vec(), glamx::DVec2::new(10.0, 5.0));
    assert_eq!(hints[0].end().as_vec(), glamx::DVec2::new(55.0, 10.0));
    assert_eq!(hints[1].end().as_vec(), glamx::DVec2::new(50.0, 0.0));
    assert!(
        has_note(&imported, "2 shape hints are imported"),
        "{:?}",
        notes(&imported)
    );
    // A keyframe that starts no shape tween cannot steer one: its hint is reported, not kept.
    let stray = &layers[1].spans()[0];
    assert!(stray.hints().is_empty());
    assert!(has_note(&imported, "starts none"), "{:?}", notes(&imported));
}

#[test]
fn rectangle_and_oval_primitives_come_in_as_primitives_when_their_outline_matches() {
    // AniCraft's Rectangle and Oval Primitives keep their parameters: an outline that is the one
    // they draw is a primitive (placed where the element's transform puts it), and an outline
    // that is not is kept as a plain shape with a note.
    let imported = import("primitives.anicraft");
    let layers = imported.document.scenes()[0].timeline().layers();
    let elements: Vec<&Content> = layers[0]
        .spans()
        .iter()
        .map(|span| span.content())
        .collect();
    let Content::Shape(rect) = elements[0] else {
        panic!("a shape")
    };
    let (primitive, placement) = rect.primitive_frame().expect("a live rectangle");
    assert_eq!(
        primitive,
        flare_document::Primitive::Rect {
            w: 120.0,
            h: 80.0,
            radii: [0.0; 4]
        }
    );
    assert!(
        (placement.translation.x - 200.0).abs() < 1e-9
            && (placement.translation.y - 100.0).abs() < 1e-9
    );

    let Content::Shape(oval) = elements[1] else {
        panic!("a shape")
    };
    let (primitive, _) = oval.primitive_frame().expect("a live oval part");
    assert_eq!(
        primitive,
        flare_document::Primitive::Oval {
            w: 60.0,
            h: 40.0,
            start: 0.0,
            end: 90.0,
            inner: 0.0,
            closed: false
        }
    );

    let Content::Shape(changed) = elements[2] else {
        panic!("a shape")
    };
    assert_eq!(
        changed.live_primitive(),
        None,
        "an outline that is not its own is plain"
    );
    assert!(
        has_note(&imported, "does not match"),
        "{:?}",
        notes(&imported)
    );
}

#[test]
fn layer_depth_its_keys_attachment_and_the_camera_come_in() {
    let imported = import("depth.anicraft");
    let layers = imported.document.scenes()[0].timeline().layers();
    let title = layers.iter().find(|l| l.name() == "Title").expect("title");
    assert!(title.is_attached(), "attached to the camera");
    let sky = layers.iter().find(|l| l.name() == "Sky").expect("sky");
    assert_eq!(sky.depth(), 900.0);
    assert_eq!(sky.depth_at(6), 450.0, "keys tween linearly");
    let camera = layers.iter().find(|l| l.is_camera()).expect("camera layer");
    let spans = camera.spans();
    let Content::Camera(first) = spans[0].content() else {
        panic!("a camera keyframe");
    };
    assert_eq!(first.zoom(), 1.0);
    assert_eq!(first.center().as_vec().x, 320.0);
    let Content::Camera(second) = spans[1].content() else {
        panic!("a camera keyframe");
    };
    assert_eq!(second.zoom(), 2.0, "the zoom is the length of the x axis");
    assert!(has_note(&imported, "colour effect is not imported"));
}

#[test]
fn two_depth_keys_on_one_frame_are_reported_and_the_layer_keeps_its_depth() {
    let imported = import("depth_keys_clash.anicraft");
    assert!(
        has_note(&imported, "depth keys are not imported"),
        "{:?}",
        notes(&imported)
    );
    let layers = imported.document.scenes()[0].timeline().layers();
    let sky = layers.iter().find(|l| l.name() == "Sky").expect("sky");
    assert!(sky.depth_keys().is_empty(), "the keys are not kept");
    assert_eq!(sky.depth(), 900.0, "and the layer keeps its one depth");
}

#[test]
fn a_warp_comes_in_with_its_pins_moved_by_the_transform_and_its_outline_as_drawn() {
    // AniCraft keeps the outline as drawn (the rest) and the bent one as the shape's path; Flare
    // keeps the drawn outline and the pins, and bends it when it is drawn. The pins and the rest
    // are moved by the element's transform (here a shift of 100).
    let imported = import("warp.anicraft");
    let layers = imported.document.scenes()[0].timeline().layers();
    let Content::Shape(bent) = layers[0].spans()[0].content() else {
        panic!("a shape")
    };
    let warp = bent.warp().expect("the warp is kept");
    let pins = warp.pins();
    assert_eq!(pins.len(), 2);
    assert_eq!(pins[0].rest().as_vec(), glamx::DVec2::new(100.0, 0.0));
    assert_eq!(pins[1].rest().as_vec(), glamx::DVec2::new(110.0, 10.0));
    assert_eq!(pins[1].at().as_vec(), glamx::DVec2::new(120.0, 10.0));
    // The pin placed on the corner (110, 10) lands exactly on its new place; the pin on (100, 0)
    // stays where it is.
    let drawn = bent.drawn_path();
    let at = |x: f64, y: f64| {
        drawn.iter().any(|s| match s {
            PathSegment::MoveTo(p) | PathSegment::LineTo(p) | PathSegment::CubicTo(_, _, p) => {
                (p.as_vec() - glamx::DVec2::new(x, y)).length() < 1e-6
            }
            PathSegment::Close => false,
        })
    };
    assert!(at(120.0, 10.0), "the pinned corner moved");
    assert!(at(100.0, 0.0), "the unpinned corner stayed");
    assert!(
        has_note(&imported, "Flare's per-point deformation"),
        "{:?}",
        notes(&imported)
    );
}

#[test]
fn a_warp_whose_outline_was_edited_since_is_dropped_and_the_shape_keeps_its_outline() {
    let imported = import("warp.anicraft");
    let layers = imported.document.scenes()[0].timeline().layers();
    let Content::Shape(stale) = layers[1].spans()[0].content() else {
        panic!("a shape")
    };
    assert!(stale.warp().is_none());
    assert!(
        has_note(&imported, "edited since is dropped"),
        "{:?}",
        notes(&imported)
    );
}

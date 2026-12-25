//! The Width tool in the workspace: a drag on a stroke adds a point sized by the pointer, a drag on
//! a handle resizes that point, Delete takes the chosen point away, a preset applies to the stroke
//! as one step, and what is shown while held is what the release commits.
#![allow(clippy::expect_used)]

use super::*;
use flare_document::{PathSegment, ProfilePreset, Stroke};

/// A red 10-wide line from (10, 40) to (110, 40).
fn line_shape() -> Shape {
    let path = vec![
        PathSegment::MoveTo(flare_core::DocumentPoint::new(10.0, 40.0).expect("point")),
        PathSegment::LineTo(flare_core::DocumentPoint::new(110.0, 40.0).expect("point")),
    ];
    Shape::new(ShapeId::new(), path, Rgba8::opaque(200, 0, 0))
        .expect("line")
        .with_stroke(Stroke::new(10.0, Rgba8::opaque(200, 0, 0)).expect("stroke"))
}

/// The stroke on the first layer's first keyframe.
fn stroke_of(ws: &Workspace) -> Option<Stroke> {
    match drawings(ws).first() {
        Some(Content::Shape(shape)) => shape.stroke(),
        _ => None,
    }
}

/// The width points of the first drawing.
fn points_of(ws: &Workspace) -> Vec<(f32, f32, f32)> {
    match drawings(ws).first() {
        Some(Content::Shape(shape)) => shape
            .width()
            .map(|p| p.points().iter().map(|q| (q.t, q.left, q.right)).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// A workspace whose one layer holds the line for its first keyframe, with the Width tool in hand.
fn workspace_with_line() -> Workspace {
    let span = FrameSpan::new(
        0,
        NonZeroU32::new(24).expect("24"),
        Content::Shape(line_shape()),
    );
    let layer = Layer::new(LayerId::new(), "Layer 1", vec![span]).expect("layer");
    let scene = Scene::new(SceneId::new(), "Scene 1", Timeline::new(vec![layer]));
    let rate = FrameRate::new(24, 1).expect("rate");
    let document = Document::new(DocumentId::new(), rate, vec![scene], vec![]).expect("document");
    let mut ws = Workspace::new(document, None);
    ws.interface_size = 1.0;
    ws.set_tool(Tool::Width);
    ws
}

#[test]
fn a_drag_on_the_stroke_adds_a_point_sized_by_the_pointer_in_one_step() {
    let mut ws = workspace_with_line();
    let steps = ws.active().undo_labels().count();
    // The press is on the line at its middle; the pointer goes 15 units above it, which is three
    // half-widths (the stroke is 10 wide, so its half-width is 5).
    ws.begin_drag(Pos2::new(60.0, 40.0));
    ws.update_drag(Pos2::new(60.0, 25.0));
    ws.end_drag();
    let points = points_of(&ws);
    assert_eq!(points.len(), 1, "{points:?}");
    assert!(
        (points[0].0 - 0.5).abs() < 1e-3,
        "at the middle: {points:?}"
    );
    assert!(
        (points[0].1 - 3.0).abs() < 1e-3 && (points[0].2 - 3.0).abs() < 1e-3,
        "sized by the pointer: {points:?}"
    );
    assert_eq!(ws.active().undo_labels().count(), steps + 1, "one step");
    ws.undo();
    assert!(points_of(&ws).is_empty(), "one undo takes the point away");
}

#[test]
fn a_drag_on_a_handle_resizes_that_point_and_delete_takes_it_away() {
    let mut ws = workspace_with_line();
    ws.begin_drag(Pos2::new(60.0, 40.0));
    ws.update_drag(Pos2::new(60.0, 25.0));
    ws.end_drag();
    // The left handle of the point sits three half-widths above the line, at (60, 25).
    ws.begin_drag(Pos2::new(60.0, 25.0));
    ws.update_drag(Pos2::new(60.0, 20.0));
    ws.end_drag();
    let points = points_of(&ws);
    assert!(
        (points[0].1 - 4.0).abs() < 1e-3,
        "the left side is 4 now: {points:?}"
    );
    assert!(
        (points[0].2 - 4.0).abs() < 1e-3,
        "and the right keeps its difference: {points:?}"
    );
    assert!(
        ws.width_remove_selected(),
        "the chosen point is the one dragged"
    );
    assert!(points_of(&ws).is_empty(), "Delete took the point away");
    assert!(stroke_of(&ws).is_some(), "the stroke itself stays");
}

#[test]
fn what_is_shown_while_held_is_not_committed_until_released() {
    let mut ws = workspace_with_line();
    ws.begin_drag(Pos2::new(60.0, 40.0));
    ws.update_drag(Pos2::new(60.0, 25.0));
    let (_, shown) = ws.previewed_document().expect("a preview while held");
    let shown_width = match shown.scenes()[0].timeline().layers()[0]
        .span_at(0)
        .and_then(|s| s.elements().next().cloned())
    {
        Some(Content::Shape(shape)) => shape.width().map(|p| p.at(0.5).0),
        _ => None,
    };
    assert!(
        shown_width.is_some_and(|w| (w - 3.0).abs() < 1e-3),
        "the preview shows the taper: {shown_width:?}"
    );
    assert!(points_of(&ws).is_empty(), "nothing committed while held");
    ws.cancel_drag();
    assert!(
        points_of(&ws).is_empty(),
        "a cancelled drag changes nothing"
    );
}

#[test]
fn a_press_away_from_the_stroke_changes_nothing() {
    let mut ws = workspace_with_line();
    let before = ws.document().clone();
    let steps = ws.active().undo_labels().count();
    ws.begin_drag(Pos2::new(60.0, 200.0));
    ws.update_drag(Pos2::new(60.0, 230.0));
    ws.end_drag();
    assert_eq!(ws.document(), &before);
    assert_eq!(ws.active().undo_labels().count(), steps);
}

#[test]
fn a_preset_applies_to_the_stroke_as_one_step_and_uniform_takes_it_away() {
    let mut ws = workspace_with_line();
    let steps = ws.active().undo_labels().count();
    ws.apply_width_preset(ProfilePreset::TaperBoth);
    assert_eq!(points_of(&ws).len(), 3, "the taper has three points");
    assert_eq!(ws.active().undo_labels().count(), steps + 1);
    ws.apply_width_preset(ProfilePreset::Uniform);
    assert!(points_of(&ws).is_empty());
}

#[test]
fn a_profile_kept_under_a_name_is_applied_to_another_stroke_and_forgotten_again() {
    let mut ws = workspace_with_line();
    ws.apply_width_preset(ProfilePreset::Bulge);
    ws.save_width_profile("  Puffy ");
    assert_eq!(ws.width_profiles.len(), 1, "one profile kept");
    assert_eq!(ws.width_profiles[0].name, "Puffy");
    // The saved profile is in the preferences, so it comes back with a restored session.
    let json = ws.preferences_json().expect("json");
    let mut again = workspace_with_line();
    again.restore_preferences(&json).expect("restores");
    assert_eq!(again.width_profiles, ws.width_profiles);
    // Another stroke (a fresh line) takes it as one step, and the points are the saved ones.
    let mut other = workspace_with_line();
    other.width_profiles = ws.width_profiles.clone();
    other.apply_saved_width_profile("Puffy");
    assert_eq!(points_of(&other).len(), 3, "the bulge has three points");
    // A name that is not kept changes nothing; forgetting removes it.
    other.apply_saved_width_profile("Nope");
    assert_eq!(points_of(&other).len(), 3);
    other.width_profiles = flare_tools::width::saved::without_saved(&other.width_profiles, "Puffy");
    assert!(other.width_profiles.is_empty());
}

#[test]
fn a_stroke_without_a_profile_cannot_be_saved_and_a_name_is_needed() {
    let mut ws = workspace_with_line();
    ws.save_width_profile("Plain");
    assert!(
        ws.width_profiles.is_empty(),
        "a uniform stroke has no profile to keep"
    );
    ws.apply_width_preset(ProfilePreset::Pinch);
    ws.save_width_profile("   ");
    assert!(ws.width_profiles.is_empty(), "an empty name is refused");
}

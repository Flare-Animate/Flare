//! Workspaces set up for the tests: shapes drawn, lines selected, spans laid out.

use super::*;

/// Two rectangles side by side on separate layers; returns the workspace.
pub(super) fn two_rectangles() -> Workspace {
    let mut ws = workspace();
    for (a, b) in [((10.0, 10.0), (50.0, 50.0)), ((100.0, 10.0), (140.0, 50.0))] {
        ws.set_tool(Tool::Rectangle);
        ws.begin_drag(Pos2::new(a.0, a.1));
        ws.update_drag(Pos2::new(b.0, b.1));
        ws.end_drag();
    }
    ws.set_tool(Tool::Select);
    ws
}

/// Like [`two_rectangles`], but the second goes into a layer of its own below the first.
pub(super) fn two_rectangles_on_two_layers() -> Workspace {
    let mut ws = workspace();
    for (index, (a, b)) in [((10.0, 10.0), (50.0, 50.0)), ((100.0, 10.0), (140.0, 50.0))]
        .into_iter()
        .enumerate()
    {
        if index == 1 {
            // A new layer goes above the active one: put it under, so the first is on top.
            ws.add_layer();
            ws.move_active_layer(1);
        }
        ws.set_tool(Tool::Rectangle);
        ws.begin_drag(Pos2::new(a.0, a.1));
        ws.update_drag(Pos2::new(b.0, b.1));
        ws.end_drag();
    }
    ws.set_tool(Tool::Select);
    ws
}

pub(super) fn rect_x(ws: &Workspace, layer: usize) -> f32 {
    let Some(Content::Shape(shape)) = drawings(ws).get(layer - 1).cloned() else {
        panic!("a shape expected")
    };
    let shape = &shape;
    ops::shape_bounds(shape).expect("bounds").min.x
}

pub(super) fn selected_shape(ws: &Workspace) -> Shape {
    let scene = ws.scene_id().expect("scene");
    match ops::find_element(ws.document(), scene, ws.selected.expect("selected")).expect("element")
    {
        Content::Shape(shape) => shape.clone(),
        _ => panic!("a shape expected"),
    }
}

pub(super) fn endpoints(shape: &Shape) -> Vec<(f64, f64)> {
    shape
        .path()
        .iter()
        .filter_map(|s| match s {
            flare_document::PathSegment::MoveTo(p) | flare_document::PathSegment::LineTo(p) => {
                Some((p.as_vec().x, p.as_vec().y))
            }
            _ => None,
        })
        .collect()
}

/// A selected line from (10, 10) to (50, 30), which is not symmetric under flips.
pub(super) fn line_selected() -> Workspace {
    let mut ws = workspace();
    ws.set_tool(Tool::Line);
    ws.begin_drag(Pos2::new(10.0, 10.0));
    ws.update_drag(Pos2::new(50.0, 30.0));
    ws.end_drag();
    ws.set_tool(Tool::Select);
    // Strokes are not hit-testable on this branch, so select the new layer's span directly.
    let layer = ws.current_layer.expect("the line's layer");
    ws.selected = Some(SpanRef {
        layer,
        start: 0,
        element: 0,
    });
    ws
}

/// One layer holding spans at 0..3 and 6..8, for timeline drags.
pub(super) fn spans_workspace() -> (Workspace, LayerId) {
    let id = LayerId::new();
    let span = |start: u32, len: u32| {
        FrameSpan::new(
            start,
            NonZeroU32::new(len).expect("nonzero"),
            Content::Empty,
        )
    };
    let layer = Layer::new(id, "L", vec![span(0, 3), span(6, 2)]).expect("layer");
    let scene = Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]));
    let rate = FrameRate::new(24, 1).expect("rate");
    let doc = Document::new(DocumentId::new(), rate, vec![scene], vec![]).expect("doc");
    (Workspace::new(doc, None), id)
}

pub(super) fn active_spans_of(ws: &Workspace, id: LayerId) -> Vec<(u32, u32)> {
    ws.layer(id)
        .expect("layer")
        .spans()
        .iter()
        .map(|s| (s.start(), s.duration().get()))
        .collect()
}

/// A shape held for 24 frames, plus a second layer that appears only at frame 12.
pub(super) fn held_then_changing() -> Workspace {
    let mut ws = workspace();
    ws.commit_rectangle(Pos2::new(10.0, 10.0), Pos2::new(60.0, 60.0));
    let layer = ws.current_layer.expect("layer");
    ws.set_frame(12);
    ws.current_layer = Some(layer);
    ws.frame_edit(FrameOp::InsertKeyframe);
    ws.set_frame(0);
    ws
}

/// A selected 100 x 50 rectangle at (10, 10), center (60, 35), for rotate and skew drags.
pub(super) fn wide_rectangle_selected() -> Workspace {
    let mut ws = workspace();
    ws.commit_rectangle(Pos2::new(10.0, 10.0), Pos2::new(110.0, 60.0));
    ws.set_tool(Tool::Select);
    let layer = ws.current_layer.expect("layer");
    ws.selected = Some(SpanRef {
        layer,
        start: 0,
        element: 0,
    });
    ws
}

/// A rectangle that lasts 12 frames, then a second exposure from frame 12.
pub(super) fn two_exposures() -> (Workspace, LayerId) {
    let ws = held_then_changing();
    let layer = ws.current_layer.expect("layer");
    (ws, layer)
}

pub(super) fn layer_spans(ws: &Workspace, id: LayerId) -> Vec<(u32, u32)> {
    ws.layer(id)
        .expect("layer")
        .spans()
        .iter()
        .map(|s| (s.start(), s.duration().get()))
        .collect()
}

//! The fill controls on the selected shape: a radial gradient with stops, and a library picture,
//! each given to the shape as one undo step, and refused cases that change nothing.

use super::paint_tools::at_full_size;
use super::*;
use flare_core::BitmapId;
use flare_document::{Bitmap, GradientKind, Spread};

const BLUE: Color32 = Color32::from_rgb(20, 40, 200);
const GREEN: Color32 = Color32::from_rgb(0, 255, 0);

fn selected_rect(ws: &mut Workspace) {
    rect(ws);
    ws.set_tool(Tool::Select);
    ws.select_all();
    assert!(ws.selected.is_some(), "the rectangle is selected");
}

#[test]
fn a_radial_gradient_with_a_middle_stop_is_applied_to_the_selected_shape_and_undone() {
    let mut ws = at_full_size();
    selected_rect(&mut ws);
    ws.paint.fill = BLUE;
    ws.paint.gradient_enabled = true;
    ws.paint.gradient_radial = true;
    ws.paint.gradient_spread = Spread::Reflect;
    ws.paint.gradient_inner = vec![(0.5, GREEN)];
    ws.paint.gradient_end = Color32::WHITE;
    ws.apply_gradient_to_shape(ws.selected.expect("selected"));
    let gradient = selected_shape(&ws).gradient().expect("a gradient");
    assert_eq!(gradient.kind(), GradientKind::Radial);
    assert_eq!(gradient.spread(), Spread::Reflect);
    assert_eq!(gradient.stops().len(), 3);
    assert_eq!(gradient.stops()[1].color(), Rgba8::opaque(0, 255, 0));
    ws.undo();
    assert!(
        selected_shape(&ws).gradient().is_none(),
        "one undo step takes the gradient off"
    );
}

#[test]
fn a_picture_from_the_library_is_applied_tiled_and_one_is_needed_first() {
    let mut ws = at_full_size();
    selected_rect(&mut ws);
    let picture = Bitmap::new(BitmapId::new(), "tile", 4, 4, vec![255; 64]).expect("bitmap");
    let id = picture.id();
    ws.active_mut()
        .apply([flare_commands::Command::AddBitmap(picture)])
        .expect("the picture joins the library");
    // No picture chosen: nothing changes, and the panel says which step is missing.
    let at = ws.selected.expect("selected");
    ws.apply_picture_to_shape(at);
    assert!(selected_shape(&ws).bitmap_fill().is_none());
    ws.paint.picture = Some(id);
    ws.paint.picture_tiled = true;
    ws.apply_picture_to_shape(at);
    let fill = selected_shape(&ws).bitmap_fill().expect("a bitmap fill");
    assert_eq!((fill.bitmap(), fill.tiled()), (id, true));
    ws.undo();
    assert!(selected_shape(&ws).bitmap_fill().is_none());
}

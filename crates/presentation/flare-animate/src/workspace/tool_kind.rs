//! The tools of the strip, as the workspace tells them apart.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Rectangle,
    Ellipse,
    /// Drag out a box to draw a Rectangle Primitive: its corner radii stay editable by handles and
    /// in Properties.
    RectanglePrimitive,
    /// Drag out a box to draw an Oval Primitive: its angles and inner radius stay editable.
    OvalPrimitive,
    Line,
    Pen,
    /// Click the stage, type, and place: the text becomes ordinary shapes.
    Text,
    /// Drag to pan the stage.
    Hand,
    /// Drag to turn the view of the stage; the document does not change.
    RotateView,
    /// Click to zoom in, Alt-click to zoom out.
    Zoom,
    /// Click a shape to take its fill (Shift: its stroke) as the current color.
    Eyedropper,
    /// Click a shape to give it the current fill.
    Bucket,
    /// Click a shape to give it the current stroke.
    InkBottle,
    /// Drag to erase with the eraser picked in its list: rubbing out what it passes over (with
    /// Faucet, clicking deletes a shape), or a vector eraser taking lines by the piece or whole.
    Eraser,
    /// Drag from the center out: a regular polygon, or a star.
    PolyStar,
    /// Click the corners of an outline; closing it makes one shape in the fill and stroke.
    Polygon,
    /// Drag a freehand loop around shapes to select them.
    Lasso,
    /// Click the corners of a loop around shapes to select them.
    PolygonLasso,
    /// Click a bitmap to pick the pixels of a color like the one clicked.
    MagicWand,
    /// Drag to move the scene's camera; its controls are in Properties.
    Camera,
    /// Drag from one symbol instance to another to link them with a bone.
    Bone,
    /// Select a shape, then drag its points to reshape it.
    Subselection,
    /// Drag near a line or shape and it bends to follow, most where the drag started.
    Magnet,
    /// Click a shape or bitmap to pin it, drag a pin to bend the element, Delete takes a pin away.
    AssetWarp,
    /// Click a shape with a gradient or picture fill, then drag its handles to move the fill.
    GradientTransform,
    /// Click an outline to put a point there.
    AddAnchor,
    /// Click a point to take it out of the outline.
    DeleteAnchor,
    /// Click a smooth point to make it a corner; drag from a corner to make it smooth.
    ConvertAnchor,
    /// Select, then scale, rotate or skew by the handles around the selection.
    FreeTransform,
    /// Drag to draw a smoothed line in the stroke color and width.
    Pencil,
    /// Drag to lay a variable-width line in the stroke color: its width follows the pen's
    /// pressure, and the Width tool reshapes it afterwards.
    PaintBrush,
    /// Drag to paint a thick round stroke in the fill color.
    Brush,
    /// Drag to read the distance and angle between two points.
    Ruler,
    /// Click to set the axis that symmetric drawing and mirror copies use.
    Mirror,
    /// Drag over a bitmap to soften it.
    Blur,
    /// Drag over a bitmap to push its colors along.
    Smudge,
    /// Asset Warp: click artwork to put a grid on it, then drag the grid's points to bend it,
    /// for squash and stretch; the drawing stays vector.
    Warp,
    /// Click artwork to put a bend line through it, then drag the line's points: it follows like
    /// a rubber hose.
    BendLine,
    /// Shows the width points of a stroke: drag a handle to make the stroke wider or narrower
    /// there, drag the stroke to add a point, Delete takes the chosen point away.
    Width,
}

impl Tool {
    /// The deforming tool a menu action picks: Bend Line for its own action, else Asset Warp.
    pub fn warp(action: flare_menubar::MenuAction) -> Self {
        if action == flare_menubar::MenuAction::ToolBendLine {
            Self::BendLine
        } else {
            Self::Warp
        }
    }

    /// The tools that only change how the stage is looked at (pan, turn, zoom). Picking one lets
    /// go of the selection, and they never pick anything: getting round the stage should not
    /// leave a box over the drawing.
    pub fn only_views(self) -> bool {
        matches!(self, Self::Hand | Self::RotateView | Self::Zoom)
    }

    /// The tools that draw new shapes or strokes, as Discord's status calls them "Drawing".
    pub fn draws(self) -> bool {
        matches!(
            self,
            Self::Rectangle
                | Self::Ellipse
                | Self::RectanglePrimitive
                | Self::OvalPrimitive
                | Self::Line
                | Self::Pen
                | Self::Text
                | Self::PolyStar
                | Self::Polygon
                | Self::Pencil
                | Self::Brush
        )
    }
}

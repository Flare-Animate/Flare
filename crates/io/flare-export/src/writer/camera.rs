//! The camera layer: a `layerType="camera"` layer whose keyframes each hold a `__Camera__` instance.

use flare_document::Camera;

use super::*;

/// The symbol Animate names its camera by. It is built into Animate and is not in the library.
pub(super) const CAMERA_SYMBOL: &str = "__Camera__";

/// One camera keyframe: the instance Animate keeps for the camera. Its translation is the point
/// of the scene the camera looks at (the stage centre when it is at rest), and its scale is the
/// reciprocal of the zoom, since a larger camera rectangle shows more of the scene.
pub(super) fn write_camera(out: &mut Xml, camera: &Camera) {
    let scale = 1.0 / camera.zoom();
    let (sin, cos) = camera.rotation().sin_cos();
    let centre = camera.center().as_vec();
    out.open(
        "DOMSymbolInstance",
        [
            a("libraryItemName", CAMERA_SYMBOL),
            a("name", "___camera___instance"),
            a("isVisible", "false"),
        ],
    );
    out.open("matrix", []);
    out.empty(
        "Matrix",
        [
            a("a", precise(scale * cos)),
            a("b", precise(scale * sin)),
            a("c", precise(-scale * sin)),
            a("d", precise(scale * cos)),
            a("tx", num(centre.x)),
            a("ty", num(centre.y)),
        ],
    );
    out.close("matrix");
    out.open("transformationPoint", []);
    out.empty("Point", [a("x", "0"), a("y", "0")]);
    out.close("transformationPoint");
    out.close("DOMSymbolInstance");
}

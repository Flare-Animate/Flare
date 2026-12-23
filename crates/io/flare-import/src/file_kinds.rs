//! Which files Flare opens and which it imports, going by their names.

use std::path::Path;

/// The file extensions Flare opens itself, and the ones it imports as a new project. Only formats
/// an importer reads belong here: the operating system offers Flare every file of these kinds
/// (`scripts/tests/test_associations.py` checks the bundle, desktop entry and installer agree).
/// OpenToonz (`.tnz`, `.tpl`, `.plt`, `.tlv`, `.pli`), Moho, BVH, FlipaClip and Flipnote files
/// come back here with their importers.
pub const PROJECT_EXTENSIONS: [&str; 1] = ["flare"];
pub const IMPORT_EXTENSIONS: [&str; 54] = [
    "fla",
    "anicraft",
    "xfl",
    "svg",
    "png",
    "jpg",
    "jpeg",
    "bmp",
    "tga",
    "tif",
    "tiff",
    "webp",
    "ico",
    "qoi",
    "pnm",
    "pbm",
    "pgm",
    "pam",
    "hdr",
    "exr",
    "dds",
    "psd",
    "mp4",
    "mov",
    "avi",
    "mkv",
    "webm",
    "mpeg",
    "mpg",
    "flv",
    "f4v",
    "f4p",
    "gif",
    "swf",
    "spl",
    "swt",
    "swc",
    "flp",
    "bvh",
    "fc",
    "ppm",
    "kwz",
    "tnz",
    "tpl",
    "plt",
    "tlv",
    "pli",
    "moho",
    "anime",
    "mohoproj",
    "animeproj",
    "anme",
    "wick",
    "xstage",
];

/// The file inside an XFL folder that is the document. A person who has only the folder, with no
/// `.xfl` beside it, picks this one.
pub const XFL_DOCUMENT_FILE: &str = "DOMDocument.xml";

/// Whether `path` is an XFL folder's document file.
pub fn is_xfl_document(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case(XFL_DOCUMENT_FILE))
}

/// What to do with a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    /// A Flare project: open it.
    Project,
    /// An Animate project (`.fla`, `.xfl` or an XFL folder), a Flash movie (`.swf`) or a ZIP wrapper
    /// containing one `.fla`: import it as a new project.
    Import,
}

/// What `path` is, going by its name, or `is_dir` for a folder. `None` for anything else.
pub fn classify(path: &Path, is_dir: bool) -> Option<PathKind> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if PROJECT_EXTENSIONS.contains(&extension.as_str()) {
        Some(PathKind::Project)
    } else if IMPORT_EXTENSIONS.contains(&extension.as_str())
        // Accept ZIP wrappers without advertising all ZIP archives as Flare-associated files.
        || extension == "zip"
        || is_xfl_document(path)
        || crate::foreign_kind(path).is_some()
    {
        Some(PathKind::Import)
    } else {
        // An XFL project is a folder, which can have any name.
        is_dir.then_some(PathKind::Import)
    }
}

/// Formats people meet beside Flash and Toonz files, which Flare does not import, with the reason
/// the refusal names. Anything else gets the generic message.
const UNSUPPORTED: [(&str, &str); 28] = [
    (
        "as",
        "an ActionScript source file (.as) holds code, not an animation; open the .fla or .swf it belongs to",
    ),
    (
        "as2",
        "an ActionScript 2 source file (.as2) holds code, not an animation; open the .fla or .swf it belongs to",
    ),
    (
        "as3",
        "an ActionScript 3 source file (.as3) holds code, not an animation; open the .fla or .swf it belongs to",
    ),
    (
        "abc",
        "an ActionScript bytecode file (.abc) is code for the Flash virtual machines, which Flare keeps as data and does not run; open the .swf it was compiled from",
    ),
    (
        "asc",
        "a Server-Side ActionScript file (.asc) runs on Flash Media Server, not in a movie or an animation",
    ),
    (
        "aso",
        "an .aso file is the Flash IDE's cache of compiled ActionScript, rebuilt from the .as sources it was made from",
    ),
    (
        "swd",
        "a .swd file is a Flash debugging file made beside a .swf; open the .swf",
    ),
    (
        "amf",
        "AMF (.amf) carries ActionScript messages between Flash Player and a server, not an animation",
    ),
    (
        "jsfl",
        "a JSFL script (.jsfl) runs inside Animate and is not an animation",
    ),
    (
        "zxp",
        "a Flash extension package (.zxp) is a signed ZIP of an Animate panel or plugin, not an animation; install or unpack it beside Animate",
    ),
    (
        "mxp",
        "an Adobe extension package (.mxp) installs a panel or plugin into Animate, not an animation",
    ),
    (
        "ane",
        "a native extension (.ane) is compiled code a Flash runtime loads, not an animation; open the .swf or .fla it is used in",
    ),
    (
        "sol",
        "a Flash shared object (.sol) holds saved data, not an animation",
    ),
    (
        "f4a",
        "an .f4a file is audio-only Flash media with no frames to import as a movie; a sound comes in through sound import (WAV, MP3, Ogg, FLAC)",
    ),
    (
        "f4b",
        "an .f4b file is audio-only Flash media with no frames to import as a movie; a sound comes in through sound import (WAV, MP3, Ogg, FLAC)",
    ),
    (
        "f4f",
        "an .f4f file is one fragment of an Adobe HTTP Dynamic Stream, not a whole movie",
    ),
    (
        "f4m",
        "an .f4m file is a Flash HTTP Dynamic Stream manifest, not a movie",
    ),
    (
        "tnx",
        "the OpenToonz .tnx format is not read; open the .tnz scene instead",
    ),
    (
        "ai",
        "an Illustrator file (.ai) is Adobe's PDF-based artwork; in Illustrator use Save As and choose SVG, which Flare imports",
    ),
    (
        "aep",
        "an After Effects project (.aep) is Adobe's binary project file; render a PNG sequence or a movie from After Effects and import that",
    ),
    (
        "tvpp",
        "a TVPaint project (.tvpp) is TVPaint's binary project file; export a PNG or PSD sequence, or JSON with its images, from TVPaint and import that",
    ),
    (
        "tvp",
        "the older TVPaint .tvp project is TVPaint's binary project file; export a PNG or PSD sequence from TVPaint and import that",
    ),
    (
        "clip",
        "a Clip Studio Paint file (.clip) keeps its layers in a database of proprietary drawing data; export a PSD or a PNG sequence from Clip Studio Paint and import that",
    ),
    (
        "blend",
        "a Blender file (.blend) is a 3D scene, which Flare does not read; render a PNG sequence or export glTF (not read yet) from Blender",
    ),
    (
        "puppet",
        "a Character Animator puppet (.puppet) is Adobe's self-contained puppet; export a PNG sequence from Character Animator, or import the artwork's PSD or SVG",
    ),
    (
        "chproj",
        "a Character Animator project (.chproj) is Adobe's scene file; export a PNG sequence from Character Animator and import that",
    ),
    (
        "vbd",
        "a Harmony compact scene (.vbd) is not read; open it in Harmony and save a regular .xstage scene",
    ),
    (
        "xstage~",
        "a .xstage~ file is Harmony's backup of a scene; open the .xstage beside it",
    ),
];

/// Why `path` is not imported, for a name Flare knows and does not read. `None` when the name
/// is not one of those (the caller then says the file is not a kind it opens).
pub fn unsupported_reason(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    UNSUPPORTED
        .iter()
        .find(|(ext, _)| *ext == extension)
        .map(|(_, reason)| *reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_unsupported_kind_names_its_reason_and_others_do_not() {
        for name in [
            "a.as",
            "a.AS2",
            "a.as3",
            "a.abc",
            "a.asc",
            "a.aso",
            "a.swd",
            "a.amf",
            "a.jsfl",
            "a.zxp",
            "a.mxp",
            "a.ane",
            "a.sol",
            "a.f4a",
            "a.f4b",
            "a.f4f",
            "a.f4m",
            "a.tnx",
            "a.ai",
            "a.aep",
            "a.tvpp",
            "a.tvp",
            "a.clip",
            "a.blend",
            "a.puppet",
            "a.chproj",
            "a.vbd",
            "a.xstage~",
        ] {
            let reason = unsupported_reason(Path::new(name));
            assert!(reason.is_some_and(|r| !r.is_empty()), "{name}");
        }
        assert_eq!(unsupported_reason(Path::new("a.fla")), None);
        assert_eq!(unsupported_reason(Path::new("a.txt")), None);
        assert_eq!(unsupported_reason(Path::new("a")), None);
    }

    #[test]
    fn paths_are_told_apart_by_extension_in_any_case_and_folders_are_xfl() {
        let kind = |name: &str, dir: bool| classify(Path::new(name), dir);
        assert_eq!(kind("a.flare", false), Some(PathKind::Project));
        assert_eq!(kind("A.FLARE", false), Some(PathKind::Project));
        assert_eq!(kind("a.fla", false), Some(PathKind::Import));
        assert_eq!(kind("a.SWF", false), Some(PathKind::Import));
        assert_eq!(kind("a.XFL", false), Some(PathKind::Import));
        assert_eq!(kind("wrapper.zip", false), Some(PathKind::Import));
        // Formats no importer reads are not claimed, so the system never offers them to Flare.
        for name in ["a.fcp", "a.tzu", "a.mh", "a.mohobackup", "a.ani"] {
            assert_eq!(kind(name, false), None, "{name}");
        }
        for name in [
            "a.fla",
            "a.swf",
            "a.SPL",
            "a.swt",
            "a.swc",
            "a.flp",
            "a.f4v",
            "a.F4P",
            "a.bvh",
            "a.fc",
            "a.ppm",
            "a.kwz",
            "a.tnz",
            "a.tpl",
            "a.plt",
            "a.tlv",
            "a.pli",
            "a.moho",
            "a.anime",
            "a.mohoproj",
            "a.animeproj",
            "a.anme",
            "a.wick",
            "a.xstage",
        ] {
            assert_eq!(kind(name, false), Some(PathKind::Import), "{name}");
        }
        assert_eq!(
            kind("MyProject", true),
            Some(PathKind::Import),
            "an XFL folder has any name"
        );
        assert_eq!(
            kind("MyProject/DOMDocument.xml", false),
            Some(PathKind::Import),
            "an XFL folder's document opens that folder"
        );
        assert_eq!(
            kind("MyProject/domdocument.XML", false),
            Some(PathKind::Import)
        );
        assert_eq!(kind("notes.xml", false), None);
        assert_eq!(kind("a.png", false), Some(PathKind::Import));
        assert_eq!(kind("a.jpg", false), Some(PathKind::Import));
        assert_eq!(kind("a.JPEG", false), Some(PathKind::Import));
        assert_eq!(kind("a.bmp", false), Some(PathKind::Import));
        assert_eq!(kind("a.TGA", false), Some(PathKind::Import));
        for name in [
            "a.tif", "a.TIFF", "a.webp", "a.ico", "a.qoi", "a.pnm", "a.pam", "a.hdr", "a.exr",
            "a.dds", "a.psd", "a.mp4", "a.MOV", "a.avi", "a.mkv", "a.webm", "a.mpeg", "a.mpg",
            "a.flv",
        ] {
            assert_eq!(kind(name, false), Some(PathKind::Import), "{name}");
        }
        assert_eq!(kind("a", false), None);
        assert_eq!(kind("a.flare.txt", false), None);
    }
}

//! Slow desktop work that runs on a thread of its own and reports back through a callback, so
//! the window never waits for it.

use std::io;
use std::path::PathBuf;

use flare_document::Document;
pub use flare_publish::{Html5Options, PublishOptions};
pub use flare_ruffle::{TestMovie, TestMovieError};
pub use flare_runtime::Backdrop;

fn spawn(name: &str, job: impl FnOnce() + Send + 'static) -> io::Result<()> {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(job)
        .map(|_| ())
}

/// Downloads the Google Fonts family `family` (or reads it from where downloaded fonts are kept)
/// for text that names it. `done` gets the family and its files, or why they could not be had.
pub fn download_font(
    family: String,
    done: impl FnOnce(String, Result<Vec<Vec<u8>>, String>) + Send + 'static,
) -> io::Result<()> {
    spawn("flare-font-download", move || {
        let cache = crate::dirs::font_cache_dir().map(flare_webfonts::Cache::new);
        let result = flare_webfonts::Downloader::new(cache).fetch(&family);
        done(family, result);
    })
}

/// The endings a still picture is written with (`png`, `jpg`, ..., `psd`), the Export Image
/// dialog's list.
pub const IMAGE_ENDINGS: [&str; 15] = flare_runtime::STILL_ENDINGS;

/// The endings a movie is written with: an animated GIF, MP4, QuickTime, and the rest of
/// [`OTHER_MOVIE_ENDINGS`].
pub const MOVIE_ENDINGS: [&str; 11] = [
    "gif", "mp4", "mov", "apng", "webp", "webm", "mkv", "avi", "mpg", "mpeg", "flv",
];

/// The movie endings the Export Movie dialog's last filter offers: an APNG, an animated WebP and
/// the containers ffmpeg writes (which need ffmpeg on the computer).
pub const OTHER_MOVIE_ENDINGS: [&str; 8] =
    ["apng", "webp", "webm", "mkv", "avi", "mpg", "mpeg", "flv"];

/// Writes one frame to `path` in the format its ending names (a PNG when it has none), over
/// `backdrop`. `done` gets the outcome, worded for the person. An ending that is no still
/// format is refused, and the file is written only once the frame is encoded.
pub fn export_image(
    document: Document,
    frame: u32,
    path: PathBuf,
    backdrop: Backdrop,
    done: impl FnOnce(Result<(), String>) + Send + 'static,
) -> io::Result<()> {
    spawn("flare-export-image", move || {
        done(write_image(&document, frame, &path, backdrop));
    })
}

/// [`export_image`] on the calling thread. A file that exists is replaced, as the save dialog
/// has asked the person first.
pub fn write_image(
    document: &Document,
    frame: u32,
    path: &std::path::Path,
    backdrop: Backdrop,
) -> Result<(), String> {
    let ending = path.extension().map_or_else(
        || "png".to_owned(),
        |e| e.to_string_lossy().to_ascii_lowercase(),
    );
    if !flare_runtime::is_still_ending(&ending) {
        return Err(format!(
            "A picture is written as .png, .jpg or the other still formats, not .{ending}"
        ));
    }
    let bytes = flare_runtime::picture_bytes(document, frame, &ending, backdrop)?;
    std::fs::write(path, bytes).map_err(|e| format!("Cannot write the image: {e}"))
}

/// Writes the whole animation as the movie `path` names by its ending: an animated GIF (`.gif`),
/// an APNG (`.apng`), an MP4 video (`.mp4`), a QuickTime movie (`.mov`) or a movie ffmpeg writes
/// (`.webm`, `.mkv`, `.avi`, `.mpg`, `.flv`, which needs ffmpeg on the computer), the video ones
/// with the sound. A name with
/// no ending is a GIF, as Export Movie wrote before it had a choice. Over a transparent
/// `backdrop` the GIF is see-through, the QuickTime movie is ProRes 4444 made by ffmpeg, and an
/// MP4 is refused. Never overwrites; the file appears only when complete.
pub fn export_movie(
    document: Document,
    path: PathBuf,
    backdrop: Backdrop,
    done: impl FnOnce(Result<(), String>) + Send + 'static,
) -> io::Result<()> {
    spawn("flare-export-movie", move || {
        done(write_movie(&document, &path, backdrop));
    })
}

/// [`export_movie`] on the calling thread.
pub fn write_movie(
    document: &Document,
    path: &std::path::Path,
    backdrop: Backdrop,
) -> Result<(), String> {
    let ending = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase());
    match ending.as_deref() {
        None => write_gif(document, &path.with_extension("gif"), backdrop),
        Some("gif") => write_gif(document, path, backdrop),
        Some("apng") => write_new(path, &flare_runtime::apng_bytes(document, backdrop)?),
        Some("webp") => write_new(
            path,
            &flare_runtime::animated_webp_bytes(document, backdrop)?,
        ),
        Some("mp4") => flare_video::write_mp4_over(document, path, backdrop),
        Some("mov") => flare_video::write_mov_over(document, path, backdrop),
        Some(other) => match flare_ffmpeg::CONTAINERS
            .iter()
            .find(|c| c.extension == other || (other == "mpeg" && c.id == "mpeg"))
        {
            Some(container) => flare_video::write_with_ffmpeg(document, path, container, backdrop),
            None => Err(format!(
                "A movie is written as {}, not .{other}",
                MOVIE_ENDINGS.map(|e| format!(".{e}")).join(", ")
            )),
        },
    }
}

/// Renders `document` as a GIF over `backdrop` into `path`. Never overwrites; the file appears
/// only when it is complete.
fn write_gif(
    document: &Document,
    path: &std::path::Path,
    backdrop: Backdrop,
) -> Result<(), String> {
    // Asked before every frame is drawn, not only when the file is about to be written.
    if path.exists() {
        return Err(format!("{} already exists", path.display()));
    }
    write_new(path, &flare_runtime::gif_bytes(document, backdrop)?)
}

/// Writes `bytes` to a file that does not exist yet: the file appears only when complete, and an
/// existing one is never replaced.
fn write_new(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    if path.exists() {
        return Err(format!("{} already exists", path.display()));
    }
    let directory = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    let mut staged = tempfile::NamedTempFile::new_in(directory)
        .map_err(|e| format!("Cannot write the file: {e}"))?;
    std::io::Write::write_all(&mut staged, bytes)
        .map_err(|e| format!("Cannot write the file: {e}"))?;
    staged.persist_noclobber(path).map(|_| ()).map_err(|e| {
        if e.error.kind() == io::ErrorKind::AlreadyExists {
            format!("{} already exists", path.display())
        } else {
            format!("Cannot write the file: {}", e.error)
        }
    })
}

/// Writes the project as a `.fla` Animate can open, on a thread. Never overwrites.
pub fn export_fla(
    document: Document,
    path: PathBuf,
    done: impl FnOnce(Result<(), String>) + Send + 'static,
) -> io::Result<()> {
    spawn("flare-export-fla", move || {
        let result = flare_export::export_xfl(&document)
            .and_then(|output| flare_export::fla_bytes(&output))
            .map_err(|e| e.to_string())
            .and_then(|bytes| write_new(&path, &bytes));
        done(result);
    })
}

/// Writes the frame on show as an SVG picture over `backdrop`, on a thread. Never overwrites.
pub fn export_svg(
    document: Document,
    frame: u32,
    path: PathBuf,
    backdrop: Backdrop,
    done: impl FnOnce(Result<(), String>) + Send + 'static,
) -> io::Result<()> {
    spawn("flare-export-svg", move || {
        let result = flare_runtime::svg_export(&document, frame, backdrop)
            .and_then(|svg| write_new(&path, svg.text.as_bytes()));
        done(result);
    })
}

/// Writes every frame of the first scene as a sprite sheet picture at `path` (a PNG) and its JSON
/// atlas beside it (the same name, `.json`), on a thread. Both are written only once the whole
/// sheet is made; a file that exists is replaced, as the save dialog has asked the person.
pub fn export_sprites(
    document: Document,
    path: PathBuf,
    done: impl FnOnce(Result<(), String>) + Send + 'static,
) -> io::Result<()> {
    spawn("flare-export-sprites", move || {
        done(write_sprites(&document, &path));
    })
}

/// [`export_sprites`] on the calling thread.
pub fn write_sprites(document: &Document, path: &std::path::Path) -> Result<(), String> {
    let png = path.with_extension("png");
    let name = png.file_name().map_or_else(
        || "sprites.png".to_owned(),
        |n| n.to_string_lossy().into_owned(),
    );
    let sheet = flare_runtime::sprite_sheet(document, 0, None, None, &name)?;
    std::fs::write(&png, &sheet.png).map_err(|e| format!("Cannot write the sprite sheet: {e}"))?;
    std::fs::write(png.with_extension("json"), sheet.json.as_bytes())
        .map_err(|e| format!("Cannot write the atlas: {e}"))
}

/// What to publish: each format that is present is written, beside the others.
#[derive(Clone, Debug)]
pub struct PublishPlan {
    pub swf: Option<PublishOptions>,
    pub html5: Option<Html5Options>,
    /// Also write an animated GIF.
    pub gif: bool,
    /// Also write an MP4 video.
    pub mp4: bool,
    /// Also write a QuickTime movie.
    pub mov: bool,
    /// What the GIF and the videos show where nothing is drawn. The Flash movie and the HTML5
    /// page always have the stage colour.
    pub backdrop: Backdrop,
}

/// The name a published file shares with its siblings: `path` without a `.swf` or `.html`
/// ending, which a person may well have typed.
fn publish_stem(path: &std::path::Path) -> String {
    let name = path
        .file_name()
        .map_or_else(|| "movie".to_owned(), |n| n.to_string_lossy().into_owned());
    let lower = name.to_ascii_lowercase();
    for ending in [".swf", ".html", ".htm", ".gif", ".mp4", ".mov"] {
        if lower.ends_with(ending) {
            return name[..name.len() - ending.len()].to_owned();
        }
    }
    name
}

/// Publishes the formats in `plan` next to `path` (`<name>.swf`, `<name>.html`, `<name>.gif`,
/// `<name>.mp4`, `<name>.mov`) on a thread.
/// Never overwrites; each file appears only when complete. The first failure is reported, but
/// the other formats are still tried.
pub fn publish(
    document: Document,
    path: PathBuf,
    plan: PublishPlan,
    done: impl FnOnce(Result<(), String>) + Send + 'static,
) -> io::Result<()> {
    spawn("flare-publish", move || {
        done(publish_now(&document, &path, &plan));
    })
}

/// [`publish`] on the calling thread.
pub fn publish_now(
    document: &Document,
    path: &std::path::Path,
    plan: &PublishPlan,
) -> Result<(), String> {
    if plan.swf.is_none() && plan.html5.is_none() && !plan.gif && !plan.mp4 && !plan.mov {
        return Err("Choose a format in Publish Settings first".to_owned());
    }
    let stem = publish_stem(path);
    let at = |extension: &str| path.with_file_name(format!("{stem}.{extension}"));
    let mut failures = Vec::new();
    if let Some(options) = &plan.swf {
        let target = at("swf");
        if let Err(error) = flare_publish::publish_to_file(document, options, &target) {
            failures.push(format!("{}: {error}", target.display()));
        }
    }
    if let Some(options) = &plan.html5 {
        let mut options = options.clone();
        options.title = stem.clone();
        let target = at("html");
        if let Err(error) = flare_publish::publish_html5_to_file(document, &options, &target) {
            failures.push(format!("{}: {error}", target.display()));
        }
    }
    if plan.gif {
        let target = at("gif");
        if let Err(error) = write_gif(document, &target, plan.backdrop) {
            failures.push(error);
        }
    }
    if plan.mp4 {
        let target = at("mp4");
        if let Err(error) = flare_video::write_mp4_over(document, &target, plan.backdrop) {
            failures.push(error);
        }
    }
    if plan.mov {
        let target = at("mov");
        if let Err(error) = flare_video::write_mov_over(document, &target, plan.backdrop) {
            failures.push(error);
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}

/// Publishes the document as a SWF on a thread, for a player that runs inside the app. `done`
/// gets the bytes, or the reason worded for the person.
pub fn publish_movie(
    document: Document,
    done: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static,
) -> io::Result<()> {
    spawn("flare-publish-movie", move || {
        done(
            flare_publish::publish_swf(&document, &PublishOptions::default())
                .map(|published| published.bytes)
                .map_err(|e| e.to_string()),
        );
    })
}

/// Why a test movie could not be started.
pub enum TestMovieStart {
    /// Ruffle is not installed; the message tells the person what to do.
    NoPlayer(&'static str),
}

const NO_RUFFLE: &str = "Test Movie plays your project in Ruffle, which is not installed or not on your PATH. Install Ruffle, or set FLARE_RUFFLE to its location, then try again.";

/// Publishes the document and opens it in Ruffle, on a thread. The player is optional, so a
/// missing one is an answer rather than an error. `done` gets the running movie (dropping it
/// stops the player and removes its files).
pub fn test_movie(
    document: Document,
    done: impl FnOnce(Result<TestMovie, TestMovieError>) + Send + 'static,
) -> io::Result<Result<(), TestMovieStart>> {
    let Some(player) = flare_ruffle::find_ruffle() else {
        return Ok(Err(TestMovieStart::NoPlayer(NO_RUFFLE)));
    };
    spawn("flare-test-movie", move || {
        done(flare_ruffle::launch_test_movie(&document, &player));
    })?;
    Ok(Ok(()))
}

/// Writes `bytes` to `path` whole or not at all: they go to a file beside it that then takes its
/// place, so a failed write leaves what was there.
pub fn write_whole(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    let mut staged = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    staged.write_all(bytes).map_err(|e| e.to_string())?;
    staged.persist(path).map_err(|e| e.error.to_string())?;
    Ok(())
}

/// Runs `pick`, a file picker that blocks until the person answers, off the calling thread, and
/// hands what it returned to `done` (on that thread). A picker run on the UI thread stops the
/// window painting, and on some desktops stays blank until touched; this keeps the window live.
/// macOS wants its pickers on the main thread, so there `pick` runs on the calling thread.
pub fn ask<T: Send + 'static>(
    pick: impl FnOnce() -> Option<T> + Send + 'static,
    done: impl FnOnce(Option<T>) + Send + 'static,
) -> io::Result<()> {
    // A picker that panics (a broken system dialog) must still answer, with nothing: the caller
    // keeps one picker open at a time and would wait for this one for ever.
    let ask = move || std::panic::catch_unwind(std::panic::AssertUnwindSafe(pick)).unwrap_or(None);
    if cfg!(target_os = "macos") {
        done(ask());
        return Ok(());
    }
    spawn("flare-file-picker", move || done(ask()))
}

#[cfg(test)]
mod ask_tests {
    #![allow(clippy::expect_used)]

    use std::sync::mpsc;
    use std::time::Duration;

    use super::ask;

    #[test]
    fn a_picker_that_panics_answers_with_nothing_and_one_that_answers_is_passed_on() {
        let (send, receive) = mpsc::channel();
        let again = send.clone();
        ask(
            || -> Option<u8> { panic!("a broken dialog") },
            move |answer| {
                let _ = send.send(answer);
            },
        )
        .expect("thread");
        assert_eq!(receive.recv_timeout(Duration::from_secs(5)), Ok(None));
        ask(
            || Some(7_u8),
            move |answer| {
                let _ = again.send(answer);
            },
        )
        .expect("thread");
        assert_eq!(receive.recv_timeout(Duration::from_secs(5)), Ok(Some(7)));
    }
}

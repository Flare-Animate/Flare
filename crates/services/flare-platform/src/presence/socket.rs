//! Where Discord listens on this computer, and opening the connection to it. Unix (Linux and
//! macOS) uses a socket in a temporary directory; Windows a named pipe.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::time::Duration;

/// Discord numbers its listeners 0 to 9.
const LISTENERS: u32 = 10;
/// A write that Discord does not take this quickly is abandoned, never waited for.
#[cfg(unix)]
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);

/// An open connection: the bytes in and out, and the means to hang up.
pub struct Pipe {
    pub reader: Box<dyn Read + Send>,
    pub writer: Box<dyn Write + Send>,
    pub hangup: Hangup,
}

/// Closing the socket on drop ends the reader thread, which would otherwise wait for Discord.
#[cfg(unix)]
pub struct Hangup(std::os::unix::net::UnixStream);

#[cfg(unix)]
impl Drop for Hangup {
    fn drop(&mut self) {
        let _ = self.0.shutdown(std::net::Shutdown::Both);
    }
}

/// Windows named pipes have no shutdown; the handle closes with the pipe's last user.
#[cfg(windows)]
pub struct Hangup;

/// Every place Discord may be listening, in the order to try them. `env` reads a variable, so a
/// test can say what the environment is. Discord uses the first directory it finds in
/// `XDG_RUNTIME_DIR`, `TMPDIR`, `TMP`, `TEMP` or `/tmp`, and a Flatpak or Snap install moves its
/// listeners into a subdirectory of that.
#[cfg(unix)]
pub fn candidates(env: impl Fn(&str) -> Option<std::ffi::OsString>) -> Vec<PathBuf> {
    let mut bases: Vec<PathBuf> = Vec::new();
    for var in ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"] {
        if let Some(dir) = env(var).filter(|dir| !dir.is_empty()) {
            push_unique(&mut bases, PathBuf::from(dir));
        }
    }
    push_unique(&mut bases, PathBuf::from("/tmp"));
    let mut out = Vec::with_capacity(bases.len() * LISTENERS as usize * 3);
    for base in &bases {
        for index in 0..LISTENERS {
            let name = format!("discord-ipc-{index}");
            out.push(base.join(&name));
            out.push(base.join("app/com.discordapp.Discord").join(&name));
            out.push(base.join("snap.discord").join(&name));
        }
    }
    out
}

#[cfg(windows)]
pub fn candidates(_env: impl Fn(&str) -> Option<std::ffi::OsString>) -> Vec<PathBuf> {
    (0..LISTENERS)
        .map(|index| PathBuf::from(format!(r"\\.\pipe\discord-ipc-{index}")))
        .collect()
}

#[cfg(unix)]
fn push_unique(list: &mut Vec<PathBuf>, path: PathBuf) {
    if !list.contains(&path) {
        list.push(path);
    }
}

/// Connects to the listener at `path`.
#[cfg(unix)]
pub fn open(path: &Path) -> io::Result<Pipe> {
    use std::os::unix::net::UnixStream;
    let stream = UnixStream::connect(path)?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let reader = stream.try_clone()?;
    let writer = stream.try_clone()?;
    Ok(Pipe {
        reader: Box::new(reader),
        writer: Box::new(writer),
        hangup: Hangup(stream),
    })
}

/// Connects to the named pipe at `path`.
#[cfg(windows)]
pub fn open(path: &Path) -> io::Result<Pipe> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)?;
    let reader = file.try_clone()?;
    Ok(Pipe {
        reader: Box::new(reader),
        writer: Box::new(file),
        hangup: Hangup,
    })
}

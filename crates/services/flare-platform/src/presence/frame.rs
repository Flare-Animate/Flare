//! Discord's IPC framing: an opcode and a length, each a little-endian u32, then the JSON
//! payload. Both ends bound what they accept; a larger frame is refused before it is read.

use std::io::{self, Read, Write};

use serde_json::Value;

/// The largest payload either way. Discord's own messages are a few hundred bytes.
pub const MAX_FRAME_BYTES: usize = 64 * 1024;
const HEADER_BYTES: usize = 8;

/// Opcodes this client sends. Discord answers with opcode 1 (a frame).
pub const OP_HANDSHAKE: u32 = 0;
pub const OP_FRAME: u32 = 1;
pub const OP_CLOSE: u32 = 2;

#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("a frame of {0} bytes is larger than the {MAX_FRAME_BYTES} allowed")]
    TooLarge(usize),
    #[error("a frame's payload is not JSON")]
    NotJson,
    #[error("the connection failed: {0}")]
    Io(#[from] io::Error),
}

#[derive(Debug, PartialEq)]
pub struct Frame {
    pub op: u32,
    pub json: Value,
}

/// The bytes of one frame.
pub fn encode(op: u32, json: &Value) -> Result<Vec<u8>, FrameError> {
    let body = serde_json::to_vec(json).map_err(|_| FrameError::NotJson)?;
    if body.len() > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge(body.len()));
    }
    let len = u32::try_from(body.len()).map_err(|_| FrameError::TooLarge(body.len()))?;
    let mut out = Vec::with_capacity(HEADER_BYTES + body.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// Reads one frame. The length is checked before anything is allocated for the payload.
pub fn read<R: Read + ?Sized>(reader: &mut R) -> Result<Frame, FrameError> {
    let mut header = [0u8; HEADER_BYTES];
    reader.read_exact(&mut header)?;
    let op = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
    let len = usize::try_from(len).unwrap_or(usize::MAX);
    if len > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge(len));
    }
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;
    let json = serde_json::from_slice(&body).map_err(|_| FrameError::NotJson)?;
    Ok(Frame { op, json })
}

/// Writes one frame and flushes it.
pub fn write<W: Write>(writer: &mut W, op: u32, json: &Value) -> Result<(), FrameError> {
    writer.write_all(&encode(op, json)?)?;
    writer.flush()?;
    Ok(())
}

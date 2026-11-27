//! Framing: a native-endian `u32` payload length, then the JSON payload.

use std::io::{self, Read, Write};

use zeroize::Zeroizing;

use super::{IpcError, Request, Response};

/// Largest payload accepted in either direction.
pub const MAX_FRAME_LEN: usize = 1024 * 1024;

fn map_io(err: io::Error) -> IpcError {
    match err.kind() {
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => IpcError::Timeout,
        io::ErrorKind::UnexpectedEof
        | io::ErrorKind::BrokenPipe
        | io::ErrorKind::ConnectionReset => IpcError::Closed,
        _ => IpcError::Io(err),
    }
}

/// The payload length announced by a frame header, within the limit.
fn payload_len(header: [u8; 4]) -> Result<usize, IpcError> {
    let len = usize::try_from(u32::from_ne_bytes(header)).unwrap_or(usize::MAX);
    if len > MAX_FRAME_LEN {
        return Err(IpcError::FrameTooLarge(len));
    }
    Ok(len)
}

/// Wraps `payload` in a frame.
pub fn encode_frame(payload: &[u8]) -> Result<Vec<u8>, IpcError> {
    if payload.len() > MAX_FRAME_LEN {
        return Err(IpcError::FrameTooLarge(payload.len()));
    }
    let len = u32::try_from(payload.len()).map_err(|_| IpcError::FrameTooLarge(payload.len()))?;
    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&len.to_ne_bytes());
    frame.extend_from_slice(payload);
    Ok(frame)
}

/// Looks for one complete frame at the start of `buf`.
///
/// Returns the payload and the number of bytes used, `None` when more bytes
/// are needed, or an error when the announced length is over the limit.
pub fn decode_frame(buf: &[u8]) -> Result<Option<(&[u8], usize)>, IpcError> {
    let Some(header) = buf.first_chunk::<4>() else {
        return Ok(None);
    };
    let len = payload_len(*header)?;
    Ok(buf.get(4..4 + len).map(|payload| (payload, 4 + len)))
}

/// Parses a response payload.
pub fn decode_response(payload: &[u8]) -> Result<Response, IpcError> {
    serde_json::from_slice(payload).map_err(|e| IpcError::Protocol(e.to_string()))
}

/// Parses a request payload (used by the fake server).
pub fn decode_request(payload: &[u8]) -> Result<Request, IpcError> {
    // serde_json's error can quote the input; keep it out (it may hold a password).
    serde_json::from_slice(payload).map_err(|e| IpcError::Protocol(format!("{:?}", e.classify())))
}

/// Reads one frame, coping with short reads.
pub fn read_frame<R: Read>(reader: &mut R) -> Result<Vec<u8>, IpcError> {
    let mut header = [0_u8; 4];
    reader.read_exact(&mut header).map_err(map_io)?;
    let mut payload = vec![0_u8; payload_len(header)?];
    reader.read_exact(&mut payload).map_err(map_io)?;
    Ok(payload)
}

/// Writes one frame.
pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> Result<(), IpcError> {
    let frame = Zeroizing::new(encode_frame(payload)?);
    writer.write_all(&frame).map_err(map_io)?;
    writer.flush().map_err(map_io)
}

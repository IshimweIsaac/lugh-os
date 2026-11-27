//! greetd IPC client (greetd-ipc(7)).
//!
//! Wire format: a native-endian `u32` payload length, then that many bytes of
//! JSON. The greeter sends [`Request`]s and reads one [`Response`] per request.
//!
//! [`Login`] runs the conversation on top of a [`Client`]:
//!
//! ```text
//! create_session ─► auth_message (secret/visible) ─► post_auth_message_response ─┐
//!        │                 ▲  info/error are acknowledged automatically         │
//!        │                 └─────────────────────────────────────────────────────┘
//!        ├─► success ─► start_session ─► success  (the greeter then exits)
//!        └─► error   ─► cancel_session            (next attempt starts over)
//! ```

use std::fmt;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

mod frame;
mod login;
#[cfg(test)]
mod tests;

pub use frame::{
    MAX_FRAME_LEN, decode_frame, decode_request, decode_response, encode_frame, read_frame,
    write_frame,
};
pub use login::{Login, Notice, Step};

/// A greeter → greetd message.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    /// Starts a login attempt for `username`.
    CreateSession {
        /// Login name.
        username: String,
    },
    /// Answers the last `auth_message` (`None` acknowledges info/error).
    PostAuthMessageResponse {
        /// The typed answer, if the message asked for one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        response: Option<String>,
    },
    /// Starts the authenticated session with `cmd`, adding `env` (`K=V`).
    StartSession {
        /// Command line, already split.
        cmd: Vec<String>,
        /// Extra environment, `KEY=value`.
        #[serde(default)]
        env: Vec<String>,
    },
    /// Drops the session being configured.
    CancelSession,
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CreateSession { username } => f
                .debug_struct("CreateSession")
                .field("username", username)
                .finish(),
            // Never print what the user typed.
            Self::PostAuthMessageResponse { response } => f
                .debug_struct("PostAuthMessageResponse")
                .field("response", &response.as_ref().map(|_| "<redacted>"))
                .finish(),
            Self::StartSession { cmd, env } => f
                .debug_struct("StartSession")
                .field("cmd", cmd)
                .field("env", env)
                .finish(),
            Self::CancelSession => f.write_str("CancelSession"),
        }
    }
}

/// Kind of greetd `error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorType {
    /// Authentication failed (wrong password, unknown user, ...).
    AuthError,
    /// Anything else.
    Error,
}

/// Kind of greetd `auth_message`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthMessageType {
    /// Asks for input that may be shown.
    Visible,
    /// Asks for input that must be hidden.
    Secret,
    /// Information, no answer wanted.
    Info,
    /// An error text, no answer wanted.
    Error,
}

/// A greetd → greeter message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    /// The request worked.
    Success,
    /// The request failed.
    Error {
        /// Why, roughly.
        error_type: ErrorType,
        /// greetd's (PAM's) text.
        description: String,
    },
    /// PAM wants to say or ask something.
    AuthMessage {
        /// What kind.
        auth_message_type: AuthMessageType,
        /// The text.
        auth_message: String,
    },
}

/// What can go wrong talking to greetd.
#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    /// Could not connect or lost the connection.
    #[error("greetd socket: {0}")]
    Io(#[from] io::Error),
    /// greetd did not answer in time.
    #[error("greetd did not answer in time")]
    Timeout,
    /// greetd closed the connection.
    #[error("greetd closed the connection")]
    Closed,
    /// A frame longer than [`MAX_FRAME_LEN`].
    #[error("frame of {0} bytes is over the 1 MiB limit")]
    FrameTooLarge(usize),
    /// A frame that is not a known message.
    #[error("malformed greetd message: {0}")]
    Protocol(String),
    /// A call that does not fit the conversation state.
    #[error("{0}")]
    State(&'static str),
    /// greetd refused `start_session`; the session was cancelled.
    #[error("greetd refused to start the session: {0}")]
    Refused(String),
}

impl IpcError {
    /// True when the connection can no longer be trusted and must be reopened.
    #[must_use]
    pub fn is_fatal(&self) -> bool {
        !matches!(self, Self::State(_) | Self::Refused(_))
    }
}

/// Socket timeouts.
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    /// Longest wait for an answer. PAM can be slow (fail delay, fingerprint).
    pub read: Duration,
    /// Longest wait to send a request.
    pub write: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            read: Duration::from_secs(120),
            write: Duration::from_secs(5),
        }
    }
}

/// One connection to greetd: send a request, read its response.
#[derive(Debug)]
pub struct Client<S> {
    stream: S,
}

impl Client<UnixStream> {
    /// Connects to greetd's socket (`$GREETD_SOCK`).
    pub fn connect(path: &Path, timeouts: Timeouts) -> Result<Self, IpcError> {
        let stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(timeouts.read))?;
        stream.set_write_timeout(Some(timeouts.write))?;
        Ok(Self { stream })
    }
}

impl<S: Read + Write> Client<S> {
    /// Wraps an already connected stream.
    pub fn new(stream: S) -> Self {
        Self { stream }
    }

    /// Sends `request` and waits for greetd's response.
    pub fn request(&mut self, request: &Request) -> Result<Response, IpcError> {
        let payload = Zeroizing::new(
            serde_json::to_vec(request).map_err(|e| IpcError::Protocol(e.to_string()))?,
        );
        write_frame(&mut self.stream, &payload)?;
        let mut answer = read_frame(&mut self.stream)?;
        let response = decode_response(&answer);
        answer.zeroize();
        response
    }
}

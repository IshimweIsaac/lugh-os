//! The login conversation on top of a [`Client`].

use std::io::{Read, Write};

use zeroize::{Zeroize, Zeroizing};

use super::{AuthMessageType, Client, ErrorType, IpcError, Request, Response};

/// Most `info`/`error` PAM messages acknowledged in a row before giving up.
pub(super) const MAX_INFO_MESSAGES: usize = 64;

/// Result of a step of the login conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// greetd asks a question; answer with [`Login::respond`].
    Prompt {
        /// Hide the typed answer.
        secret: bool,
        /// PAM's prompt, such as `Password:`.
        text: String,
    },
    /// Authentication is done; call [`Login::start_session`].
    Authenticated,
    /// greetd said no. The session has been cancelled already.
    Failed {
        /// True for `auth_error` (wrong credentials).
        auth: bool,
        /// greetd's text, for the log.
        description: String,
    },
}

/// An `info` or `error` text from PAM that needs no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// True for `error`, false for `info`.
    pub error: bool,
    /// The text.
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    Prompting,
    Authenticated,
    Started,
}

/// The login conversation with greetd.
#[derive(Debug)]
pub struct Login<S> {
    client: Client<S>,
    phase: Phase,
}

impl<S: Read + Write> Login<S> {
    /// Starts with no session open.
    pub fn new(client: Client<S>) -> Self {
        Self {
            client,
            phase: Phase::Idle,
        }
    }

    /// True while a greetd session is open (being configured or ready).
    #[must_use]
    pub fn is_open(&self) -> bool {
        matches!(self.phase, Phase::Prompting | Phase::Authenticated)
    }

    /// True when greetd waits for an answer to a prompt.
    #[must_use]
    pub fn is_prompting(&self) -> bool {
        self.phase == Phase::Prompting
    }

    /// True when authentication succeeded and the session can be started.
    #[must_use]
    pub fn is_authenticated(&self) -> bool {
        self.phase == Phase::Authenticated
    }

    /// `create_session`. Cancels an open session first.
    pub fn create_session(
        &mut self,
        username: &str,
        notice: &mut dyn FnMut(Notice),
    ) -> Result<Step, IpcError> {
        if self.phase == Phase::Started {
            return Err(IpcError::State("the session has already started"));
        }
        if self.is_open() {
            self.cancel()?;
        }
        let response = self.client.request(&Request::CreateSession {
            username: username.to_owned(),
        })?;
        self.advance(response, notice)
    }

    /// `post_auth_message_response` with the user's answer.
    pub fn respond(
        &mut self,
        mut answer: Zeroizing<String>,
        notice: &mut dyn FnMut(Notice),
    ) -> Result<Step, IpcError> {
        if self.phase != Phase::Prompting {
            return Err(IpcError::State("no prompt is waiting for an answer"));
        }
        // Moves the text out (no copy); the request's copy is wiped below.
        let mut request = Request::PostAuthMessageResponse {
            response: Some(std::mem::take(&mut *answer)),
        };
        let response = self.client.request(&request);
        if let Request::PostAuthMessageResponse {
            response: Some(text),
        } = &mut request
        {
            text.zeroize();
        }
        self.advance(response?, notice)
    }

    /// `start_session`. On refusal the session is cancelled and
    /// [`IpcError::Refused`] is returned.
    pub fn start_session(&mut self, cmd: Vec<String>, env: Vec<String>) -> Result<(), IpcError> {
        if self.phase != Phase::Authenticated {
            return Err(IpcError::State("not authenticated"));
        }
        match self.client.request(&Request::StartSession { cmd, env })? {
            Response::Success => {
                self.phase = Phase::Started;
                Ok(())
            }
            Response::Error { description, .. } => {
                self.cancel()?;
                Err(IpcError::Refused(description))
            }
            Response::AuthMessage { .. } => Err(IpcError::Protocol(
                "auth_message after start_session".into(),
            )),
        }
    }

    /// `cancel_session`. A no-op when nothing is open.
    pub fn cancel(&mut self) -> Result<(), IpcError> {
        if !self.is_open() {
            return Ok(());
        }
        self.phase = Phase::Idle;
        // greetd answers `error` when there was nothing to cancel; both are fine.
        match self.client.request(&Request::CancelSession)? {
            Response::Success | Response::Error { .. } => Ok(()),
            Response::AuthMessage { .. } => Err(IpcError::Protocol(
                "auth_message after cancel_session".into(),
            )),
        }
    }

    fn advance(
        &mut self,
        mut response: Response,
        notice: &mut dyn FnMut(Notice),
    ) -> Result<Step, IpcError> {
        for _ in 0..=MAX_INFO_MESSAGES {
            match response {
                Response::Success => {
                    self.phase = Phase::Authenticated;
                    return Ok(Step::Authenticated);
                }
                Response::Error {
                    error_type,
                    description,
                } => {
                    // greetd keeps the failed session until it is cancelled.
                    self.phase = Phase::Prompting;
                    self.cancel()?;
                    return Ok(Step::Failed {
                        auth: error_type == ErrorType::AuthError,
                        description,
                    });
                }
                Response::AuthMessage {
                    auth_message_type: kind @ (AuthMessageType::Secret | AuthMessageType::Visible),
                    auth_message,
                } => {
                    self.phase = Phase::Prompting;
                    return Ok(Step::Prompt {
                        secret: kind == AuthMessageType::Secret,
                        text: auth_message,
                    });
                }
                Response::AuthMessage {
                    auth_message_type: kind,
                    auth_message,
                } => {
                    self.phase = Phase::Prompting;
                    notice(Notice {
                        error: kind == AuthMessageType::Error,
                        text: auth_message,
                    });
                    response = self
                        .client
                        .request(&Request::PostAuthMessageResponse { response: None })?;
                }
            }
        }
        self.phase = Phase::Prompting;
        self.cancel()?;
        Err(IpcError::Protocol("too many info messages in a row".into()))
    }
}

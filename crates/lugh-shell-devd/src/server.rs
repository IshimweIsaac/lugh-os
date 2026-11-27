//! The WebSocket server: listen address and origin checks, one task per
//! connection.

use std::future::Future;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use lugh_shell_core::services::ShellCore;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

use crate::{Hub, Registration, handle_request};

/// Largest request frame accepted from a client.
const MAX_REQUEST_BYTES: usize = 1 << 20;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const CLOSE_TIMEOUT: Duration = Duration::from_millis(500);

/// Whether a WebSocket handshake with this `Origin` header is accepted: only
/// non-browser clients (no header) and local files (`file://…`, `null`). A web
/// page open in the user's browser must not be able to drive their desktop.
#[must_use]
pub fn origin_allowed(origin: Option<&str>) -> bool {
    match origin.map(str::trim) {
        None => true,
        Some(o) => o.eq_ignore_ascii_case("null") || o.to_ascii_lowercase().starts_with("file://"),
    }
}

/// Resolves `--listen`. Non-loopback addresses are refused unless `allow_any`.
///
/// # Errors
/// A message for the user.
pub fn resolve_listen(listen: &str, allow_any: bool) -> Result<SocketAddr, String> {
    let addrs: Vec<SocketAddr> = listen
        .to_socket_addrs()
        .map_err(|e| format!("cannot resolve `{listen}`: {e}"))?
        .collect();
    let first = *addrs
        .first()
        .ok_or_else(|| format!("`{listen}` resolves to no address"))?;
    if !allow_any && addrs.iter().any(|a| !a.ip().is_loopback()) {
        return Err(format!(
            "`{listen}` is not a loopback address: anyone who can reach it could control this \
             desktop. Pass --i-know to listen there anyway."
        ));
    }
    Ok(first)
}

#[allow(clippy::result_large_err)] // the signature is tungstenite's
fn check_origin(request: &Request, response: Response) -> Result<Response, ErrorResponse> {
    let origin = request.headers().get("origin").map(|v| v.to_str().ok());
    let allowed = match origin {
        None => true,
        Some(None) => false,
        Some(Some(o)) => origin_allowed(Some(o)),
    };
    if allowed {
        return Ok(response);
    }
    tracing::warn!(?origin, "refused a connection from a web origin");
    let mut refusal = ErrorResponse::new(Some("origin not allowed".to_owned()));
    *refusal.status_mut() = StatusCode::FORBIDDEN;
    Err(refusal)
}

/// Removes the client from the hub when its connection task ends.
struct Unregister<'a>(&'a Hub, u64);

impl Drop for Unregister<'_> {
    fn drop(&mut self) {
        self.0.unregister(self.1);
    }
}

async fn connection(stream: TcpStream, peer: SocketAddr, core: Arc<ShellCore>, hub: Arc<Hub>) {
    let _ = stream.set_nodelay(true);
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_REQUEST_BYTES))
        .max_frame_size(Some(MAX_REQUEST_BYTES));
    let handshake =
        tokio_tungstenite::accept_hdr_async_with_config(stream, check_origin, Some(config));
    let ws = match tokio::time::timeout(HANDSHAKE_TIMEOUT, handshake).await {
        Ok(Ok(ws)) => ws,
        Ok(Err(e)) => {
            tracing::debug!(%peer, %e, "handshake failed");
            return;
        }
        Err(_) => {
            tracing::debug!(%peer, "handshake timed out");
            return;
        }
    };
    let Registration {
        id,
        mut queue,
        kill,
    } = hub.register();
    let _unregister = Unregister(&hub, id);
    tracing::info!(%peer, client = id, "client connected");
    let (mut tx, mut rx) = ws.split();
    loop {
        tokio::select! {
            () = kill.notified() => {
                let _ = tokio::time::timeout(CLOSE_TIMEOUT, tx.close()).await;
                break;
            }
            Some(text) = queue.recv() => {
                // A stalled socket must not keep the task from seeing `kill`.
                let sent = tokio::select! {
                    r = tx.send(Message::Text(text)) => r.is_ok(),
                    () = kill.notified() => false,
                };
                if !sent {
                    break;
                }
            }
            frame = rx.next() => match frame {
                Some(Ok(Message::Text(text))) => handle_request(&core, &hub, id, text.as_str()),
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
        }
    }
    tracing::info!(%peer, client = id, "client disconnected");
}

/// Accepts clients on `listener` until `shutdown` completes, then closes every
/// connection and returns.
pub async fn serve(
    listener: TcpListener,
    core: Arc<ShellCore>,
    hub: Arc<Hub>,
    shutdown: impl Future<Output = ()>,
) {
    let mut tasks = JoinSet::new();
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            () = &mut shutdown => break,
            accepted = listener.accept() => match accepted {
                Ok((stream, peer)) => {
                    tasks.spawn(connection(stream, peer, Arc::clone(&core), Arc::clone(&hub)));
                }
                Err(e) => {
                    tracing::warn!(%e, "accept failed");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            },
            Some(_) = tasks.join_next() => {}
        }
    }
    drop(listener);
    hub.close_all();
    let drained = tokio::time::timeout(Duration::from_secs(1), async {
        while tasks.join_next().await.is_some() {}
    });
    if drained.await.is_err() {
        tasks.shutdown().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins() {
        assert!(origin_allowed(None));
        assert!(origin_allowed(Some("null")));
        assert!(origin_allowed(Some("file://")));
        assert!(origin_allowed(Some("file:///home/x/a.html")));
        assert!(!origin_allowed(Some("http://localhost:3000")));
        assert!(!origin_allowed(Some("https://evil.example")));
        assert!(!origin_allowed(Some("")));
    }

    #[test]
    fn listen_addresses() {
        assert!(resolve_listen("127.0.0.1:7777", false).is_ok());
        assert!(resolve_listen("[::1]:7777", false).is_ok());
        assert!(resolve_listen("0.0.0.0:7777", false).is_err());
        assert!(resolve_listen("192.0.2.1:7777", false).is_err());
        assert!(resolve_listen("192.0.2.1:7777", true).is_ok());
        assert!(resolve_listen("nonsense", false).is_err());
    }
}

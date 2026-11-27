//! Screenshot results as notifications, and opening a shot from its
//! notification's `default` action.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use zbus::zvariant::Value as ZValue;

use super::screenshot::{self, Mode, Outcome};
use super::{Inner, NOTIFY_NAME, NOTIFY_PATH, SHOTS_KEPT, lock};

/// Posts a notification through the bus. Returns its id.
async fn notify(
    conn: &zbus::Connection,
    icon: &str,
    summary: &str,
    body: &str,
    actions: &[&str],
    image: Option<&str>,
) -> Option<u32> {
    let mut hints: HashMap<&str, ZValue<'_>> = HashMap::new();
    if let Some(path) = image {
        hints.insert("image-path", ZValue::from(path));
    }
    let reply = conn
        .call_method(
            Some(NOTIFY_NAME),
            NOTIFY_PATH,
            Some(NOTIFY_NAME),
            "Notify",
            &(
                "Screenshot",
                0u32,
                icon,
                summary,
                body,
                actions,
                hints,
                -1i32,
            ),
        )
        .await;
    match reply.and_then(|m| m.body().deserialize::<u32>()) {
        Ok(id) => Some(id),
        Err(e) => {
            tracing::warn!(%e, summary, "screenshot notification not delivered");
            None
        }
    }
}

pub(super) async fn take_screenshot(inner: Arc<Inner>, conn: zbus::Connection, mode: Mode) {
    let outcome = screenshot::capture(mode).await;
    inner.capturing.store(false, Ordering::SeqCst);
    match outcome {
        Outcome::Saved { path, copied } => {
            let file = path.to_string_lossy().into_owned();
            let body = if copied {
                "Saved to Pictures/Screenshots and copied to the clipboard."
            } else {
                "Saved to Pictures/Screenshots."
            };
            let id = notify(
                &conn,
                "camera-photo",
                "Screenshot saved",
                body,
                &["default", "Open"],
                Some(&file),
            )
            .await;
            if let Some(id) = id {
                let mut shots = lock(&inner.shots);
                if shots.len() >= SHOTS_KEPT {
                    shots.pop_front();
                }
                shots.push_back((id, path));
            }
        }
        Outcome::Missing(tool) => {
            let body = if tool == "slurp" {
                "Selecting an area needs slurp. Install the slurp package and try again."
            } else {
                "Screenshots need grim. Install the grim package and try again."
            };
            notify(
                &conn,
                "dialog-information",
                "Screenshots are not available",
                body,
                &[],
                None,
            )
            .await;
        }
        Outcome::Cancelled => {}
        Outcome::Failed(why) => {
            tracing::warn!(%why, "screenshot failed");
            notify(
                &conn,
                "dialog-warning",
                "Screenshot failed",
                "The screen could not be captured.",
                &[],
                None,
            )
            .await;
        }
    }
}

/// Opens the screenshot whose notification had its `default` action invoked.
pub(super) fn open_shot(inner: &Inner, msg: &zbus::Message) {
    let body = msg.body();
    let Ok((id, key)) = body.deserialize::<(u32, &str)>() else {
        return;
    };
    if key != "default" {
        return;
    }
    let path = lock(&inner.shots)
        .iter()
        .find(|(shot, _)| *shot == id)
        .map(|(_, p)| p.clone());
    if let Some(path) = path {
        let spawned = tokio::process::Command::new("xdg-open")
            .arg(&path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        match spawned {
            // Reap it without holding anything.
            Ok(mut child) => {
                inner.ctx.runtime.spawn(async move {
                    let _ = child.wait().await;
                });
            }
            Err(e) => tracing::warn!(%e, "could not open the screenshot"),
        }
    }
}

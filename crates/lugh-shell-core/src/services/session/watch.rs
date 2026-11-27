//! Background tasks: the AccountsService avatar and logind's signals.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt as _;
use serde_json::json;

use super::identity::Identity;
use super::lock::Input;
use super::{Inner, identity, logind};

/// How long the UI gets to draw the lock before sleep goes on.
const DRAW_BEFORE_SLEEP: Duration = Duration::from_millis(250);

pub(super) fn local_avatar(me: &Identity) -> String {
    let face = me.home.as_ref().map(|h| h.join(".face"));
    identity::avatar_url(face.as_deref())
}

/// Asks AccountsService for the user's picture; `~/.face` stays when there
/// is no AccountsService or its file is unreadable.
pub(super) async fn fetch_avatar(inner: Arc<Inner>) {
    let icon = async {
        let conn = zbus::Connection::system().await?;
        let accounts = logind::proxy(
            &conn,
            "org.freedesktop.Accounts",
            "/org/freedesktop/Accounts",
            "org.freedesktop.Accounts",
        )
        .await?;
        let path: zbus::zvariant::OwnedObjectPath = accounts
            .call("FindUserById", &(i64::from(inner.me.uid),))
            .await?;
        let user = logind::proxy(
            &conn,
            "org.freedesktop.Accounts",
            path.as_str().to_owned(),
            "org.freedesktop.Accounts.User",
        )
        .await?;
        user.get_property::<String>("IconFile").await
    }
    .await;
    let icon = match icon {
        Ok(icon) => PathBuf::from(icon),
        Err(e) => {
            tracing::debug!(%e, "no avatar from AccountsService");
            return;
        }
    };
    let face = inner.me.home.as_ref().map(|h| h.join(".face"));
    let candidates = std::iter::once(icon.as_path()).chain(face.as_deref());
    let url = identity::avatar_url(candidates);
    inner.set_extra(|extra| {
        if url.is_empty() || extra.avatar == url {
            return json!({});
        }
        extra.avatar.clone_from(&url);
        json!({ "avatar": url })
    });
}

/// logind: `canSuspend`, `Lock`/`Unlock` for our session, lock before sleep.
pub(super) async fn watch_logind(inner: Arc<Inner>) {
    let logind = match inner.logind().await {
        Ok(l) => l.clone(),
        Err(e) => {
            tracing::warn!(%e, "logind unavailable: no sleep lock, no lock signals, no suspend");
            return;
        }
    };
    let can_suspend = logind.can_suspend().await;
    inner.set_extra(|extra| {
        if extra.can_suspend == can_suspend {
            return json!({});
        }
        extra.can_suspend = can_suspend;
        json!({ "canSuspend": can_suspend })
    });

    let mut sleep = match logind.manager().receive_signal("PrepareForSleep").await {
        Ok(s) => s.boxed(),
        Err(e) => {
            tracing::warn!(%e, "cannot watch PrepareForSleep; the screen will not lock before sleep");
            futures_util::stream::pending().boxed()
        }
    };
    let (mut lock, mut unlock) = match logind.session() {
        Some(session) => (
            session
                .receive_signal("Lock")
                .await
                .map_or_else(|_| futures_util::stream::pending().boxed(), |s| s.boxed()),
            session
                .receive_signal("Unlock")
                .await
                .map_or_else(|_| futures_util::stream::pending().boxed(), |s| s.boxed()),
        ),
        None => (
            futures_util::stream::pending().boxed(),
            futures_util::stream::pending().boxed(),
        ),
    };
    let take_inhibitor = || async {
        match logind.inhibit_sleep().await {
            Ok(fd) => Some(fd),
            Err(e) => {
                tracing::warn!(%e, "no sleep inhibitor; the lock may appear only after resume");
                None
            }
        }
    };
    let mut inhibitor = take_inhibitor().await;

    loop {
        tokio::select! {
            Some(_) = lock.next() => {
                inner.apply(Input::Lock);
            }
            Some(_) = unlock.next() => {
                tracing::info!("logind asked to unlock the session");
                inner.apply(Input::ExternalUnlock);
            }
            Some(msg) = sleep.next() => {
                match msg.body().deserialize::<bool>() {
                    Ok(true) => {
                        inner.apply(Input::Lock);
                        if inhibitor.is_some() {
                            tokio::time::sleep(DRAW_BEFORE_SLEEP).await;
                        }
                        inhibitor = None; // lets the machine sleep
                    }
                    Ok(false) => inhibitor = take_inhibitor().await,
                    Err(e) => tracing::debug!(%e, "odd PrepareForSleep signal"),
                }
            }
            else => break,
        }
    }
    tracing::warn!(
        connection = ?logind.connection().unique_name(),
        "lost the logind signals"
    );
}

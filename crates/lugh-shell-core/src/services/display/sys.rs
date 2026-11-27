//! The real system: sysfs backlights, logind writes, the `hyprsunset` child.

use std::path::{Path, PathBuf};

use super::{Backlight, DisplayIo, NIGHT_LIGHT_BIN, NIGHT_LIGHT_KELVIN, find_in_path};

const LOGIND: &str = "org.freedesktop.login1";

#[derive(Debug)]
pub(super) struct SysIo {
    sysfs: PathBuf,
    /// System bus + our logind session object, opened on the first write.
    logind: Option<(zbus::Connection, String)>,
    night_bin: Option<PathBuf>,
    child: Option<tokio::process::Child>,
}

impl SysIo {
    pub(super) fn new() -> Self {
        Self {
            sysfs: PathBuf::from("/sys/class/backlight"),
            logind: None,
            night_bin: None,
            child: None,
        }
    }

    fn read_u32(path: &Path) -> Option<u32> {
        std::fs::read_to_string(path).ok()?.trim().parse().ok()
    }

    async fn logind(&mut self) -> Result<(zbus::Connection, String), String> {
        if let Some(l) = &self.logind {
            return Ok(l.clone());
        }
        let conn = zbus::Connection::system()
            .await
            .map_err(|e| e.to_string())?;
        let by_pid = conn
            .call_method(
                Some(LOGIND),
                "/org/freedesktop/login1",
                Some("org.freedesktop.login1.Manager"),
                "GetSessionByPID",
                &(std::process::id(),),
            )
            .await;
        // A shell started by `systemd --user` is in no session scope: `auto`
        // is then the user's graphical session.
        let session = by_pid
            .ok()
            .and_then(|m| {
                m.body()
                    .deserialize::<zbus::zvariant::OwnedObjectPath>()
                    .ok()
            })
            .map_or_else(
                || "/org/freedesktop/login1/session/auto".to_owned(),
                |p| p.to_string(),
            );
        self.logind = Some((conn, session));
        self.logind.clone().ok_or_else(String::new)
    }
}

fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

impl DisplayIo for SysIo {
    fn backlights(&mut self) -> Vec<Backlight> {
        let Ok(dir) = std::fs::read_dir(&self.sysfs) else {
            return Vec::new();
        };
        dir.flatten()
            .filter_map(|entry| {
                let path = entry.path();
                Some(Backlight {
                    name: entry.file_name().into_string().ok()?,
                    kind: std::fs::read_to_string(path.join("type"))
                        .unwrap_or_default()
                        .trim()
                        .to_owned(),
                    max: Self::read_u32(&path.join("max_brightness"))?,
                })
            })
            .collect()
    }

    fn read_raw(&mut self, name: &str) -> Option<u32> {
        Self::read_u32(&self.sysfs.join(name).join("brightness"))
    }

    async fn write_raw(&mut self, name: &str, raw: u32) -> Result<(), String> {
        let (conn, session) = self.logind().await?;
        let result = conn
            .call_method(
                Some(LOGIND),
                session.as_str(),
                Some("org.freedesktop.login1.Session"),
                "SetBrightness",
                &("backlight", name, raw),
            )
            .await;
        if result.is_err() {
            // logind restarted or the session changed: look it up again.
            self.logind = None;
        }
        result.map(drop).map_err(|e| e.to_string())
    }

    fn night_light_available(&mut self) -> bool {
        self.night_bin = std::env::var_os("PATH")
            .and_then(|path| find_in_path(&path, NIGHT_LIGHT_BIN, is_executable));
        self.night_bin.is_some()
    }

    async fn night_start(&mut self) -> Result<(), String> {
        let bin = self.night_bin.clone().ok_or("not installed")?;
        let child = tokio::process::Command::new(bin)
            .args(["-t", NIGHT_LIGHT_KELVIN])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| e.to_string())?;
        self.child = Some(child);
        Ok(())
    }

    async fn night_stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            // Kills and waits: no zombie.
            if let Err(e) = child.kill().await {
                tracing::debug!(%e, "{NIGHT_LIGHT_BIN} was already gone");
            }
        }
    }

    async fn night_exited(&mut self) {
        match &mut self.child {
            Some(child) => {
                let status = child.wait().await;
                tracing::debug!(?status, "{NIGHT_LIGHT_BIN} exit status");
                self.child = None;
            }
            None => std::future::pending().await,
        }
    }
}

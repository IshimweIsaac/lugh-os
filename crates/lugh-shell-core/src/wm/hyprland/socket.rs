//! [`resolve_socket_dir`]: where a Hyprland instance keeps its sockets.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::REQUEST_SOCKET;
use crate::wm::WmError;

/// Finds the socket directory for an instance signature: the first of
/// `<runtime_dir>/hypr/<sig>` and `/tmp/hypr/<sig>` for which `exists`
/// holds. Kept free of process state for testing; see
/// [`HyprlandAdapter::from_env`].
pub fn resolve_socket_dir(
    runtime_dir: Option<&OsStr>,
    signature: Option<&OsStr>,
    exists: impl Fn(&Path) -> bool,
) -> Result<PathBuf, WmError> {
    let sig = signature
        .filter(|s| !s.is_empty())
        .ok_or_else(|| WmError::Unavailable("HYPRLAND_INSTANCE_SIGNATURE is not set".into()))?;
    let sig_path = Path::new(sig);
    if sig_path.components().count() != 1 || sig_path.file_name() != Some(sig) {
        return Err(WmError::Unavailable(format!(
            "invalid HYPRLAND_INSTANCE_SIGNATURE {sig:?}"
        )));
    }
    let mut candidates = Vec::with_capacity(2);
    if let Some(rt) = runtime_dir.map(Path::new).filter(|p| p.is_absolute()) {
        candidates.push(rt.join("hypr").join(sig));
    }
    candidates.push(Path::new("/tmp/hypr").join(sig));
    candidates
        .iter()
        .find(|dir| exists(&dir.join(REQUEST_SOCKET)))
        .cloned()
        .ok_or_else(|| {
            WmError::Unavailable(format!("no Hyprland socket in {}", show_paths(&candidates)))
        })
}

fn show_paths(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(" or ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socket_dir_prefers_runtime_dir() {
        let got = resolve_socket_dir(
            Some(OsStr::new("/run/user/1000")),
            Some(OsStr::new("abc_123_456")),
            |_| true,
        )
        .unwrap();
        assert_eq!(got, Path::new("/run/user/1000/hypr/abc_123_456"));
    }

    #[test]
    fn socket_dir_falls_back_to_tmp() {
        let got = resolve_socket_dir(
            Some(OsStr::new("/run/user/1000")),
            Some(OsStr::new("sig")),
            |p| p.starts_with("/tmp"),
        )
        .unwrap();
        assert_eq!(got, Path::new("/tmp/hypr/sig"));
        let got = resolve_socket_dir(None, Some(OsStr::new("sig")), |_| true).unwrap();
        assert_eq!(got, Path::new("/tmp/hypr/sig"));
    }

    #[test]
    fn socket_dir_errors() {
        let err = |rt: Option<&str>, sig: Option<&str>| {
            resolve_socket_dir(rt.map(OsStr::new), sig.map(OsStr::new), |_| true).is_err()
        };
        assert!(err(Some("/run/user/1000"), None));
        assert!(err(Some("/run/user/1000"), Some("")));
        assert!(err(Some("/run/user/1000"), Some("../../etc")));
        assert!(err(Some("/run/user/1000"), Some("a/b")));
        assert!(
            resolve_socket_dir(Some(OsStr::new("/r")), Some(OsStr::new("s")), |_| false).is_err()
        );
    }
}

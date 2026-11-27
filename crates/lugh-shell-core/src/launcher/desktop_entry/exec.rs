//! Reading the program out of `Exec` and checking `TryExec`.

use std::path::Path;

pub(super) fn exec_program(exec: &str) -> Option<&str> {
    let mut tokens = ExecTokens(exec);
    let mut prog = tokens.next()?;
    if base(prog) == "env" {
        prog = tokens
            .by_ref()
            .find(|t| !t.contains('=') && !t.starts_with('-'))?;
    }
    if base(prog) == "flatpak" {
        let mut app = None;
        for t in tokens {
            if let Some(cmd) = t.strip_prefix("--command=") {
                return Some(base(cmd));
            }
            if t != "run" && !t.starts_with('-') && !t.starts_with('@') && app.is_none() {
                app = Some(t);
            }
        }
        return app.map(|a| a.rsplit('.').next().unwrap_or(a));
    }
    Some(base(prog)).filter(|p| !p.is_empty())
}

/// Splits an `Exec` value into arguments: whitespace-separated, with
/// double-quoted arguments kept whole (quotes removed, inner escapes kept).
struct ExecTokens<'a>(&'a str);

impl<'a> Iterator for ExecTokens<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        let s = self.0.trim_start();
        if s.is_empty() {
            self.0 = s;
            return None;
        }
        if let Some(rest) = s.strip_prefix('"') {
            let end = rest.find('"').unwrap_or(rest.len());
            self.0 = rest.get(end + 1..).unwrap_or("");
            return Some(&rest[..end]);
        }
        let end = s.find(|c: char| c.is_ascii_whitespace()).unwrap_or(s.len());
        self.0 = &s[end..];
        Some(&s[..end])
    }
}

fn base(s: &str) -> &str {
    s.rsplit('/').next().unwrap_or(s)
}

pub(super) fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

//! `Exec` value parsing (Desktop Entry spec §The Exec key).

use std::path::Path;

use super::LaunchError;

/// A piece of one argument while tokenising: field codes are expanded in
/// both, but only an unquoted, stand-alone `%F`/`%U`/`%i` becomes several
/// arguments.
#[derive(Debug, Default)]
struct Arg {
    text: String,
    quoted: bool,
}

/// Splits an `Exec` value into arguments per the Desktop Entry spec: space
/// separated; `"…"` quotes, inside which `\"`, `` \` ``, `\$` and `\\` are
/// escapes. A backslash outside quotes escapes the next character (as a
/// shell would), which the spec does not require but real entries rely on.
///
/// `exec` must already have the desktop-file string escapes (`\s`, `\n`,
/// `\t`, `\r`, `\\`) decoded, as any desktop-entry parser does.
fn tokenize(exec: &str) -> Result<Vec<Arg>, LaunchError> {
    let invalid = |reason| LaunchError::InvalidExec {
        exec: exec.to_owned(),
        reason,
    };
    let mut args = Vec::new();
    let mut cur: Option<Arg> = None;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' | '\n' => args.extend(cur.take()),
            '"' => {
                let arg = cur.get_or_insert_with(Arg::default);
                arg.quoted = true;
                loop {
                    match chars.next() {
                        None => return Err(invalid("unterminated quote")),
                        Some('"') => break,
                        Some('\\') => match chars.peek() {
                            Some(&e @ ('"' | '`' | '$' | '\\')) => {
                                arg.text.push(e);
                                chars.next();
                            }
                            _ => arg.text.push('\\'),
                        },
                        Some(other) => arg.text.push(other),
                    }
                }
            }
            '\\' => {
                let arg = cur.get_or_insert_with(Arg::default);
                arg.text.push(chars.next().unwrap_or('\\'));
            }
            other => cur.get_or_insert_with(Arg::default).text.push(other),
        }
    }
    args.extend(cur);
    Ok(args)
}

/// Converts a `file://` URL to a local path (percent-decoded); `None` for
/// other schemes or remote hosts.
pub fn file_url_to_path(url: &str) -> Option<String> {
    let rest = url.strip_prefix("file://")?;
    let path = if rest.starts_with('/') {
        rest
    } else {
        rest.strip_prefix("localhost")?
    };
    if !path.starts_with('/') {
        return None;
    }
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| char::from(b).to_digit(16);
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push(u8::try_from(h * 16 + l).unwrap_or(b'?'));
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    Some(String::from_utf8_lossy(&out).into_owned())
}

/// Builds the argument vector for a desktop entry.
///
/// - `exec`: the `Exec` value (desktop-file string escapes already decoded).
/// - `files` / `urls`: what to open. `%f`/`%F` receive `files` plus local
///   `file://` URLs converted to paths; `%u`/`%U` receive `urls` plus
///   `files` (a path is a valid `%u` argument).
/// - `icon`: the `Icon` value, for `%i` (`--icon <icon>`).
/// - `name`: the translated `Name`, for `%c`.
/// - `desktop_path`: the `.desktop` file, for `%k`.
///
/// Field codes: `%f %F %u %U %i %c %k %%`. The deprecated `%d %D %n %N %v %m`
/// and unknown codes are removed. A stand-alone unquoted `%f`/`%u`/`%c`/`%k`
/// that expands to nothing is dropped; a quoted one becomes an empty
/// argument. `%F`/`%U`/`%i` embedded in a longer argument expand to their
/// first value only. When only `%f`/`%u` is present and several items are
/// given, the first is used (the spec would start one instance per item).
pub fn exec_to_argv(
    exec: &str,
    files: &[String],
    urls: &[String],
    icon: Option<&str>,
    name: &str,
    desktop_path: Option<&Path>,
) -> Result<Vec<String>, LaunchError> {
    let file_args: Vec<String> = files
        .iter()
        .cloned()
        .chain(urls.iter().filter_map(|u| file_url_to_path(u)))
        .collect();
    let url_args: Vec<String> = urls.iter().chain(files).cloned().collect();
    let icon = icon.filter(|i| !i.is_empty());
    let icon_args: Vec<String> = icon
        .map(|i| vec!["--icon".to_owned(), i.to_owned()])
        .unwrap_or_default();
    let desktop = desktop_path.map(|p| p.to_string_lossy().into_owned());

    let mut argv = Vec::new();
    for arg in tokenize(exec)? {
        if !arg.quoted {
            let list = match arg.text.as_str() {
                "%F" => Some(&file_args),
                "%U" => Some(&url_args),
                "%i" => Some(&icon_args),
                _ => None,
            };
            if let Some(list) = list {
                argv.extend_from_slice(list);
                continue;
            }
        }
        let mut out = String::with_capacity(arg.text.len());
        let mut had_code = false;
        let mut chars = arg.text.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            let Some(code) = chars.next() else {
                out.push('%');
                break;
            };
            if code == '%' {
                out.push('%');
                continue;
            }
            had_code = true;
            match code {
                'f' | 'F' => out.push_str(file_args.first().map_or("", String::as_str)),
                'u' | 'U' => out.push_str(url_args.first().map_or("", String::as_str)),
                'i' => out.push_str(icon.unwrap_or_default()),
                'c' => out.push_str(name),
                'k' => out.push_str(desktop.as_deref().unwrap_or_default()),
                'd' | 'D' | 'n' | 'N' | 'v' | 'm' => {}
                other => tracing::debug!(code = %other, exec, "dropping unknown field code"),
            }
        }
        if out.is_empty() && had_code && !arg.quoted {
            continue;
        }
        argv.push(out);
    }
    if argv.is_empty() {
        return Err(LaunchError::EmptyCommand);
    }
    Ok(argv)
}

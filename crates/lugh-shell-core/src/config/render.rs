//! Saving: overlaying known keys on the read document, and TOML output
//! (the workspace builds `toml` without its `display` feature).

use std::fmt::Write as _;

use toml::{Table, Value};

/// Tables whose keys are data (ids, chords), not schema fields: on save,
/// entries missing from the new value are removed rather than kept.
fn is_map(path: &[&str]) -> bool {
    matches!(
        path,
        ["bindings", "lugh" | "focus" | "user"] | ["notifications", "per_app"]
    )
}

/// Overlays `new` onto `doc`, keeping keys of `doc` that `new` lacks except
/// inside [`is_map`] tables.
pub(super) fn merge(doc: &mut Table, new: Table, path: &[&str]) {
    if is_map(path) {
        doc.retain(|k, _| new.contains_key(k));
    }
    for (k, v) in new {
        match (doc.get_mut(&k), v) {
            (Some(Value::Table(old)), Value::Table(new_t)) => {
                let mut sub: Vec<&str> = path.to_vec();
                sub.push(&k);
                merge(old, new_t, &sub);
            }
            (_, v) => {
                doc.insert(k, v);
            }
        }
    }
}
/// Renders a document: top-level values first, then `[section]` tables.
/// Arrays of tables are written inline.
pub(super) fn render_document(doc: &Table) -> String {
    let mut out = String::new();
    render_table(&mut out, doc, &mut Vec::new());
    out
}

fn render_table(out: &mut String, table: &Table, path: &mut Vec<String>) {
    for (k, v) in table {
        if !matches!(v, Value::Table(_)) {
            let _ = writeln!(out, "{} = {}", key_text(k), inline(v));
        }
    }
    for (k, v) in table {
        if let Value::Table(t) = v {
            path.push(key_text(k));
            if !out.is_empty() {
                out.push('\n');
            }
            let _ = writeln!(out, "[{}]", path.join("."));
            render_table(out, t, path);
            path.pop();
        }
    }
}

/// A key, bare when possible.
pub(super) fn key_text(k: &str) -> String {
    if !k.is_empty()
        && k.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        k.to_owned()
    } else {
        quote(k)
    }
}

fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A value in inline form.
pub(super) fn inline(v: &Value) -> String {
    match v {
        Value::String(s) => quote(s),
        Value::Integer(n) => n.to_string(),
        Value::Float(f) if f.is_nan() => "nan".to_owned(),
        Value::Float(f) if f.is_infinite() => if *f > 0.0 { "inf" } else { "-inf" }.to_owned(),
        Value::Float(f) => {
            let s = format!("{f:?}");
            if s.contains(['.', 'e', 'E']) {
                s
            } else {
                format!("{s}.0")
            }
        }
        Value::Boolean(b) => b.to_string(),
        Value::Datetime(d) => d.to_string(),
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(inline).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Table(t) => {
            if t.is_empty() {
                return "{}".to_owned();
            }
            let items: Vec<String> = t
                .iter()
                .map(|(k, v)| format!("{} = {}", key_text(k), inline(v)))
                .collect();
            format!("{{ {} }}", items.join(", "))
        }
    }
}

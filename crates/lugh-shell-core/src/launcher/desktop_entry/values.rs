//! Value decoding: escapes, lists and booleans.

pub(super) fn set_once(slot: &mut Option<String>, value: &str) {
    if slot.is_none() {
        *slot = non_empty(unescape(value));
    }
}

pub(super) fn non_empty(s: String) -> Option<String> {
    Some(s).filter(|s| !s.is_empty())
}

pub(super) fn parse_bool(v: &str) -> bool {
    matches!(v.trim(), "true" | "1")
}

/// Expands `\s \n \t \r \\` (and `\;`). Unknown escapes keep the character.
pub(super) fn unescape(v: &str) -> String {
    let v = v.trim_end();
    if !v.contains('\\') {
        return v.to_owned();
    }
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// Splits a `;`-separated list (`\;` is a literal semicolon), unescaping each
/// element and dropping empty ones.
pub(super) fn split_list(v: &str) -> Vec<String> {
    let v = v.trim_end();
    let mut items = Vec::new();
    let mut start = 0;
    let bytes = v.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b';' => {
                push_item(&mut items, &v[start..i]);
                i += 1;
                start = i;
            }
            _ => i += 1,
        }
    }
    if start < v.len() {
        push_item(&mut items, &v[start..]);
    }
    items
}

fn push_item(items: &mut Vec<String>, raw: &str) {
    let s = unescape(raw.trim());
    if !s.is_empty() {
        items.push(s);
    }
}

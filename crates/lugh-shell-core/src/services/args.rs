//! Argument helpers for `Service::call` implementations.

use super::{CallError, Value};

fn missing(i: usize, want: &str) -> CallError {
    CallError::BadArgs(format!("argument {i}: expected {want}"))
}
/// String at position `i`.
pub fn string(args: &[Value], i: usize) -> Result<String, CallError> {
    args.get(i)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| missing(i, "a string"))
}
/// Optional string at position `i` (absent or `null` ⇒ `""`).
#[must_use]
pub fn string_or_empty(args: &[Value], i: usize) -> String {
    args.get(i)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}
/// Bool at position `i`.
pub fn bool(args: &[Value], i: usize) -> Result<bool, CallError> {
    args.get(i)
        .and_then(Value::as_bool)
        .ok_or_else(|| missing(i, "a bool"))
}
/// Number at position `i`.
pub fn f64(args: &[Value], i: usize) -> Result<f64, CallError> {
    args.get(i)
        .and_then(Value::as_f64)
        .ok_or_else(|| missing(i, "a number"))
}
/// Integer at position `i` (accepts `3` and `3.0`).
pub fn i64(args: &[Value], i: usize) -> Result<i64, CallError> {
    let v = args.get(i).ok_or_else(|| missing(i, "an integer"))?;
    #[allow(clippy::cast_possible_truncation)]
    v.as_i64()
        .or_else(|| v.as_f64().filter(|f| f.fract() == 0.0).map(|f| f as i64))
        .ok_or_else(|| missing(i, "an integer"))
}

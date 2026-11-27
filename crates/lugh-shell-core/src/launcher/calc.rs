//! The launcher calculator: a small expression evaluator and unit converter,
//! dependency-free.
//!
//! Expressions: `+ - * / % ^` (also `×`, `÷`, `−`, `**`), parentheses, unary
//! minus, decimals and exponents (`1.5e3`), implicit multiplication (`2pi`,
//! `3(4+1)`), functions `sqrt abs ln log sin cos tan round floor ceil`
//! (radians; `log` is base 10) and constants `pi`, `e`. `^` binds tighter
//! than unary minus and is right-associative (`-2^2 = -4`, `2^3^2 = 512`).
//!
//! Conversions: `<number> <unit> in|to|as <unit>` for length, mass,
//! temperature, data and time. Currency is not converted: rates are never
//! fetched silently (spec), so currency queries give
//! [`CalcError::CurrencyUnsupported`].

mod parser;
#[cfg(test)]
mod tests;
mod units;

pub use parser::eval;
use units::convert;

/// Why an input is not a calculation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CalcError {
    /// Nothing to evaluate.
    #[error("empty expression")]
    Empty,
    /// Malformed expression; the byte offset where parsing stopped.
    #[error("syntax error at {0}")]
    Syntax(usize),
    /// An identifier that is neither a function nor a constant.
    #[error("unknown name ‘{0}’")]
    UnknownName(String),
    /// Division or modulo by zero.
    #[error("division by zero")]
    DivisionByZero,
    /// The result is not a finite real number (`sqrt(-1)`, overflow).
    #[error("result is not a finite number")]
    Domain,
    /// A unit name that is not in the table.
    #[error("unknown unit ‘{0}’")]
    UnknownUnit(String),
    /// Units of different kinds (`km in kg`).
    #[error("cannot convert {0} to {1}")]
    IncompatibleUnits(String, String),
    /// Currency conversion needs cached rates, which are not available.
    #[error("currency conversion needs cached exchange rates")]
    CurrencyUnsupported,
}

/// A calculator answer for the launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalcAnswer {
    /// What to show (`"1024"`, `"3.106855961 mi"`).
    pub display: String,
    /// What Enter copies (the bare number).
    pub value: String,
}

/// The calculator result for launcher text, or `None` when the text is not a
/// calculation. Without a leading `=`, plain expressions need an operator or
/// a parenthesis (so `7zip`, `e2` or `42` stay app searches); conversions are
/// recognised by their `in`/`to`/`as` shape.
pub fn answer(text: &str) -> Option<CalcAnswer> {
    let text = text.trim();
    let (explicit, body) = match text.strip_prefix('=') {
        Some(rest) => (true, rest.trim()),
        None => (false, text),
    };
    if body.is_empty()
        || !body
            .bytes()
            .any(|b| b.is_ascii_digit() || b.is_ascii_alphabetic())
    {
        return None;
    }
    if let Some(conv) = convert(body) {
        let (value, unit) = conv.ok()?;
        let v = format_number(value);
        return Some(CalcAnswer {
            display: format!("{v} {}", unit.symbol),
            value: v,
        });
    }
    if !explicit {
        let has_op = body.contains(['+', '-', '*', '/', '%', '^', '(', '×', '÷', '−']);
        if !has_op || !body.bytes().any(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    let v = format_number(eval(body).ok()?);
    if !explicit && v == body {
        return None; // "-5" is not worth a result row
    }
    Some(CalcAnswer {
        display: v.clone(),
        value: v,
    })
}

/// Formats a number for display: integers up to 2^53 exactly, everything
/// else with at most 10 significant digits, trailing zeros trimmed, and
/// scientific notation below 1e-9 or from 1e15.
pub fn format_number(x: f64) -> String {
    if x == 0.0 || !x.is_finite() {
        return if x.is_nan() {
            "NaN".into()
        } else if x == 0.0 {
            "0".into()
        } else {
            x.to_string()
        };
    }
    let abs = x.abs();
    if abs < 9_007_199_254_740_992.0 && x.fract() == 0.0 && abs < 1e15 {
        return format!("{x:.0}");
    }
    if !(1e-9..1e15).contains(&abs) {
        let s = format!("{x:.9e}");
        let (mant, exp) = s.split_once('e').unwrap_or((&s, "0"));
        return format!("{}e{exp}", trim_zeros(mant));
    }
    let mag = abs.log10().floor() as i32;
    let decimals = usize::try_from(9 - mag).unwrap_or(0);
    let s = format!("{x:.decimals$}");
    let s = trim_zeros(&s);
    if s == "-0" { "0".into() } else { s.to_owned() }
}

fn trim_zeros(s: &str) -> &str {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        s
    }
}

fn finite(v: f64) -> Result<f64, CalcError> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(CalcError::Domain)
    }
}

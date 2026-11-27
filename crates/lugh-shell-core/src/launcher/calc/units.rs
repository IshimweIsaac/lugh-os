//! Unit table and `<number> <unit> in <unit>` conversion.

use std::fmt;

use super::{CalcError, finite};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dim {
    Length,
    Mass,
    Temperature,
    Data,
    Time,
}

impl fmt::Display for Dim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Length => "length",
            Self::Mass => "mass",
            Self::Temperature => "temperature",
            Self::Data => "data size",
            Self::Time => "time",
        })
    }
}

/// A unit: `value_in_base = value * factor + offset`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Unit {
    pub(super) symbol: &'static str,
    dim: Dim,
    factor: f64,
    offset: f64,
}

const fn u(symbol: &'static str, dim: Dim, factor: f64) -> Unit {
    Unit {
        symbol,
        dim,
        factor,
        offset: 0.0,
    }
}

/// `(names, unit)`; names are lowercase.
const UNITS: &[(&[&str], Unit)] = &[
    (
        &[
            "mm",
            "millimeter",
            "millimeters",
            "millimetre",
            "millimetres",
        ],
        u("mm", Dim::Length, 0.001),
    ),
    (
        &[
            "cm",
            "centimeter",
            "centimeters",
            "centimetre",
            "centimetres",
        ],
        u("cm", Dim::Length, 0.01),
    ),
    (
        &["m", "meter", "meters", "metre", "metres"],
        u("m", Dim::Length, 1.0),
    ),
    (
        &["km", "kilometer", "kilometers", "kilometre", "kilometres"],
        u("km", Dim::Length, 1000.0),
    ),
    (
        &["in", "inch", "inches", "\""],
        u("in", Dim::Length, 0.0254),
    ),
    (&["ft", "foot", "feet", "'"], u("ft", Dim::Length, 0.3048)),
    (&["yd", "yard", "yards"], u("yd", Dim::Length, 0.9144)),
    (&["mi", "mile", "miles"], u("mi", Dim::Length, 1609.344)),
    (
        &["mg", "milligram", "milligrams"],
        u("mg", Dim::Mass, 0.001),
    ),
    (&["g", "gram", "grams"], u("g", Dim::Mass, 1.0)),
    (
        &["kg", "kilogram", "kilograms", "kilo", "kilos"],
        u("kg", Dim::Mass, 1000.0),
    ),
    (
        &["lb", "lbs", "pound", "pounds"],
        u("lb", Dim::Mass, 453.592_37),
    ),
    (
        &["oz", "ounce", "ounces"],
        u("oz", Dim::Mass, 28.349_523_125),
    ),
    (
        &["c", "°c", "celsius"],
        Unit {
            symbol: "°C",
            dim: Dim::Temperature,
            factor: 1.0,
            offset: 273.15,
        },
    ),
    (
        &["f", "°f", "fahrenheit"],
        Unit {
            symbol: "°F",
            dim: Dim::Temperature,
            factor: 5.0 / 9.0,
            offset: 273.15 - 32.0 * 5.0 / 9.0,
        },
    ),
    (&["k", "kelvin"], u("K", Dim::Temperature, 1.0)),
    (&["b", "byte", "bytes"], u("B", Dim::Data, 1.0)),
    (&["kb", "kilobyte", "kilobytes"], u("KB", Dim::Data, 1e3)),
    (&["mb", "megabyte", "megabytes"], u("MB", Dim::Data, 1e6)),
    (&["gb", "gigabyte", "gigabytes"], u("GB", Dim::Data, 1e9)),
    (&["tb", "terabyte", "terabytes"], u("TB", Dim::Data, 1e12)),
    (
        &["kib", "kibibyte", "kibibytes"],
        u("KiB", Dim::Data, 1024.0),
    ),
    (
        &["mib", "mebibyte", "mebibytes"],
        u("MiB", Dim::Data, 1_048_576.0),
    ),
    (
        &["gib", "gibibyte", "gibibytes"],
        u("GiB", Dim::Data, 1_073_741_824.0),
    ),
    (
        &["tib", "tebibyte", "tebibytes"],
        u("TiB", Dim::Data, 1_099_511_627_776.0),
    ),
    (
        &["s", "sec", "secs", "second", "seconds"],
        u("s", Dim::Time, 1.0),
    ),
    (
        &["min", "mins", "minute", "minutes"],
        u("min", Dim::Time, 60.0),
    ),
    (
        &["h", "hr", "hrs", "hour", "hours"],
        u("h", Dim::Time, 3600.0),
    ),
    (&["d", "day", "days"], u("day", Dim::Time, 86_400.0)),
    (&["wk", "week", "weeks"], u("week", Dim::Time, 604_800.0)),
];

/// ISO codes recognised only to say "not supported" instead of failing oddly.
const CURRENCIES: &[&str] = &[
    "usd", "eur", "gbp", "jpy", "cny", "inr", "cad", "aud", "chf", "rwf", "kes", "ugx", "tzs",
    "ngn", "zar", "xof", "xaf", "bif", "cdf", "etb", "ghs", "egp", "mad", "brl", "mxn", "rub",
    "try", "krw", "sek", "nok", "dkk", "pln",
];

fn unit(name: &str) -> Result<&'static Unit, CalcError> {
    UNITS
        .iter()
        .find(|(names, _)| names.contains(&name))
        .map(|(_, u)| u)
        .ok_or_else(|| {
            if CURRENCIES.contains(&name) {
                CalcError::CurrencyUnsupported
            } else {
                CalcError::UnknownUnit(name.to_owned())
            }
        })
}

/// Converts `<number> <unit> in|to|as|into <unit>`. `None` when the text does
/// not have that shape; `Some(Err)` for unknown or incompatible units and
/// currency.
pub(super) fn convert(text: &str) -> Option<Result<(f64, &'static Unit), CalcError>> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    let n = words.len();
    if !(3..=4).contains(&n) || !matches!(words[n - 2], "in" | "to" | "as" | "into") {
        return None;
    }
    let to_name = words[n - 1];
    let (num, from_name) = if n == 4 {
        (words[0], words[1])
    } else {
        // glued: "5km", "-3.5°c", "10'"
        let w = words[0];
        let split = w
            .char_indices()
            .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (i == 0 && (c == '-' || c == '+'))))
            .map(|(i, _)| i)?;
        (&w[..split], &w[split..])
    };
    let value: f64 = num.parse().ok().filter(|v: &f64| v.is_finite())?;
    Some(convert_value(value, from_name, to_name))
}

fn convert_value(value: f64, from: &str, to: &str) -> Result<(f64, &'static Unit), CalcError> {
    let f = unit(from)?;
    let t = unit(to)?;
    if f.dim != t.dim {
        return Err(CalcError::IncompatibleUnits(
            f.dim.to_string(),
            t.dim.to_string(),
        ));
    }
    let base = value * f.factor + f.offset;
    Ok((finite((base - t.offset) / t.factor)?, t))
}

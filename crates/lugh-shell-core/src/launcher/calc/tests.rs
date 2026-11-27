use super::*;

fn ev(s: &str) -> f64 {
    eval(s).unwrap_or_else(|e| panic!("{s}: {e}"))
}

fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9 * b.abs().max(1.0)
}

#[test]
fn precedence_and_associativity() {
    assert_eq!(ev("1 + 2 * 3"), 7.0);
    assert_eq!(ev("(1 + 2) * 3"), 9.0);
    assert_eq!(ev("10 - 4 - 3"), 3.0);
    assert_eq!(ev("100 / 10 / 5"), 2.0);
    assert_eq!(ev("2 ^ 3 ^ 2"), 512.0);
    assert_eq!(ev("-2 ^ 2"), -4.0);
    assert_eq!(ev("(-2) ^ 2"), 4.0);
    assert_eq!(ev("2 ^ -1"), 0.5);
    assert_eq!(ev("2**10"), 1024.0);
    assert_eq!(ev("7 % 3"), 1.0);
    assert_eq!(ev("--3"), 3.0);
    assert_eq!(ev("+3 - -3"), 6.0);
    assert_eq!(ev("1.5e3 + .5"), 1500.5);
    assert_eq!(ev("6 ÷ 2 × 3 − 1"), 8.0);
}

#[test]
fn functions_constants_implicit_mul() {
    assert_eq!(ev("sqrt(16)"), 4.0);
    assert_eq!(ev("sqrt 16 + 1"), 5.0);
    assert_eq!(ev("abs(-3)"), 3.0);
    assert!(approx(ev("ln(e)"), 1.0));
    assert_eq!(ev("log(1000)"), 3.0);
    assert_eq!(ev("sin(pi)"), 0.0);
    assert_eq!(ev("cos(0)"), 1.0);
    assert!(approx(ev("tan(pi/4)"), 1.0));
    assert_eq!(ev("round(2.5) + floor(1.9) + ceil(1.1)"), 6.0);
    assert!(approx(ev("2pi"), std::f64::consts::TAU));
    assert_eq!(ev("3(4+1)"), 15.0);
    assert_eq!(ev("(1+2)(3)"), 9.0);
    assert!(approx(ev("2e"), 2.0 * std::f64::consts::E));
    assert!(approx(ev("PI"), std::f64::consts::PI));
}

#[test]
fn errors() {
    assert_eq!(eval(""), Err(CalcError::Empty));
    assert_eq!(eval("1 / 0"), Err(CalcError::DivisionByZero));
    assert_eq!(eval("1 % 0"), Err(CalcError::DivisionByZero));
    assert_eq!(eval("sqrt(-1)"), Err(CalcError::Domain));
    assert_eq!(eval("10^400"), Err(CalcError::Domain));
    assert_eq!(eval("foo(2)"), Err(CalcError::UnknownName("foo".into())));
    assert!(matches!(eval("(1 + 2"), Err(CalcError::Syntax(_))));
    assert!(matches!(eval("1 +"), Err(CalcError::Syntax(_))));
    assert!(matches!(eval("1 2 )"), Err(CalcError::Syntax(_))));
    assert!(matches!(eval("3 $ 4"), Err(CalcError::Syntax(2))));
    assert!(matches!(eval("1..2"), Err(CalcError::Syntax(0))));
}

#[test]
fn formatting() {
    assert_eq!(format_number(1024.0), "1024");
    assert_eq!(format_number(0.1 + 0.2), "0.3");
    assert_eq!(format_number(1.0 / 3.0), "0.3333333333");
    assert_eq!(format_number(2.0 / 3.0 * 100.0), "66.66666667");
    assert_eq!(format_number(-2.5), "-2.5");
    assert_eq!(format_number(2f64.powi(40)), "1099511627776");
    assert_eq!(format_number(1e20), "1e20");
    assert_eq!(format_number(1.23456789012e-12), "1.23456789e-12");
    assert_eq!(format_number(-0.0), "0");
    assert_eq!(format_number(9.999_999_999_9), "10");
    assert_eq!(format_number(std::f64::consts::PI), "3.141592654");
}

#[test]
fn conversions() {
    let c = |s: &str| {
        let (v, u) = convert(s).unwrap().unwrap();
        format!("{} {}", format_number(v), u.symbol)
    };
    assert_eq!(c("5 km in mi"), "3.106855961 mi");
    assert_eq!(c("5km to mi"), "3.106855961 mi");
    assert_eq!(c("12 in in cm"), "30.48 cm");
    assert_eq!(c("1 mile to feet"), "5280 ft");
    assert_eq!(c("1 kg in lb"), "2.204622622 lb");
    assert_eq!(c("16 oz to g"), "453.59237 g");
    assert_eq!(c("100 C to F"), "212 °F");
    assert_eq!(c("-40 f in c"), "-40 °C");
    assert_eq!(c("0 k in c"), "-273.15 °C");
    assert_eq!(c("1 GiB in MB"), "1073.741824 MB");
    assert_eq!(c("1 GB as MiB"), "953.6743164 MiB");
    assert_eq!(c("90 min in h"), "1.5 h");
    assert_eq!(c("2 days in s"), "172800 s");
    assert_eq!(c("3.5 yd into m"), "3.2004 m");
}

#[test]
fn conversion_errors() {
    assert_eq!(
        convert("30 usd in rwf"),
        Some(Err(CalcError::CurrencyUnsupported))
    );
    assert_eq!(
        convert("5 km in kg"),
        Some(Err(CalcError::IncompatibleUnits(
            "length".into(),
            "mass".into()
        )))
    );
    assert_eq!(
        convert("5 parsec in m"),
        Some(Err(CalcError::UnknownUnit("parsec".into())))
    );
    assert_eq!(convert("five km in mi"), None);
    assert_eq!(convert("open folder in files"), None);
    assert_eq!(convert("km in mi"), None);
}

#[test]
fn launcher_answers() {
    let a = |s: &str| answer(s).map(|a| a.display);
    assert_eq!(a("2+2"), Some("4".into()));
    assert_eq!(a("= 2^10"), Some("1024".into()));
    assert_eq!(a("=pi"), Some("3.141592654".into()));
    assert_eq!(a("sqrt(2)"), Some("1.414213562".into()));
    assert_eq!(a("5 km in mi"), Some("3.106855961 mi".into()));
    assert_eq!(answer("5 km in mi").unwrap().value, "3.106855961");
    assert_eq!(a("30 usd in rwf"), None);
    assert_eq!(a("42"), None, "a bare number is not a calculation");
    assert_eq!(a("-5"), None);
    assert_eq!(a("7zip"), None);
    assert_eq!(a("e2"), None);
    assert_eq!(a("pi"), None);
    assert_eq!(a("firefox"), None);
    assert_eq!(a("1/0"), None);
    assert_eq!(a("="), None);
    assert_eq!(a("+"), None);
}

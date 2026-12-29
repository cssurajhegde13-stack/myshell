//! Units and money: `5 km to miles`, `72 f in c`, `100 usd to inr`.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Length,
    Mass,
    Volume,
    Area,
    Speed,
    Time,
    Data,
    Energy,
    Power,
    Pressure,
    Heat,
}
/// What it is called in the answer, how many of the usual unit it is, and the words for it.
struct Unit(Kind, &'static str, f64, &'static [&'static str]);

use Kind::*;
const UNITS: &[Unit] = &[
    Unit(Length, "mm", 0.001, &["mm", "millimetre", "millimeter"]),
    Unit(Length, "cm", 0.01, &["cm", "centimetre", "centimeter"]),
    Unit(Length, "m", 1.0, &["m", "metre", "meter"]),
    Unit(Length, "km", 1000.0, &["km", "kilometre", "kilometer", "kms"]),
    Unit(Length, "in", 0.0254, &["in", "inch", "inches", "\""]),
    Unit(Length, "ft", 0.3048, &["ft", "foot", "feet", "'"]),
    Unit(Length, "yd", 0.9144, &["yd", "yard"]),
    Unit(Length, "mi", 1609.344, &["mi", "mile"]),
    Unit(Length, "nmi", 1852.0, &["nmi", "nautical mile"]),
    Unit(Mass, "mg", 0.000001, &["mg", "milligram"]),
    Unit(Mass, "g", 0.001, &["g", "gram", "gm", "gms"]),
    Unit(Mass, "kg", 1.0, &["kg", "kilo", "kilogram", "kgs"]),
    Unit(Mass, "t", 1000.0, &["t", "tonne", "ton"]),
    Unit(Mass, "quintal", 100.0, &["quintal"]),
    Unit(Mass, "oz", 0.028349523125, &["oz", "ounce"]),
    Unit(Mass, "lb", 0.45359237, &["lb", "lbs", "pound"]),
    Unit(Mass, "st", 6.35029318, &["st", "stone"]),
    Unit(Mass, "tola", 0.0116638038, &["tola"]),
    Unit(Volume, "ml", 0.001, &["ml", "millilitre", "milliliter"]),
    Unit(Volume, "l", 1.0, &["l", "litre", "liter", "ltr"]),
    Unit(Volume, "m³", 1000.0, &["m3", "m³", "cubic metre", "cubic meter"]),
    Unit(Volume, "tsp", 0.00492892159375, &["tsp", "teaspoon"]),
    Unit(Volume, "tbsp", 0.01478676478125, &["tbsp", "tablespoon"]),
    Unit(Volume, "fl oz", 0.0295735295625, &["fl oz", "floz", "fluid ounce"]),
    Unit(Volume, "cups", 0.2365882365, &["cup"]),
    Unit(Volume, "pt", 0.473176473, &["pt", "pint"]),
    Unit(Volume, "gal", 3.785411784, &["gal", "gallon"]),
    Unit(Area, "cm²", 0.0001, &["cm2", "cm²", "sq cm"]),
    Unit(Area, "m²", 1.0, &["m2", "m²", "sqm", "sq m", "square metre", "square meter"]),
    Unit(Area, "km²", 1e6, &["km2", "km²", "sq km", "square kilometre", "square kilometer"]),
    Unit(Area, "ft²", 0.09290304, &["ft2", "ft²", "sqft", "sq ft", "square foot", "square feet"]),
    Unit(Area, "mi²", 2589988.110336, &["mi2", "mi²", "sq mi", "square mile"]),
    Unit(Area, "ha", 10000.0, &["ha", "hectare"]),
    Unit(Area, "acres", 4046.8564224, &["ac", "acre"]),
    Unit(Speed, "km/h", 1.0 / 3.6, &["km/h", "kmh", "kph", "kmph"]),
    Unit(Speed, "mph", 0.44704, &["mph", "mi/h"]),
    Unit(Speed, "m/s", 1.0, &["m/s", "mps"]),
    Unit(Speed, "knots", 1852.0 / 3600.0, &["kn", "knot"]),
    Unit(Time, "ms", 0.001, &["ms", "millisecond"]),
    Unit(Time, "s", 1.0, &["s", "sec", "secs", "second"]),
    Unit(Time, "min", 60.0, &["min", "mins", "minute"]),
    Unit(Time, "h", 3600.0, &["h", "hr", "hrs", "hour"]),
    Unit(Time, "days", 86400.0, &["d", "day"]),
    Unit(Time, "weeks", 604800.0, &["wk", "week"]),
    Unit(Time, "years", 31557600.0, &["yr", "year"]),
    Unit(Data, "B", 1.0, &["b", "byte"]),
    Unit(Data, "KB", 1e3, &["kb", "kilobyte"]),
    Unit(Data, "MB", 1e6, &["mb", "megabyte"]),
    Unit(Data, "GB", 1e9, &["gb", "gigabyte"]),
    Unit(Data, "TB", 1e12, &["tb", "terabyte"]),
    Unit(Data, "KiB", 1024.0, &["kib"]),
    Unit(Data, "MiB", 1048576.0, &["mib"]),
    Unit(Data, "GiB", 1073741824.0, &["gib"]),
    Unit(Data, "TiB", 1099511627776.0, &["tib"]),
    Unit(Energy, "J", 1.0, &["j", "joule"]),
    Unit(Energy, "kJ", 1000.0, &["kj", "kilojoule"]),
    Unit(Energy, "cal", 4.184, &["cal"]),
    Unit(Energy, "kcal", 4184.0, &["kcal", "calorie"]),
    Unit(Energy, "Wh", 3600.0, &["wh"]),
    Unit(Energy, "kWh", 3.6e6, &["kwh"]),
    Unit(Power, "W", 1.0, &["w", "watt"]),
    Unit(Power, "kW", 1000.0, &["kw", "kilowatt"]),
    Unit(Power, "hp", 745.6998715822702, &["hp", "horsepower"]),
    Unit(Pressure, "Pa", 1.0, &["pa", "pascal"]),
    Unit(Pressure, "kPa", 1000.0, &["kpa"]),
    Unit(Pressure, "bar", 100000.0, &["bar"]),
    Unit(Pressure, "psi", 6894.757293168, &["psi"]),
    Unit(Pressure, "atm", 101325.0, &["atm"]),
    // These do not begin at the same zero, so they are worked out by hand.
    Unit(Heat, "°C", 0.0, &["c", "°c", "celsius"]),
    Unit(Heat, "°F", 1.0, &["f", "°f", "fahrenheit"]),
    Unit(Heat, "K", 2.0, &["k", "kelvin"]),
];

/// The code of a currency, its sign, and what people call it. Those the European Central Bank has rates for.
const MONEY: &[(&str, &str, &[&str])] = &[
    ("USD", "$", &["$", "us$", "dollar", "buck"]),
    ("EUR", "€", &["€", "euro"]),
    ("INR", "₹", &["₹", "rs", "rs.", "rupee"]),
    ("GBP", "£", &["£", "pound", "sterling", "quid"]),
    ("JPY", "¥", &["¥", "yen"]),
    ("CNY", "CN¥", &["yuan", "rmb", "renminbi"]),
    ("AUD", "A$", &["a$", "australian dollar"]),
    ("CAD", "C$", &["c$", "canadian dollar"]),
    ("SGD", "S$", &["s$", "singapore dollar"]),
    ("NZD", "NZ$", &["nz$"]),
    ("HKD", "HK$", &["hk$"]),
    ("CHF", "CHF ", &["franc", "swiss franc"]),
    ("KRW", "₩", &["₩", "won"]),
    ("THB", "฿", &["฿", "baht"]),
    ("IDR", "Rp ", &["rupiah"]),
    ("MYR", "RM ", &["ringgit"]),
    ("PHP", "₱", &["₱", "philippine peso"]),
    ("ILS", "₪", &["₪", "shekel"]),
    ("TRY", "₺", &["₺", "lira"]),
    ("PLN", "zł ", &["zł", "zloty"]),
    ("ZAR", "R ", &["rand"]),
    ("BRL", "R$", &["r$", "real"]),
    ("MXN", "MX$", &["mx$", "mexican peso"]),
    ("SEK", "SEK ", &["swedish krona"]),
    ("NOK", "NOK ", &["norwegian krone"]),
    ("DKK", "DKK ", &["danish krone"]),
    ("CZK", "Kč ", &["koruna"]),
    ("HUF", "Ft ", &["forint"]),
    ("RON", "RON ", &["leu"]),
    ("ISK", "ISK ", &[]),
];

/// What one US dollar is worth, and since when.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rates {
    /// The day they are from, `2026-12-28`.
    pub day: String,
    /// When they were fetched.
    pub at: i64,
    pub of: BTreeMap<String, f64>,
}
impl Rates {
    /// The answer of frankfurter.dev with the dollar as its base.
    pub fn read(json: &str, at: i64) -> Option<Rates> {
        let v: Value = serde_json::from_str(json).ok()?;
        let mut of: BTreeMap<String, f64> = v["rates"].as_object()?.iter().filter_map(|(k, r)| Some((k.clone(), r.as_f64().filter(|r| r.is_finite() && *r > 0.0)?))).collect();
        if of.is_empty() || v["base"].as_str() != Some("USD") {
            return None;
        }
        of.insert("USD".into(), 1.0);
        Some(Rates { day: v["date"].as_str().unwrap_or("").chars().take(10).collect(), at, of })
    }
    /// They change once on working days.
    pub fn old(&self, now: i64) -> bool {
        self.of.is_empty() || !(0..12 * 3600).contains(&(now - self.at))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// A number and its unit.
    Unit(f64, &'static str),
    /// An amount, the sign before it, and the code.
    Money(f64, &'static str, &'static str),
    /// Two currencies, but their rates are not known.
    Unknown,
}
impl Answer {
    pub fn money(&self) -> bool {
        matches!(self, Answer::Money(..) | Answer::Unknown)
    }
    /// As it is shown, with a point for decimals.
    pub fn show(&self) -> Option<String> {
        match self {
            Answer::Unit(v, u) => Some(format!("{} {u}", short(*v))),
            Answer::Money(v, sign, _) => Some(format!("{sign}{}", if v.abs() < 0.1 { short(*v) } else { format!("{v:.2}") })),
            Answer::Unknown => None,
        }
    }
}
/// Six digits that mean something, which is more than anybody needs.
fn short(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let whole = v.abs().log10().floor() as i32 + 1;
    let s = format!("{v:.*}", (6 - whole).clamp(0, 12) as usize);
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

fn is(word: &str, names: &[&str]) -> bool {
    names.iter().any(|n| *n == word || n.len() > 3 && word.strip_suffix('s').or(word.strip_suffix("es")) == Some(n))
}
fn unit(word: &str) -> Option<&'static Unit> {
    // `MB` and `mb` are the same to people, so capitals do not count.
    UNITS.iter().find(|u| is(word, u.3))
}
fn coin(word: &str) -> Option<(&'static str, &'static str)> {
    MONEY.iter().find(|m| m.0.eq_ignore_ascii_case(word) || is(word, m.2)).map(|m| (m.0, m.1))
}
/// A number at the beginning or the end, and what is left.
fn number(s: &str, comma: bool) -> Option<(f64, String)> {
    let part = |c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | ' ');
    let from = s.find(|c: char| c.is_ascii_digit() || c == '-' || c == '.')?;
    let rest = &s[from..];
    let sign = rest.starts_with('-') as usize;
    let to = rest[sign..].find(|c| !part(c)).map_or(rest.len(), |i| i + sign);
    let (n, after) = rest.split_at(to);
    let n: String = n.chars().filter(|c| *c != ' ').collect();
    let n = if comma { n.replace('.', "").replace(',', ".") } else { n.replace(',', "") };
    let v = n.parse::<f64>().ok().filter(|v| v.is_finite())?;
    let (before, after) = (s[..from].trim(), after.trim());
    // The unit stands on one side of it.
    (before.is_empty() || after.is_empty()).then(|| (v, format!("{before}{after}")))
}

/// `comma`: the user writes decimals with one. Nothing if it is not a question of this kind.
pub fn convert(q: &str, comma: bool, rates: Option<&Rates>) -> Option<Answer> {
    let q = q.trim().trim_end_matches(['?', '=']).trim().to_lowercase();
    let q = q.strip_prefix("convert ").or(q.strip_prefix("how much is ")).unwrap_or(&q);
    // The last one, so that `5 in in cm` is five inches.
    let (left, right) = [" to ", " in ", " into ", " = ", " as ", "->", "→"].iter().filter_map(|w| q.rfind(w).map(|i| (i, w.len()))).max().map(|(i, n)| (&q[..i], q[i + n..].trim()))?;
    let (v, from) = number(left, comma)?;
    let (from, to) = (from.trim(), right);
    if let (Some(a), Some(b)) = (unit(from), unit(to)) {
        if a.0 == b.0 {
            let out = if a.0 == Heat { heat(v, a.1, b.1) } else { v * a.2 / b.2 };
            return Some(Answer::Unit(out, b.1));
        }
    }
    let (a, b) = (coin(from)?, coin(to)?);
    let Some(r) = rates.filter(|r| !r.of.is_empty()) else { return Some(Answer::Unknown) };
    match (r.of.get(a.0), r.of.get(b.0)) {
        (Some(x), Some(y)) => Some(Answer::Money(v / x * y, b.1, b.0)),
        _ => Some(Answer::Unknown),
    }
}
fn heat(v: f64, from: &str, to: &str) -> f64 {
    let c = match from {
        "°F" => (v - 32.0) / 1.8,
        "K" => v - 273.15,
        _ => v,
    };
    match to {
        "°F" => c * 1.8 + 32.0,
        "K" => c + 273.15,
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rates() -> Rates {
        Rates::read(r#"{"amount":1.0,"base":"USD","date":"2026-12-28","rates":{"EUR":0.8,"INR":80.0,"GBP":0.5,"BAD":0}}"#, 1000).unwrap()
    }
    fn of(q: &str) -> String {
        convert(q, false, Some(&rates())).and_then(|a| a.show()).unwrap_or_default()
    }
    #[test]
    fn units() {
        assert_eq!(of("5 km to miles"), "3.10686 mi");
        assert_eq!(of("5km in m"), "5000 m");
        assert_eq!(of("5 in in cm"), "12.7 cm");
        assert_eq!(of("72 F to C"), "22.2222 °C");
        assert_eq!(of("-40 celsius to fahrenheit"), "-40 °F");
        assert_eq!(of("10 pounds in kg"), "4.53592 kg");
        assert_eq!(of("1,500 sq ft to m2"), "139.355 m²");
        assert_eq!(of("2 hours to minutes"), "120 min");
        assert_eq!(of("1 inch to mm"), "25.4 mm");
        assert_eq!(of("3 feet to inches"), "36 in");
        assert_eq!(of("1 TB to GiB"), "931.323 GiB");
        assert_eq!(of("100 km/h to mph?"), "62.1371 mph");
        assert_eq!(convert("1,5 kg to g", true, None).and_then(|a| a.show()).as_deref(), Some("1500 g"));
    }
    #[test]
    fn money() {
        assert_eq!(of("100 usd to inr"), "₹8000.00");
        assert_eq!(of("$100 in rupees"), "₹8000.00");
        assert_eq!(of("₹800 to euro"), "€8.00");
        // A pound is a weight next to a weight, and money next to money.
        assert_eq!(of("10 pounds to rupees"), "₹1600.00");
        assert_eq!(of("1 inr to usd"), "$0.0125");
        assert_eq!(convert("5 usd to eur", false, None), Some(Answer::Unknown));
        assert_eq!(convert("5 usd to thb", false, Some(&rates())), Some(Answer::Unknown));
        assert!(convert("5 usd to eur", false, None).unwrap().money());
    }
    #[test]
    fn everything_else_is_left_alone() {
        for q in ["", "5 km", "to", "5 to 7", "5 km to kg", "how to cook rice", "back to work", "5 5 km to m x", "flight to delhi in may", "meeting 5 in room 3"] {
            assert_eq!(convert(q, false, Some(&rates())), None, "{q}");
        }
    }
    #[test]
    fn no_word_means_two_units() {
        for (i, a) in UNITS.iter().enumerate() {
            for n in a.3 {
                assert_eq!(UNITS.iter().position(|u| is(n, u.3)), Some(i), "{n}");
            }
        }
    }
    #[test]
    fn rates_grow_old_and_nonsense_is_none() {
        let r = rates();
        assert!(!r.of.contains_key("BAD") && !r.old(1000 + 3600) && r.old(1000 + 13 * 3600) && r.old(0) && Rates::default().old(0));
        assert_eq!(Rates::read("<html>", 0), None);
        assert_eq!(Rates::read(r#"{"base":"EUR","rates":{"USD":1.1}}"#, 0), None);
    }
}

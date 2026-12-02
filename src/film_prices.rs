//! Portable estimates; never downloads or overwrites a user's price file.
use crate::protocol::ModelProfile;
use std::{collections::BTreeMap, sync::OnceLock};
const DEFAULTS: &str = include_str!("../film-prices.json");
type Prices = BTreeMap<String, BTreeMap<String, f64>>;
fn parse(raw: &str) -> Prices {
    let value: serde_json::Value = match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(_) => return Prices::new(),
    };
    ["mini", "square", "wide"].into_iter().filter_map(|family| {
        let values = value.get(family)?.as_object()?;
        let currencies = values.iter().filter_map(|(currency, value)| {
            let n = value.as_f64()?;
            (matches!(currency.as_str(), "CZK" | "EUR" | "USD" | "GBP") && n.is_finite() && n > 0. && n <= 100000.).then(|| (currency.clone(), n))
        }).collect();
        Some((family.to_owned(), currencies))
    }).collect()
}
fn load() -> Prices {
    let mut defaults = parse(DEFAULTS);
    if let Some(path) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("film-prices.json"))) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            let _ = f.write_all(DEFAULTS.as_bytes());
        }
        if let Ok(f) = std::fs::File::open(&path) {
            use std::io::Read;
            let mut raw = String::new();
            if f.take(65537).read_to_string(&mut raw).is_ok() && raw.len() <= 65536 {
                for (family, prices) in parse(&raw) {
                    defaults.entry(family).or_default().extend(prices);
                }
            }
        }
    }
    defaults
}
fn family(model: ModelProfile) -> &'static str {
    match model {
        ModelProfile::Sp3 | ModelProfile::LinkSquare | ModelProfile::LinkSquareUnknown => "square",
        ModelProfile::LinkWide | ModelProfile::LinkWide2 | ModelProfile::LinkWideUnknown => "wide",
        ModelProfile::Sp1 | ModelProfile::Sp2 | ModelProfile::LinkMini | ModelProfile::LinkMini3 | ModelProfile::LinkMiniPlus | ModelProfile::LinkMiniUnknown => "mini",
    }
}
static PRICES: OnceLock<Prices> = OnceLock::new();
pub fn init() { let _ = PRICES.get_or_init(load); }
pub fn estimate(model: ModelProfile, currency: &str) -> Option<f64> {
    PRICES.get_or_init(load).get(family(model))?.get(currency).copied()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn model_mapping() {
        let p = parse(DEFAULTS);
        assert_eq!(p[family(ModelProfile::Sp2)]["CZK"], 25.);
        assert_eq!(p[family(ModelProfile::Sp3)]["EUR"], 0.95);
        assert_eq!(p[family(ModelProfile::LinkWide2)]["USD"], 1.10);
    }
    #[test] fn invalid_values_are_ignored() {
        let p = parse(r#"{"mini":{"CZK":-1,"EUR":0.9,"USD":"bad"}}"#);
        assert_eq!(p["mini"].len(), 1);
        assert_eq!(p["mini"]["EUR"], 0.9);
        assert!(parse("invalid").is_empty());
    }
}

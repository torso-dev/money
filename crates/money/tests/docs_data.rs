//! The lists the docs show (currencies, cash rules, rounding modes, error codes) come from the
//! code: this writes them to `docs/money/data/*.json` with `UPDATE_DOCS_DATA=1`, and otherwise
//! fails if the committed files are stale.

use serde_json::{Value, json};
use torso_money::cash::CashRule;
use torso_money::{Currency, Error, RoundingMode, data, format_decimal, rounding::round_places};

fn files() -> Vec<(&'static str, Value)> {
    let currencies: Vec<Value> = Currency::all()
        .map(|c| {
            json!({
                "code": c.code(),
                "numeric": c.numeric().map(|n| format!("{n:03}")),
                "name": c.name(),
                "minorUnits": c.minor_units(),
                "minorUnitsFrom": if c.info().minor_units_from_cldr { "cldr" } else { "iso" },
                "withdrawn": c.withdrawn(),
                "regions": c.regions(),
            })
        })
        .collect();
    let inputs = ["2.5", "-2.5", "2.4", "2.6", "1.5", "-1.5"];
    let modes: Vec<Value> = RoundingMode::ALL
        .iter()
        .map(|m| {
            let results: Vec<String> = inputs
                .iter()
                .map(|x| format_decimal(round_places(x.parse().unwrap(), 0, *m).unwrap()))
                .collect();
            json!({ "mode": m.name(), "nearest": m.is_nearest(), "inputs": inputs, "results": results })
        })
        .collect();
    let errors: Vec<Value> = Error::CODES
        .iter()
        .map(|c| json!({ "code": c, "cause": Error::cause_for(c), "fix": Error::fix_for(c) }))
        .collect();
    vec![
        (
            "data-versions.json",
            json!({
                "iso4217Source": data::ISO_4217_SOURCE,
                "iso4217AsOf": data::ISO_4217_AS_OF,
                "cldr": data::CLDR_VERSION,
            }),
        ),
        ("currencies.json", Value::Array(currencies)),
        (
            "cash-rules.json",
            serde_json::to_value(CashRule::all()).unwrap(),
        ),
        ("rounding-modes.json", Value::Array(modes)),
        ("error-codes.json", Value::Array(errors)),
    ]
}

#[test]
fn docs_data_is_current() {
    let dir = format!("{}/../../docs/money/data", env!("CARGO_MANIFEST_DIR"));
    let update = std::env::var_os("UPDATE_DOCS_DATA").is_some();
    if update {
        std::fs::create_dir_all(&dir).unwrap();
    }
    for (name, value) in files() {
        let path = format!("{dir}/{name}");
        let text = serde_json::to_string_pretty(&value).unwrap() + "\n";
        if update {
            std::fs::write(&path, text).unwrap();
        } else {
            let have = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(
                have == text,
                "{path} is stale: run UPDATE_DOCS_DATA=1 cargo test -p torso-money --test docs_data"
            );
        }
    }
}

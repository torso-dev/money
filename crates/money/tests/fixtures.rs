//! The worked-example corpus: real-world rules, each case with its source
//! (fixtures/worked-examples.json).

use std::str::FromStr;

use serde_json::Value;
use torso_money::fx::{Rate, triangulate};
use torso_money::tax::{
    Prices, RoundingLevel, TaxLine, TaxPolicy, TaxRate, calculate, net_for_gross,
};
use torso_money::{
    Currency, Decimal, Money, Rounding, RoundingMode, allocate, cash, parse_decimal,
};

fn corpus() -> Value {
    serde_json::from_str(include_str!("../fixtures/worked-examples.json")).unwrap()
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_else(|| panic!("{k} in {v}"))
}

fn rates(v: &Value) -> Vec<TaxRate> {
    serde_json::from_value(v["rates"].clone()).unwrap()
}

#[test]
fn every_case_cites_a_source() {
    let c = corpus();
    for (_, list) in c
        .as_object()
        .unwrap()
        .iter()
        .filter(|(k, _)| !k.starts_with('$'))
    {
        for case in list.as_array().unwrap() {
            assert!(
                case["source"].as_str().is_some_and(|s| s.len() > 10),
                "no source: {case}"
            );
        }
    }
}

#[test]
fn tax() {
    for case in corpus()["tax"].as_array().unwrap() {
        let name = str_of(case, "name");
        let currency = str_of(case, "currency");
        let lines: Vec<TaxLine> = case["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| TaxLine {
                amount: Money::parse(str_of(l, "amount"), currency).unwrap(),
                rates: serde_json::from_value(l["rates"].clone()).unwrap(),
            })
            .collect();
        let prices = match case["prices"].as_str() {
            Some("inclusive") => Prices::Inclusive,
            _ => Prices::Exclusive,
        };
        for (key, want) in case["expect"].as_object().unwrap() {
            let (level, mode) = key.split_once('/').unwrap_or((key, "halfUp"));
            let policy = TaxPolicy {
                prices,
                level: match level {
                    "line" => RoundingLevel::Line,
                    "group" => RoundingLevel::Group,
                    "total" => RoundingLevel::Total,
                    _ => panic!("{key}"),
                },
                mode: RoundingMode::from_str(mode).unwrap(),
            };
            let r = calculate(&lines, &rates(case), &policy).unwrap();
            let ctx = format!("{name} [{key}]");
            assert_eq!(r.net.amount_string(), str_of(want, "net"), "{ctx}");
            assert_eq!(r.tax.amount_string(), str_of(want, "tax"), "{ctx}");
            assert_eq!(r.gross.amount_string(), str_of(want, "gross"), "{ctx}");
            for (id, t) in want["rates"].as_object().unwrap() {
                let got = r.rates.iter().find(|x| &x.rate == id).unwrap();
                assert_eq!(got.tax.amount_string(), t.as_str().unwrap(), "{ctx} {id}");
            }
        }
    }
}

#[test]
fn net_for_gross_cases() {
    for case in corpus()["netForGross"].as_array().unwrap() {
        let gross = Money::parse(str_of(case, "gross"), str_of(case, "currency")).unwrap();
        let got = net_for_gross(&gross, &rates(case), RoundingMode::HalfUp).unwrap();
        assert_eq!(
            got.map(|m| m.amount_string()).as_deref(),
            case["expect"].as_str(),
            "{}",
            str_of(case, "name")
        );
    }
}

#[test]
fn cash_tables() {
    for case in corpus()["cash"].as_array().unwrap() {
        let name = str_of(case, "name");
        for pair in case["cases"].as_array().unwrap() {
            let total = Money::parse(pair[0].as_str().unwrap(), str_of(case, "currency")).unwrap();
            let r = cash::cash_round(&total, case["region"].as_str(), None).unwrap();
            assert_eq!(
                r.total.amount_string(),
                pair[1].as_str().unwrap(),
                "{name}: {pair}"
            );
            assert_eq!(r.total.sub(&total).unwrap(), r.adjustment);
        }
    }
}

#[test]
fn allocation() {
    for case in corpus()["allocation"].as_array().unwrap() {
        let amount = Money::parse(str_of(case, "amount"), str_of(case, "currency")).unwrap();
        let ratios: Vec<Decimal> = case["ratios"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| parse_decimal(r.as_str().unwrap()).unwrap())
            .collect();
        let got: Vec<String> = allocate::by_ratios(&amount, &ratios, None)
            .unwrap()
            .iter()
            .map(Money::amount_string)
            .collect();
        let want: Vec<&str> = case["expect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(got, want, "{}", str_of(case, "name"));
    }
}

#[test]
fn fx() {
    for case in corpus()["fx"].as_array().unwrap() {
        let c = |k| Currency::from_code(str_of(case, k)).unwrap();
        let from_rate = Rate::new(
            c("via"),
            c("from"),
            parse_decimal(str_of(case, "fromRate")).unwrap(),
        )
        .unwrap();
        let to_rate = Rate::new(
            c("via"),
            c("to"),
            parse_decimal(str_of(case, "toRate")).unwrap(),
        )
        .unwrap();
        let money = Money::new(parse_decimal(str_of(case, "amount")).unwrap(), c("from"));
        let places = u32::try_from(case["intermediatePlaces"].as_u64().unwrap()).unwrap();
        let mode = RoundingMode::HalfUp;
        let got = triangulate(
            &money,
            &from_rate,
            &to_rate,
            Some(Rounding::places(places, mode)),
            mode,
        )
        .unwrap();
        assert_eq!(got.amount_string(), str_of(case, "expect"));
        assert_eq!(got.currency(), c("to"));
        let exact = triangulate(&money, &from_rate, &to_rate, None, mode).unwrap();
        assert_eq!(exact.amount_string(), str_of(case, "expectExact"));
    }
}

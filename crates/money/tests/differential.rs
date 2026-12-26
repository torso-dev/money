//! Differential tests: `torso-money` against Python's `decimal` (a committed corpus from
//! scripts/differential.py) and against `rust_decimal` (generated cases).

use std::str::FromStr;

use proptest::prelude::*;
use rust_decimal::{Decimal, RoundingStrategy};
use serde_json::Value;
use torso_money::{
    Currency, Money, Rounding, RoundingMode,
    rounding::{round_increment, round_places},
};

fn d(s: &str) -> Decimal {
    torso_money::parse_decimal(s).unwrap_or_else(|e| panic!("{s}: {e}"))
}

fn corpus() -> Value {
    serde_json::from_str(include_str!("../fixtures/differential.json")).unwrap()
}

fn cases<'a>(v: &'a Value, key: &str) -> &'a Vec<Value> {
    v[key].as_array().unwrap()
}

fn s<'a>(c: &'a Value, k: &str) -> &'a str {
    c[k].as_str().unwrap()
}

#[test]
fn python_add_and_subtract() {
    let v = corpus();
    let eur = Currency::from_code("EUR").unwrap();
    for c in cases(&v, "add") {
        let a = Money::new(d(s(c, "a")), eur);
        let b = Money::new(d(s(c, "b")), eur);
        assert_eq!(a.add(&b).unwrap().amount(), d(s(c, "sum")), "{c}");
        assert_eq!(a.sub(&b).unwrap().amount(), d(s(c, "difference")), "{c}");
    }
}

#[test]
fn python_multiply() {
    let v = corpus();
    let eur = Currency::from_code("EUR").unwrap();
    for c in cases(&v, "mul") {
        let a = Money::new(d(s(c, "a")), eur);
        match a.mul(d(s(c, "b"))) {
            Ok(p) => assert_eq!(p.amount(), d(s(c, "product")), "{c}"),
            // Python's 200 digits hold products Money refuses (over 28 places): never wrong.
            Err(e) => assert!(
                matches!(
                    e,
                    torso_money::Error::Precision | torso_money::Error::Overflow
                ),
                "{c}: {e}"
            ),
        }
    }
}

#[test]
fn python_round_to_places() {
    let v = corpus();
    for c in cases(&v, "round") {
        let mode = RoundingMode::from_str(s(c, "mode")).unwrap();
        let places = u32::try_from(c["places"].as_u64().unwrap()).unwrap();
        let r = round_places(d(s(c, "x")), places, mode).unwrap();
        assert_eq!(r, d(s(c, "result")), "{c}");
        // The result carries the requested places, unless the mantissa can't hold the zeros.
        if r.trunc().abs() < Decimal::new(10_i64.pow(12), 0) {
            assert_eq!(r.scale(), places, "{c}");
        }
    }
}

#[test]
fn python_round_to_increment() {
    let v = corpus();
    for c in cases(&v, "increment") {
        let mode = RoundingMode::from_str(s(c, "mode")).unwrap();
        let r = round_increment(d(s(c, "x")), d(s(c, "increment")), mode).unwrap();
        assert_eq!(r, d(s(c, "result")), "{c}");
    }
}

#[test]
fn python_mul_div() {
    let v = corpus();
    let eur = Currency::from_code("EUR").unwrap();
    for c in cases(&v, "mulDiv") {
        let mode = RoundingMode::from_str(s(c, "mode")).unwrap();
        let places = u32::try_from(c["places"].as_u64().unwrap()).unwrap();
        let r = Money::new(d(s(c, "a")), eur)
            .mul_div(
                d(s(c, "numerator")),
                d(s(c, "denominator")),
                Rounding::places(places, mode),
            )
            .unwrap();
        assert_eq!(r.amount(), d(s(c, "result")), "{c}");
    }
}

fn strategy(mode: RoundingMode) -> Option<RoundingStrategy> {
    Some(match mode {
        RoundingMode::HalfEven => RoundingStrategy::MidpointNearestEven,
        RoundingMode::HalfUp => RoundingStrategy::MidpointAwayFromZero,
        RoundingMode::HalfDown => RoundingStrategy::MidpointTowardZero,
        RoundingMode::Up => RoundingStrategy::AwayFromZero,
        RoundingMode::Down => RoundingStrategy::ToZero,
        RoundingMode::Ceiling => RoundingStrategy::ToPositiveInfinity,
        RoundingMode::Floor => RoundingStrategy::ToNegativeInfinity,
        _ => return None,
    })
}

fn decimal() -> impl Strategy<Value = Decimal> {
    (any::<i64>(), 0u32..=9).prop_map(|(m, s)| Decimal::new(m, s))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// rust_decimal's digit-dropping rounding is exact: the two must agree everywhere.
    #[test]
    fn rust_decimal_round(x in decimal(), places in 0u32..=18, mode in prop::sample::select(RoundingMode::ALL.to_vec())) {
        if let Some(st) = strategy(mode) {
            let want = x.round_dp_with_strategy(places, st);
            prop_assert_eq!(round_places(x, places, mode).unwrap(), want);
        }
    }

    /// Where rust_decimal's sum is exact (it fits), Money's matches it.
    #[test]
    fn rust_decimal_add(a in decimal(), b in decimal()) {
        let eur = Currency::from_code("EUR").unwrap();
        let want = a.checked_add(b).unwrap();
        prop_assert_eq!(Money::new(a, eur).add(&Money::new(b, eur)).unwrap().amount(), want);
    }

    /// Products of small operands are exact in both.
    #[test]
    fn rust_decimal_mul(a in (any::<i32>(), 0u32..=12).prop_map(|(m, s)| Decimal::new(i64::from(m), s)),
                        b in (any::<i32>(), 0u32..=12).prop_map(|(m, s)| Decimal::new(i64::from(m), s))) {
        let eur = Currency::from_code("EUR").unwrap();
        prop_assert_eq!(Money::new(a, eur).mul(b).unwrap().amount(), a * b);
    }
}

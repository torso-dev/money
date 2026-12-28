//! Unit tests for every module.

use std::str::FromStr;

use torso_money::cash::{CashRule, Verified, cash_round};
use torso_money::fx::{Rate, cross, triangulate};
use torso_money::rounding::{round_increment, round_places, round_significant, significant_digits};
use torso_money::tax::{self, Prices, RoundingLevel, TaxLine, TaxPolicy, TaxRate, calculate};
use torso_money::{
    Currency, Decimal, Error, Money, Rounding, RoundingMode, allocate, data, parse_decimal,
};

fn d(s: &str) -> Decimal {
    parse_decimal(s).unwrap()
}
fn m(a: &str, c: &str) -> Money {
    Money::parse(a, c).unwrap()
}
fn cur(c: &str) -> Currency {
    Currency::from_code(c).unwrap()
}

// ---------- Currency ----------

#[test]
fn currency_lookup() {
    let eur = cur("EUR");
    assert_eq!(eur.numeric(), Some(978));
    assert_eq!(eur.minor_units(), Some(2));
    assert_eq!(eur.name(), "Euro");
    assert!(!eur.is_historic());
    assert!(eur.regions().contains(&"DE"));
    assert_eq!(Currency::from_numeric(978).unwrap(), eur);
    assert_eq!(cur("JPY").minor_units(), Some(0));
    assert_eq!(cur("BHD").minor_units(), Some(3));
    assert_eq!(cur("CLF").minor_units(), Some(4));
    assert_eq!(cur("XAU").minor_units(), None);
    assert_eq!(
        cur("XAU").minor_unit(),
        Err(Error::NoMinorUnit("XAU".into()))
    );
    assert!(Currency::from_code("eur").is_err());
    assert!(Currency::from_code("ZZZ").is_err());
    assert!(Currency::from_numeric(1).is_err());
    assert_eq!("GBP".parse::<Currency>().unwrap().code(), "GBP");
}

#[test]
fn historic_currencies() {
    let dem = cur("DEM");
    assert!(dem.is_historic());
    assert_eq!(dem.numeric(), Some(276));
    assert!(dem.info().minor_units_from_cldr);
    assert_eq!(cur("ITL").minor_units(), Some(0));
    // Bulgaria joined the euro on 2026-01-01.
    assert_eq!(cur("BGN").withdrawn(), Some("2026-01"));
    assert!(cur("EUR").regions().contains(&"BG"));
    // 532 was the Netherlands Antillean guilder and is now the Caribbean guilder.
    assert_eq!(Currency::from_numeric(532).unwrap().code(), "XCG");
    assert!(cur("ANG").is_historic());
    assert!(cur("HRK").is_historic());
    assert!(!cur("ZWG").is_historic());
}

#[test]
fn currency_table_is_consistent() {
    let all: Vec<Currency> = Currency::all().collect();
    assert!(all.len() > 300, "{}", all.len());
    assert!(all.windows(2).all(|w| w[0].code() < w[1].code()));
    for c in &all {
        assert_eq!(c.code().len(), 3);
        assert!(c.code().bytes().all(|b| b.is_ascii_uppercase()));
        assert_eq!(Currency::from_code(c.code()).unwrap(), *c);
        if c.is_historic() {
            assert!(c.regions().is_empty(), "{c} is historic but in use");
        } else if let Some(n) = c.numeric() {
            assert_eq!(Currency::from_numeric(n).unwrap(), *c, "{c}");
        }
    }
    let current = Currency::current().count();
    assert!((170..200).contains(&current), "{current}");
    assert!(Currency::for_region("CH").any(|c| c.code() == "CHF"));
    assert!(data::ISO_4217_SOURCE.contains("datasets/currency-codes"));
    assert_eq!(data::CLDR_VERSION, "49.0.0");
}

#[test]
fn currency_serde() {
    let c: Currency = serde_json::from_str("\"USD\"").unwrap();
    assert_eq!(serde_json::to_string(&c).unwrap(), "\"USD\"");
    assert!(serde_json::from_str::<Currency>("\"XYZ\"").is_err());
}

// ---------- Money ----------

#[test]
fn money_arithmetic() {
    let a = m("10.10", "EUR");
    let b = m("0.205", "EUR");
    assert_eq!(a.add(&b).unwrap().amount_string(), "10.305");
    assert_eq!(a.sub(&b).unwrap().amount_string(), "9.895");
    assert_eq!(a.neg().amount_string(), "-10.10");
    assert_eq!(a.neg().abs(), a);
    assert_eq!(a.mul(d("3")).unwrap().amount_string(), "30.30");
    assert_eq!(
        m("0.10", "EUR").mul(d("0.333")).unwrap().amount_string(),
        "0.03330"
    );
    let third = m("10.00", "EUR")
        .div(d("3"), Rounding::places(2, RoundingMode::HalfEven))
        .unwrap();
    assert_eq!(third.amount_string(), "3.33");
    assert_eq!(
        m("10.00", "EUR").div(d("0"), Rounding::places(2, RoundingMode::HalfEven)),
        Err(Error::DivisionByZero)
    );
    assert!(matches!(
        a.add(&m("1", "USD")),
        Err(Error::CurrencyMismatch { .. })
    ));
    assert_eq!(a.compare(&b).unwrap(), std::cmp::Ordering::Greater);
    assert!(m("-0.01", "EUR").is_negative());
    assert!(!m("-0", "EUR").is_negative());
    assert!(m("0.00", "EUR").is_zero());
    let s = Money::sum(cur("EUR"), &[a, b, m("-0.305", "EUR")]).unwrap();
    assert_eq!(s.amount_string(), "10.000");
    assert_eq!(Money::sum(cur("JPY"), &[]).unwrap().amount_string(), "0");
}

#[test]
fn money_never_rounds_silently() {
    let tiny = m("0.000000000000001", "EUR");
    assert_eq!(tiny.mul(d("0.000000000000001")), Err(Error::Precision));
    let big = Money::new(Decimal::MAX, cur("EUR"));
    assert_eq!(big.add(&m("1", "EUR")), Err(Error::Overflow));
    assert_eq!(big.mul(d("2")), Err(Error::Overflow));
    assert!(big.neg().sub(&m("1", "EUR")).is_err());
}

#[test]
fn minor_units() {
    assert_eq!(m("12.34", "EUR").to_minor().unwrap(), 1234);
    assert_eq!(m("12.3", "EUR").to_minor().unwrap(), 1230);
    assert_eq!(m("-5", "JPY").to_minor().unwrap(), -5);
    assert_eq!(m("1.234", "BHD").to_minor().unwrap(), 1234);
    assert_eq!(m("12.345", "EUR").to_minor(), Err(Error::Precision));
    assert_eq!(
        Money::from_minor(1234, cur("EUR")).unwrap().amount_string(),
        "12.34"
    );
    assert_eq!(
        Money::from_minor(-7, cur("KWD")).unwrap().amount_string(),
        "-0.007"
    );
    assert!(Money::from_minor(1, cur("XAU")).is_err());
    assert!(Money::from_minor(i128::MAX, cur("EUR")).is_err());
}

#[test]
fn money_text_and_json() {
    let a = m("5", "EUR");
    assert_eq!(a.amount_string(), "5.00");
    assert_eq!(a.to_string(), "5.00 EUR");
    assert_eq!(Money::from_str("5.00 EUR").unwrap(), m("5.00", "EUR"));
    assert!(Money::from_str("5.00").is_err());
    assert_eq!(Money::zero(cur("BHD")).amount_string(), "0.000");
    let j = serde_json::to_string(&m("12.30", "EUR")).unwrap();
    assert_eq!(j, r#"{"amount":"12.30","currency":"EUR"}"#);
    assert_eq!(
        serde_json::from_str::<Money>(&j).unwrap(),
        m("12.30", "EUR")
    );
    // Numbers are refused: they may already have been floats.
    assert!(serde_json::from_str::<Money>(r#"{"amount":12.3,"currency":"EUR"}"#).is_err());
    assert!(serde_json::from_str::<Money>(r#"{"amount":"1,2","currency":"EUR"}"#).is_err());
}

// ---------- Rounding ----------

#[test]
fn rounding_table() {
    // The table in RoundingMode's docs.
    let inputs = ["2.5", "-2.5", "2.4", "2.6", "2.1", "-2.1"];
    let table = [
        (RoundingMode::HalfEven, ["2", "-2", "2", "3", "2", "-2"]),
        (RoundingMode::HalfUp, ["3", "-3", "2", "3", "2", "-2"]),
        (RoundingMode::HalfDown, ["2", "-2", "2", "3", "2", "-2"]),
        (RoundingMode::HalfCeiling, ["3", "-2", "2", "3", "2", "-2"]),
        (RoundingMode::HalfFloor, ["2", "-3", "2", "3", "2", "-2"]),
        (RoundingMode::Up, ["3", "-3", "3", "3", "3", "-3"]),
        (RoundingMode::Down, ["2", "-2", "2", "2", "2", "-2"]),
        (RoundingMode::Ceiling, ["3", "-2", "3", "3", "3", "-2"]),
        (RoundingMode::Floor, ["2", "-3", "2", "2", "2", "-3"]),
    ];
    for (mode, want) in table {
        for (x, w) in inputs.iter().zip(want) {
            assert_eq!(round_places(d(x), 0, mode).unwrap(), d(w), "{mode} {x}");
        }
    }
    // Every mode parses from its name.
    for mode in RoundingMode::ALL {
        assert_eq!(RoundingMode::from_str(mode.name()).unwrap(), mode);
    }
    assert!(RoundingMode::from_str("HALF_UP").is_err());
}

#[test]
fn rounding_places_and_increments() {
    assert_eq!(
        round_places(d("1.005"), 2, RoundingMode::HalfUp)
            .unwrap()
            .to_string(),
        "1.01"
    );
    assert_eq!(
        round_places(d("1.005"), 2, RoundingMode::HalfEven)
            .unwrap()
            .to_string(),
        "1.00"
    );
    assert_eq!(
        round_places(d("1.5"), 2, RoundingMode::HalfEven)
            .unwrap()
            .to_string(),
        "1.50"
    );
    assert!(round_places(d("1"), 29, RoundingMode::HalfEven).is_err());
    assert_eq!(
        round_increment(d("1.12"), d("0.25"), RoundingMode::HalfUp).unwrap(),
        d("1.00")
    );
    assert_eq!(
        round_increment(d("1.125"), d("0.25"), RoundingMode::HalfUp).unwrap(),
        d("1.25")
    );
    assert_eq!(
        round_increment(d("1.125"), d("0.25"), RoundingMode::HalfDown).unwrap(),
        d("1.00")
    );
    assert_eq!(
        round_increment(d("123"), d("50"), RoundingMode::Ceiling).unwrap(),
        d("150")
    );
    assert!(round_increment(d("1"), d("0"), RoundingMode::HalfUp).is_err());
    assert!(round_increment(d("1"), d("-0.05"), RoundingMode::HalfUp).is_err());
    let r = Rounding::increment(d("0.05"), RoundingMode::HalfUp);
    assert_eq!(
        m("1.024", "CHF").round_with(r).unwrap().amount_string(),
        "1.00"
    );
    assert_eq!(
        m("2.675", "USD")
            .round(RoundingMode::HalfUp)
            .unwrap()
            .amount_string(),
        "2.68"
    );
    assert_eq!(
        m("2.675", "USD")
            .round(RoundingMode::HalfEven)
            .unwrap()
            .amount_string(),
        "2.68"
    );
    assert_eq!(
        m("2.665", "USD")
            .round(RoundingMode::HalfEven)
            .unwrap()
            .amount_string(),
        "2.66"
    );
    assert_eq!(
        m("1.5", "JPY")
            .round(RoundingMode::HalfEven)
            .unwrap()
            .amount_string(),
        "2"
    );
    assert!(m("1.5", "XAU").round(RoundingMode::HalfEven).is_err());
    assert!(m("1.50", "EUR").is_rounded().unwrap());
    assert!(!m("1.505", "EUR").is_rounded().unwrap());
}

#[test]
fn significant_digit_rounding() {
    assert_eq!(significant_digits(d("0.00120")), 2);
    assert_eq!(significant_digits(d("1200")), 4);
    assert_eq!(significant_digits(d("0")), 0);
    assert_eq!(
        round_significant(d("1.23456"), 3, RoundingMode::HalfUp).unwrap(),
        d("1.23")
    );
    assert_eq!(
        round_significant(d("12345"), 2, RoundingMode::HalfUp).unwrap(),
        d("12000")
    );
    assert_eq!(
        round_significant(d("0.000987654"), 2, RoundingMode::HalfUp).unwrap(),
        d("0.00099")
    );
    assert_eq!(
        round_significant(d("9.99"), 2, RoundingMode::HalfUp).unwrap(),
        d("10")
    );
    assert!(round_significant(d("1"), 0, RoundingMode::HalfUp).is_err());
}

// ---------- Cash ----------

#[test]
fn cash_rules() {
    assert!(CashRule::all().len() >= 20);
    let chf = CashRule::find(cur("CHF"), None).unwrap();
    assert_eq!(chf.increment, d("0.05"));
    assert_eq!(chf.verified, Verified::Cldr);
    // Liechtenstein uses the franc, and the currency-wide rule.
    assert_eq!(CashRule::find(cur("CHF"), Some("LI")), Some(chf));
    // Euro rounding is per country.
    assert!(CashRule::find(cur("EUR"), None).is_none());
    assert!(CashRule::find(cur("EUR"), Some("DE")).is_none());
    assert_eq!(
        CashRule::find(cur("EUR"), Some("NL")).unwrap().verified,
        Verified::Cited
    );
    // AUD is rounded in Australia, not in Kiribati.
    assert!(CashRule::find(cur("AUD"), Some("AU")).is_some());
    assert!(CashRule::find(cur("AUD"), Some("KI")).is_none());
    for r in CashRule::all() {
        assert!(r.increment > Decimal::ZERO);
        assert_ne!(r.source, "");
        assert!(!cur(r.currency).is_historic());
    }
}

#[test]
fn cash_rounding_adjustments() {
    let r = cash_round(&m("17.97", "CHF"), Some("CH"), None).unwrap();
    assert_eq!(r.total.amount_string(), "17.95");
    assert_eq!(r.adjustment.amount_string(), "-0.02");
    // Override the tie rule: half-up for NZ instead of the default half-down.
    let nz = cash_round(&m("2.05", "NZD"), Some("NZ"), Some(RoundingMode::HalfUp)).unwrap();
    assert_eq!(nz.total.amount_string(), "2.10");
    // No rule: rounded to the minor unit only.
    let us = cash_round(&m("1.005", "USD"), Some("US"), None).unwrap();
    assert!(us.rule.is_none());
    assert_eq!(us.total.amount_string(), "1.01");
    // Unrounded inputs are fine: the adjustment says what was taken off.
    let se = cash_round(&m("10.4999", "SEK"), Some("SE"), None).unwrap();
    assert_eq!(se.total.amount_string(), "10.00");
    assert_eq!(se.adjustment.amount_string(), "-0.4999");
}

// ---------- Allocation ----------

#[test]
fn allocation_basics() {
    let amounts = |v: Vec<Money>| v.iter().map(Money::amount_string).collect::<Vec<_>>();
    assert_eq!(
        amounts(allocate::split(&m("10.00", "EUR"), 3, None).unwrap()),
        ["3.34", "3.33", "3.33"]
    );
    assert_eq!(
        amounts(allocate::split(&m("0.01", "EUR"), 3, None).unwrap()),
        ["0.01", "0.00", "0.00"]
    );
    assert_eq!(
        amounts(allocate::split(&m("0", "EUR"), 2, None).unwrap()),
        ["0.00", "0.00"]
    );
    // Zero ratios get nothing, even with units left over.
    assert_eq!(
        amounts(allocate::by_ratios(&m("1.00", "EUR"), &[d("1"), d("0"), d("2")], None).unwrap()),
        ["0.33", "0.00", "0.67"]
    );
    // Any unit: shares in 0.05 for cash.
    assert_eq!(
        amounts(allocate::split(&m("10.00", "CHF"), 3, Some(d("0.05"))).unwrap()),
        ["3.35", "3.35", "3.30"]
    );
    assert!(allocate::split(&m("10.01", "CHF"), 3, Some(d("0.05"))).is_err());
    assert!(allocate::split(&m("10.001", "EUR"), 3, None).is_err());
    assert!(allocate::split(&m("1", "EUR"), 0, None).is_err());
    assert!(allocate::by_ratios(&m("1", "EUR"), &[], None).is_err());
    assert!(allocate::by_ratios(&m("1", "EUR"), &[d("0"), d("0")], None).is_err());
    assert!(allocate::by_ratios(&m("1", "EUR"), &[d("-1"), d("2")], None).is_err());
    // Weights may be signed: a discount spread over a sale and a return line.
    let w = allocate::by_weights(&m("-10.00", "EUR"), &[d("150"), d("-50")], None).unwrap();
    assert_eq!(amounts(w), ["-15.00", "5.00"]);
    assert!(allocate::by_weights(&m("1.00", "EUR"), &[d("1"), d("-1")], None).is_err());
}

#[test]
fn prorating() {
    let monthly = m("31.00", "EUR");
    let p = allocate::prorate(&monthly, d("12"), d("31"), RoundingMode::HalfUp).unwrap();
    assert_eq!(p.amount_string(), "12.00");
    let p = allocate::prorate(&m("100.00", "EUR"), d("1"), d("3"), RoundingMode::HalfUp).unwrap();
    assert_eq!(p.amount_string(), "33.33");
    assert!(allocate::prorate(&monthly, d("1"), d("0"), RoundingMode::HalfUp).is_err());
}

// ---------- Tax ----------

fn vat(p: &str) -> TaxRate {
    TaxRate::new("vat", d(p))
}

#[test]
fn exclusive_and_inclusive() {
    let policy = TaxPolicy {
        mode: RoundingMode::HalfUp,
        ..Default::default()
    };
    let r = tax::single(&m("100.00", "GBP"), &[vat("20")], &policy).unwrap();
    assert_eq!(
        (
            r.net.amount_string(),
            r.tax.amount_string(),
            r.gross.amount_string()
        ),
        ("100.00".into(), "20.00".into(), "120.00".into())
    );
    let inc = TaxPolicy {
        prices: Prices::Inclusive,
        ..policy
    };
    let r = tax::single(&m("120.00", "GBP"), &[vat("20")], &inc).unwrap();
    assert_eq!(
        (r.net.amount_string(), r.tax.amount_string()),
        ("100.00".into(), "20.00".into())
    );
    // Zero-rated, and a line with no rates.
    let r = tax::single(&m("5", "GBP"), &[vat("0")], &policy).unwrap();
    assert_eq!(r.tax.amount_string(), "0.00");
    assert_eq!(r.gross.amount_string(), "5.00");
    let r = calculate(
        &[TaxLine {
            amount: m("5", "GBP"),
            rates: vec![],
        }],
        &[],
        &policy,
    )
    .unwrap();
    assert_eq!(r.gross.amount_string(), "5.00");
    assert_eq!(r.rates.len(), 0);
}

#[test]
fn tax_invariants_hold_for_credit_lines() {
    let rates = [TaxRate::new("std", d("19")), TaxRate::new("red", d("7"))];
    let lines = vec![
        TaxLine {
            amount: m("10.00", "EUR"),
            rates: vec!["std".into()],
        },
        TaxLine {
            amount: m("-3.33", "EUR"),
            rates: vec!["std".into()],
        },
        TaxLine {
            amount: m("0.25", "EUR"),
            rates: vec!["red".into()],
        },
        TaxLine {
            amount: m("-0.25", "EUR"),
            rates: vec!["red".into()],
        },
    ];
    for level in [
        RoundingLevel::Line,
        RoundingLevel::Group,
        RoundingLevel::Total,
    ] {
        for prices in [Prices::Exclusive, Prices::Inclusive] {
            let r = calculate(
                &lines,
                &rates,
                &TaxPolicy {
                    prices,
                    level,
                    mode: RoundingMode::HalfUp,
                },
            )
            .unwrap();
            for l in &r.lines {
                assert_eq!(l.net.add(&l.tax).unwrap(), l.gross);
                assert!(l.tax.is_rounded().unwrap());
            }
            assert_eq!(r.net.add(&r.tax).unwrap(), r.gross);
            let rate_sum = Money::sum(cur("EUR"), r.rates.iter().map(|x| &x.tax)).unwrap();
            assert_eq!(rate_sum.amount(), r.tax.amount(), "{level:?} {prices:?}");
        }
    }
}

#[test]
fn tax_rounds_half_up_by_default() {
    // 0.125 of tax: half-up gives 0.13, half-even 0.12.
    let r = tax::single(&m("2.50", "EUR"), &[vat("5")], &TaxPolicy::default()).unwrap();
    assert_eq!(r.tax.amount_string(), "0.13");
    let p: TaxPolicy = serde_json::from_str("{}").unwrap();
    assert_eq!(p, TaxPolicy::default());
    assert_eq!(p.mode, RoundingMode::HalfUp);
}

#[test]
fn group_rounding_is_per_rate_across_lines_with_other_rates() {
    // Each line's exact VAT is 0.005; one line also carries a second rate. Per rate, the VAT is
    // 0.01 once, not 0.01 per distinct list of rates.
    let rates = [vat("5"), TaxRate::new("levy", d("0"))];
    let lines = [
        TaxLine {
            amount: m("0.10", "EUR"),
            rates: vec!["vat".into()],
        },
        TaxLine {
            amount: m("0.10", "EUR"),
            rates: vec!["vat".into(), "levy".into()],
        },
    ];
    let policy = TaxPolicy {
        level: RoundingLevel::Group,
        ..TaxPolicy::default()
    };
    let r = calculate(&lines, &rates, &policy).unwrap();
    assert_eq!(r.rates[0].tax.amount_string(), "0.01");
    assert_eq!(r.tax.amount_string(), "0.01");
    assert_eq!(
        r.lines[0].tax.add(&r.lines[1].tax).unwrap().amount_string(),
        "0.01"
    );
    // Inclusive, and with different coefficients for the same rate (a compound rate after it on
    // one line only).
    let rates = [vat("5"), TaxRate::compound("excise", d("10"))];
    let lines = [
        TaxLine {
            amount: m("0.10", "EUR"),
            rates: vec!["vat".into()],
        },
        TaxLine {
            amount: m("0.10", "EUR"),
            rates: vec!["excise".into(), "vat".into()],
        },
    ];
    for prices in [Prices::Exclusive, Prices::Inclusive] {
        let r = calculate(&lines, &rates, &TaxPolicy { prices, ..policy }).unwrap();
        for l in &r.lines {
            assert_eq!(l.net.add(&l.tax).unwrap(), l.gross);
        }
        let rate_sum = Money::sum(cur("EUR"), r.rates.iter().map(|x| &x.tax)).unwrap();
        assert_eq!(rate_sum.amount(), r.tax.amount(), "{prices:?}");
    }
}

#[test]
fn tax_errors() {
    let p = TaxPolicy::default();
    assert!(calculate(&[], &[], &p).is_err());
    let line = |c: &str, r: &str| TaxLine {
        amount: m("1", c),
        rates: vec![r.into()],
    };
    assert!(calculate(&[line("EUR", "x")], &[vat("20")], &p).is_err());
    assert!(calculate(&[line("EUR", "vat"), line("USD", "vat")], &[vat("20")], &p).is_err());
    assert!(calculate(&[line("EUR", "vat")], &[vat("20"), vat("10")], &p).is_err());
    let twice = TaxLine {
        amount: m("1", "EUR"),
        rates: vec!["vat".into(), "vat".into()],
    };
    assert!(calculate(&[twice], &[vat("20")], &p).is_err());
    assert!(calculate(&[line("EUR", "vat")], &[vat("-100")], &p).is_err());
    assert!(calculate(&[line("XAU", "vat")], &[vat("20")], &p).is_err());
}

#[test]
fn tax_json_policy() {
    let p: TaxPolicy =
        serde_json::from_str(r#"{"prices":"inclusive","level":"group","mode":"halfUp"}"#).unwrap();
    assert_eq!(p.level, RoundingLevel::Group);
    let r: TaxRate =
        serde_json::from_str(r#"{"id":"qst","percent":"9.975","compound":true}"#).unwrap();
    assert!(r.compound);
    assert!(serde_json::from_str::<TaxRate>(r#"{"id":"x","percent":9.975}"#).is_err());
}

// ---------- FX ----------

#[test]
fn rate_json_is_checked() {
    let ok: Rate = serde_json::from_str(r#"{"base":"EUR","quote":"USD","rate":"1.0832"}"#).unwrap();
    assert_eq!(ok, Rate::new(cur("EUR"), cur("USD"), d("1.0832")).unwrap());
    assert_eq!(
        serde_json::from_str::<Rate>(&serde_json::to_string(&ok).unwrap()).unwrap(),
        ok
    );
    for bad in [
        r#"{"base":"EUR","quote":"USD","rate":"0"}"#,
        r#"{"base":"EUR","quote":"USD","rate":"-1.08"}"#,
        r#"{"base":"EUR","quote":"EUR","rate":"1"}"#,
    ] {
        assert!(serde_json::from_str::<Rate>(bad).is_err(), "{bad}");
    }
}

#[test]
fn conversion() {
    let eurusd = Rate::new(cur("EUR"), cur("USD"), d("1.0832")).unwrap();
    assert_eq!(eurusd.significant_digits(), 5);
    let usd = eurusd
        .convert(&m("100.00", "EUR"), RoundingMode::HalfUp)
        .unwrap();
    assert_eq!(usd.to_string(), "108.32 USD");
    // Back the other way divides.
    let eur = eurusd
        .convert(&m("108.32", "USD"), RoundingMode::HalfUp)
        .unwrap();
    assert_eq!(eur.to_string(), "100.00 EUR");
    assert_eq!(
        eurusd
            .convert(&m("1", "USD"), RoundingMode::HalfUp)
            .unwrap()
            .amount_string(),
        "0.92"
    );
    assert_eq!(
        eurusd
            .convert_exact(&m("1.00", "EUR"))
            .unwrap()
            .amount_string(),
        "1.083200"
    );
    assert!(eurusd.convert_exact(&m("1", "USD")).is_err());
    assert!(
        eurusd
            .convert(&m("1", "GBP"), RoundingMode::HalfUp)
            .is_err()
    );
    // To yen: no minor unit places.
    let usdjpy = Rate::new(cur("USD"), cur("JPY"), d("151.237")).unwrap();
    assert_eq!(
        usdjpy
            .convert(&m("9.99", "USD"), RoundingMode::HalfEven)
            .unwrap()
            .amount_string(),
        "1511"
    );
    assert!(Rate::new(cur("EUR"), cur("EUR"), d("1")).is_err());
    assert!(Rate::new(cur("EUR"), cur("USD"), d("0")).is_err());
    assert!(Rate::new(cur("EUR"), cur("USD"), d("-1")).is_err());
}

#[test]
fn rate_precision() {
    let eurusd = Rate::new(cur("EUR"), cur("USD"), d("1.0832")).unwrap();
    let inv = eurusd.inverse(6, RoundingMode::HalfEven).unwrap();
    assert_eq!((inv.base.code(), inv.quote.code()), ("USD", "EUR"));
    assert_eq!(inv.rate, d("0.923191"));
    assert_eq!(
        eurusd.inverse(2, RoundingMode::HalfEven).unwrap().rate,
        d("0.92")
    );
    let big = Rate::new(cur("USD"), cur("IDR"), d("15873.45")).unwrap();
    assert_eq!(
        big.round_significant(3, RoundingMode::HalfUp).unwrap().rate,
        d("15900")
    );
    assert_eq!(
        big.inverse(4, RoundingMode::HalfUp).unwrap().rate,
        d("0.00006300")
    );
    assert_eq!(
        eurusd.round_places(2, RoundingMode::HalfUp).unwrap().rate,
        d("1.08")
    );
    assert!(
        Rate::new(cur("IDR"), cur("USD"), d("0.000063"))
            .unwrap()
            .round_places(2, RoundingMode::HalfUp)
            .is_err()
    );
}

#[test]
fn cross_rates() {
    let eurusd = Rate::new(cur("EUR"), cur("USD"), d("1.0832")).unwrap();
    let eurgbp = Rate::new(cur("EUR"), cur("GBP"), d("0.8571")).unwrap();
    // 1 USD = 0.8571 / 1.0832 GBP.
    let usdgbp = cross(&eurusd, &eurgbp, 6, RoundingMode::HalfEven).unwrap();
    assert_eq!((usdgbp.base.code(), usdgbp.quote.code()), ("USD", "GBP"));
    assert_eq!(usdgbp.rate, d("0.791267"));
    // The other way round composes by multiplication.
    let gbpusd = cross(
        &eurgbp.inverse(10, RoundingMode::HalfEven).unwrap(),
        &eurusd,
        6,
        RoundingMode::HalfEven,
    )
    .unwrap();
    assert_eq!((gbpusd.base.code(), gbpusd.quote.code()), ("GBP", "USD"));
    assert_eq!(gbpusd.rate, d("1.26380"));
    let usdjpy = Rate::new(cur("USD"), cur("JPY"), d("151.2")).unwrap();
    assert!(cross(&eurgbp, &usdjpy, 6, RoundingMode::HalfEven).is_err());
    assert!(cross(&eurusd, &eurusd, 6, RoundingMode::HalfEven).is_err());
}

#[test]
fn triangulation_errors() {
    let a = Rate::new(cur("EUR"), cur("USD"), d("1.08")).unwrap();
    let b = Rate::new(cur("EUR"), cur("GBP"), d("0.85")).unwrap();
    let ok = triangulate(&m("10.00", "USD"), &a, &b, None, RoundingMode::HalfUp).unwrap();
    assert_eq!(ok.to_string(), "7.87 GBP");
    assert!(triangulate(&m("10.00", "EUR"), &a, &b, None, RoundingMode::HalfUp).is_err());
    assert!(triangulate(&m("10.00", "GBP"), &a, &b, None, RoundingMode::HalfUp).is_err());
    let c = Rate::new(cur("CHF"), cur("JPY"), d("170")).unwrap();
    assert!(triangulate(&m("10.00", "USD"), &a, &c, None, RoundingMode::HalfUp).is_err());
}

// ---------- Parsing ----------

#[test]
fn parse_errors_have_a_code() {
    let e = parse_decimal("1,5").unwrap_err();
    assert_eq!(e.code(), "parse");
    assert_eq!(
        Currency::from_code("X").unwrap_err().code(),
        "unknown_currency"
    );
}

#[test]
fn every_error_code_has_a_fix() {
    for code in Error::CODES {
        assert!(Error::fix_for(code).len() > 20, "{code}");
        assert!(Error::cause_for(code).len() > 20, "{code}");
    }
    assert_eq!(Error::Overflow.fix(), Error::fix_for("overflow"));
    assert_eq!(Error::fix_for("nope"), "");
}

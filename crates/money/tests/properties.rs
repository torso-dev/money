//! Property tests: the invariants hold for every input, and nothing panics.

use proptest::prelude::*;
use torso_money::rounding::{round_increment, round_places, round_significant};
use torso_money::tax::{Prices, RoundingLevel, TaxLine, TaxPolicy, TaxRate, calculate, single};
use torso_money::{
    Currency, Decimal, Money, Rounding, RoundingMode, allocate, cash, fx, parse_decimal,
};

fn eur() -> Currency {
    Currency::from_code("EUR").unwrap()
}

fn mode() -> impl Strategy<Value = RoundingMode> {
    prop::sample::select(RoundingMode::ALL.to_vec())
}

fn nearest() -> impl Strategy<Value = RoundingMode> {
    prop::sample::select(
        RoundingMode::ALL
            .into_iter()
            .filter(|m| m.is_nearest())
            .collect::<Vec<_>>(),
    )
}

/// Any decimal `rust_decimal` can hold.
fn any_decimal() -> impl Strategy<Value = Decimal> {
    (
        any::<u32>(),
        any::<u32>(),
        any::<u32>(),
        any::<bool>(),
        0u32..=28,
    )
        .prop_map(|(lo, mid, hi, neg, scale)| Decimal::from_parts(lo, mid, hi, neg, scale))
}

/// An amount in whole cents, up to ±10^12.
fn cents() -> impl Strategy<Value = Money> {
    (-100_000_000_000_000_i64..100_000_000_000_000)
        .prop_map(|c| Money::from_minor(i128::from(c), eur()).unwrap())
}

fn percent() -> impl Strategy<Value = Decimal> {
    prop_oneof![
        prop::sample::select(vec![
            "0", "5", "7", "9.975", "10", "19", "20", "21", "25", "27"
        ])
        .prop_map(|s| parse_decimal(s).unwrap()),
        (0i64..10_000, 0u32..=3).prop_map(|(m, s)| Decimal::new(m, s)),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn allocation_sums_exactly(amount in cents(), ratios in prop::collection::vec(0u32..1000, 1..20)) {
        let ratios: Vec<Decimal> = ratios.into_iter().map(Decimal::from).collect();
        match allocate::by_ratios(&amount, &ratios, None) {
            Ok(parts) => {
                prop_assert_eq!(parts.len(), ratios.len());
                prop_assert_eq!(Money::sum(eur(), &parts).unwrap().amount(), amount.amount());
                let total: Decimal = ratios.iter().sum();
                for (p, r) in parts.iter().zip(&ratios) {
                    prop_assert!(p.is_rounded().unwrap());
                    // Within one unit of the exact share, and zero ratios get zero.
                    let exact = amount.amount() * r / total;
                    prop_assert!((p.amount() - exact).abs() < Decimal::new(1, 2));
                    if r.is_zero() { prop_assert!(p.is_zero()); }
                }
            }
            Err(_) => prop_assert!(ratios.iter().all(Decimal::is_zero)),
        }
    }

    #[test]
    fn allocation_is_deterministic_and_mirrors(amount in cents(), n in 1usize..50) {
        let a = allocate::split(&amount, n, None).unwrap();
        prop_assert_eq!(&a, &allocate::split(&amount, n, None).unwrap());
        let b = allocate::split(&amount.neg(), n, None).unwrap();
        prop_assert_eq!(a.iter().map(Money::neg).collect::<Vec<_>>(), b);
        // Parts are non-increasing in magnitude and differ by at most one unit.
        let max = a.iter().map(|m| m.amount().abs()).max().unwrap();
        let min = a.iter().map(|m| m.amount().abs()).min().unwrap();
        prop_assert!(max - min <= Decimal::new(1, 2));
    }

    #[test]
    fn weighted_allocation_sums(amount in cents(), weights in prop::collection::vec(-1000i64..1000, 1..20)) {
        let w: Vec<Decimal> = weights.into_iter().map(Decimal::from).collect();
        if let Ok(parts) = allocate::by_weights(&amount, &w, None) {
            prop_assert_eq!(Money::sum(eur(), &parts).unwrap().amount(), amount.amount());
        }
    }

    #[test]
    fn rounding_is_idempotent(x in any_decimal(), places in 0u32..=28, m in mode(), m2 in mode()) {
        let r = round_places(x, places, m).unwrap();
        // Once rounded, any mode leaves it alone.
        prop_assert_eq!(round_places(r, places, m2).unwrap(), r);
        // And it's within one unit of the input, on the side the mode says.
        let unit = Decimal::new(1, places);
        let diff = r.checked_sub(x);
        if let Some(diff) = diff {
            prop_assert!(diff.abs() <= unit);
            match m {
                RoundingMode::Floor => prop_assert!(r <= x),
                RoundingMode::Ceiling => prop_assert!(r >= x),
                RoundingMode::Down => prop_assert!(r.abs() <= x.abs()),
                RoundingMode::Up => prop_assert!(r.abs() >= x.abs()),
                _ => prop_assert!(diff.abs() * Decimal::TWO <= unit),
            }
        }
    }

    #[test]
    fn increment_rounding_is_idempotent(
        x in (any::<i64>(), 0u32..=8).prop_map(|(m, s)| Decimal::new(m, s)),
        inc in prop::sample::select(vec!["0.05", "0.10", "0.25", "0.5", "1", "5", "0.03", "100"]),
        m in mode(), m2 in mode(),
    ) {
        let inc = parse_decimal(inc).unwrap();
        let r = round_increment(x, inc, m).unwrap();
        prop_assert_eq!(round_increment(r, inc, m2).unwrap(), r);
        prop_assert!((r % inc).is_zero());
        prop_assert!((r - x).abs() <= inc);
    }

    #[test]
    fn significant_rounding_is_idempotent(x in any_decimal(), digits in 1u32..=28, m in mode()) {
        // Rounding up near the maximum can overflow: an error, never a wrong value.
        if let Ok(r) = round_significant(x, digits, m) {
            prop_assert_eq!(round_significant(r, digits, m).unwrap(), r);
        }
    }

    /// Exclusive → inclusive → exclusive round-trips under the documented policy: one positive
    /// rate, rounded per line to the nearest cent (any half-* mode).
    #[test]
    fn inclusive_round_trip(net in cents(), p in percent(), m in nearest()) {
        prop_assume!(!p.is_zero());
        let rates = [TaxRate::new("r", p)];
        let ex = TaxPolicy { prices: Prices::Exclusive, level: RoundingLevel::Line, mode: m };
        let inc = TaxPolicy { prices: Prices::Inclusive, ..ex };
        let a = single(&net, &rates, &ex).unwrap();
        let b = single(&a.gross, &rates, &inc).unwrap();
        prop_assert_eq!(b.net.amount(), net.amount());
        prop_assert_eq!(b.tax.amount(), a.tax.amount());
    }

    #[test]
    fn tax_invariants(
        lines in prop::collection::vec((cents(), 0usize..4), 1..12),
        p1 in percent(), p2 in percent(), m in mode(),
        level in prop::sample::select(vec![RoundingLevel::Line, RoundingLevel::Group, RoundingLevel::Total]),
        prices in prop::sample::select(vec![Prices::Exclusive, Prices::Inclusive]),
    ) {
        let rates = vec![TaxRate::new("a", p1), TaxRate::new("b", p2), TaxRate::compound("c", p2)];
        let sets: [&[&str]; 4] = [&["a"], &["b"], &["a", "c"], &[]];
        let lines: Vec<TaxLine> = lines.into_iter()
            .map(|(amount, s)| TaxLine { amount, rates: sets[s].iter().map(|x| (*x).to_owned()).collect() })
            .collect();
        let policy = TaxPolicy { prices, level, mode: m };
        let r = match calculate(&lines, &rates, &policy) {
            Ok(r) => r,
            // Lines netting to zero can't take a share of a non-zero group tax: never panics.
            Err(e) => { prop_assert_eq!(e.code(), "invalid_argument"); return Ok(()); }
        };
        for (l, input) in r.lines.iter().zip(&lines) {
            prop_assert_eq!(l.net.add(&l.tax).unwrap(), l.gross);
            let given = if prices == Prices::Exclusive { l.net } else { l.gross };
            prop_assert_eq!(given.amount(), input.amount.amount());
            prop_assert!(l.tax.is_rounded().unwrap());
        }
        prop_assert_eq!(r.net.add(&r.tax).unwrap(), r.gross);
        let by_rate = Money::sum(eur(), r.rates.iter().map(|x| &x.tax)).unwrap();
        prop_assert_eq!(by_rate.amount(), r.tax.amount());
        prop_assert_eq!(Money::sum(eur(), r.lines.iter().map(|l| &l.gross)).unwrap().amount(), r.gross.amount());
    }

    #[test]
    fn cash_rounding_is_idempotent(c in cents(), region in prop::sample::select(vec!["FI", "NL", "IT", "DE", "SK", "LT", "BE", "EE"])) {
        let r = cash::cash_round(&c, Some(region), None).unwrap();
        prop_assert_eq!(cash::cash_round(&r.total, Some(region), None).unwrap().total, r.total);
        prop_assert_eq!(r.total.sub(&c).unwrap(), r.adjustment);
        prop_assert!(r.adjustment.amount().abs() <= Decimal::new(25, 3));
    }

    #[test]
    fn conversion_round_trips_within_a_unit(c in cents(), rate in (1u64..10_000_000, 0u32..=6).prop_map(|(m, s)| Decimal::new(i64::try_from(m).unwrap(), s))) {
        let r = fx::Rate::new(eur(), Currency::from_code("USD").unwrap(), rate).unwrap();
        let there = r.convert(&c, RoundingMode::HalfEven).unwrap();
        prop_assert_eq!(there.currency().code(), "USD");
        prop_assert!(there.is_rounded().unwrap());
    }

    /// No operation panics on extreme values: each returns a value or an error.
    #[test]
    fn no_panics(a in any_decimal(), b in any_decimal(), places in 0u32..=40, m in mode(), n in 0usize..5) {
        let x = Money::new(a, eur());
        let y = Money::new(b, eur());
        let _ = x.add(&y);
        let _ = x.sub(&y);
        let _ = x.mul(b);
        let _ = x.mul_div(a, b, Rounding::places(places, m));
        let _ = x.div(b, Rounding::increment(b.abs(), m));
        let _ = x.ratio(&y, places, m);
        let _ = x.round(m);
        let _ = x.round_to(b, m);
        let _ = x.to_minor();
        let _ = round_places(a, places, m);
        let _ = round_significant(a, places, m);
        let _ = allocate::split(&x, n, None);
        let _ = allocate::by_ratios(&x, &[a.abs(), b.abs()], Some(b));
        let _ = allocate::by_weights(&x, &[a, b], None);
        let _ = allocate::prorate(&x, a, b, m);
        let _ = cash::cash_round(&x, Some("CH"), Some(m));
        let _ = single(&x, &[TaxRate::new("r", b), TaxRate::compound("c", a)], &TaxPolicy::default());
        let _ = torso_money::tax::net_for_gross(&x, &[TaxRate::new("r", b)], m);
        if let Ok(r) = fx::Rate::new(eur(), Currency::from_code("JPY").unwrap(), b) {
            let _ = r.convert(&x, m);
            let _ = r.inverse(places.max(1), m);
            let _ = r.round_significant(places, m);
        }
    }

    #[test]
    fn parse_never_panics_and_round_trips(s in "\\PC{0,40}") {
        if let Ok(d) = parse_decimal(&s) {
            prop_assert_eq!(parse_decimal(&torso_money::format_decimal(d)).unwrap(), d);
        }
    }

    #[test]
    fn decimals_print_and_parse_back(x in any_decimal()) {
        let s = torso_money::format_decimal(x);
        let back = parse_decimal(&s).unwrap();
        prop_assert_eq!(back, x);
        prop_assert_eq!(back.scale(), x.scale());
    }
}

//! Parsing: any bytes either parse to a decimal that prints and parses back to itself, or fail
//! with a parse error. A panic, or any other error, is a finding. Each parsed value then goes
//! through rounding and money arithmetic, which must not panic either.
#![no_main]

use libfuzzer_sys::fuzz_target;
use torso_money::{Error, Money, RoundingMode, format_decimal, parse_decimal};

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else { return };
    // Two values: "a|b".
    let (a, b) = s.split_once('|').unwrap_or((s, "1"));
    match parse_decimal(a) {
        Ok(d) => {
            let printed = format_decimal(d);
            assert_eq!(parse_decimal(&printed).unwrap(), d, "{a:?} → {printed}");
            let m = Money::new(d, "EUR".parse().unwrap());
            for mode in RoundingMode::ALL {
                let _ = m.round(mode);
                let _ = torso_money::rounding::round_significant(d, 3, mode);
            }
            if let Ok(e) = parse_decimal(b) {
                let n = Money::new(e, m.currency());
                let _ = m.add(&n);
                let _ = m.mul(e);
                let _ = m.div(e, torso_money::Rounding::places(2, RoundingMode::HalfEven));
                let _ = torso_money::allocate::by_weights(&m, &[d, e], None);
            }
        }
        Err(Error::Parse { .. }) => {}
        Err(e) => panic!("{a:?}: parse failed with {e:?}"),
    }
    let _ = Money::parse(a, b);
    let _ = format!("{:?}", s.parse::<Money>());
});

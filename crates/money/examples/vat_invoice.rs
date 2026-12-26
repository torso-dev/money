// An EU invoice with two VAT rates, rounded per rate (EN 16931 BR-CO-17), and the same lines
// rounded per line for comparison.
//
// `cargo run -p torso-money --example vat_invoice`

use torso_money::tax::{RoundingLevel, TaxLine, TaxPolicy, TaxRate, calculate};
use torso_money::{Money, RoundingMode, parse_decimal};

#[allow(clippy::print_stdout)] // Examples print their results.
fn main() -> Result<(), torso_money::Error> {
    let rates = [
        TaxRate::new("de-std", parse_decimal("19")?),
        TaxRate::new("de-red", parse_decimal("7")?),
    ];
    let line = |amount: &str, rate: &str| -> Result<TaxLine, torso_money::Error> {
        Ok(TaxLine {
            amount: Money::parse(amount, "EUR")?,
            rates: vec![rate.to_owned()],
        })
    };
    let lines = [
        line("10.00", "de-std")?,
        line("0.25", "de-red")?,
        line("0.25", "de-red")?,
        line("0.25", "de-red")?,
    ];
    let per_rate = TaxPolicy {
        level: RoundingLevel::Group,
        mode: RoundingMode::HalfUp,
        ..TaxPolicy::default()
    };
    let per_line = TaxPolicy {
        level: RoundingLevel::Line,
        ..per_rate
    };
    let a = calculate(&lines, &rates, &per_rate)?;
    let b = calculate(&lines, &rates, &per_line)?;
    for r in &a.rates {
        println!("{} {} % on {}: {}", r.rate, r.percent, r.base, r.tax);
    }
    println!("gross per rate {}, per line {}", a.gross, b.gross);
    assert_eq!(a.gross.amount_string(), "12.70");
    assert_eq!(b.gross.amount_string(), "12.71");
    Ok(())
}

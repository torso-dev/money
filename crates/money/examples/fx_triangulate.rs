// Deutsche Mark to French franc through the euro, the way Council Regulation (EC) No 1103/97
// requires: the euro amount rounded to three places in between.
//
// `cargo run -p torso-money --example fx_triangulate`

use torso_money::fx::{Rate, triangulate};
use torso_money::{Currency, Money, Rounding, RoundingMode, parse_decimal};

#[allow(clippy::print_stdout)] // Examples print their results.
fn main() -> Result<(), torso_money::Error> {
    let eur = Currency::from_code("EUR")?;
    let dem = Rate::new(eur, Currency::from_code("DEM")?, parse_decimal("1.95583")?)?;
    let frf = Rate::new(eur, Currency::from_code("FRF")?, parse_decimal("6.55957")?)?;
    let amount = Money::parse("100.00", "DEM")?;
    let mode = RoundingMode::HalfUp;
    let eu_rule = triangulate(&amount, &dem, &frf, Some(Rounding::places(3, mode)), mode)?;
    let exact = triangulate(&amount, &dem, &frf, None, mode)?;
    println!("{amount} = {eu_rule} (EU rule), {exact} (exact)");
    assert_eq!(eu_rule.amount_string(), "335.38");
    assert_eq!(exact.amount_string(), "335.39");
    Ok(())
}

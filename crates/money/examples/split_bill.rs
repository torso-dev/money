// Split a restaurant bill three ways, then let each person pay cash in Switzerland.
//
// `cargo run -p torso-money --example split_bill`

use torso_money::{Money, allocate, cash};

#[allow(clippy::print_stdout)] // Examples print their results.
fn main() -> Result<(), torso_money::Error> {
    let bill = Money::parse("100.00", "CHF")?;
    let shares = allocate::split(&bill, 3, None)?;
    // No cent lost or invented: 33.34 + 33.33 + 33.33 = 100.00.
    assert_eq!(Money::sum(bill.currency(), &shares)?, bill);
    for share in &shares {
        let paid = cash::cash_round(share, Some("CH"), None)?;
        println!(
            "{share} → pay {} in cash (rounding {})",
            paid.total,
            paid.adjustment.amount_string()
        );
    }
    let paid = cash::cash_round(&shares[0], Some("CH"), None)?;
    assert_eq!(paid.total.amount_string(), "33.35");
    Ok(())
}

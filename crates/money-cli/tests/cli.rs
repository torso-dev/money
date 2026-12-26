//! The CLI end to end.

use assert_cmd::Command;
use predicates::prelude::*;

fn cli() -> Command {
    Command::cargo_bin("torso-money").unwrap()
}

#[test]
fn currency() {
    cli()
        .args(["currency", "978"])
        .assert()
        .success()
        .stdout(predicate::str::contains("EUR 978 Euro"));
    cli()
        .args(["currency", "dem"])
        .assert()
        .success()
        .stdout(predicate::str::contains("withdrawn 2002-03"));
    cli()
        .args(["currency", "--list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("JPY 392"));
    cli()
        .args(["currency", "ZZZ"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown currency"));
}

#[test]
fn round_and_cash() {
    cli()
        .args(["round", "2.675", "USD", "--mode", "half-up"])
        .assert()
        .success()
        .stdout("2.68 USD\n");
    cli()
        .args(["round", "1.024", "CHF", "--increment", "0.05"])
        .assert()
        .success()
        .stdout("1.00 CHF\n");
    cli()
        .args(["cash", "17.97", "CHF", "--region", "CH"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with("17.95 CHF (rounding -0.02"));
    cli()
        .args(["cash", "1.03", "EUR", "--region", "DE"])
        .assert()
        .success()
        .stdout(predicate::str::contains("isn't rounded"));
    cli()
        .args(["--json", "cash", "2.05", "NZD", "--region", "NZ"])
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""amount": "2.00""#));
    cli()
        .args(["cash", "--rules"])
        .assert()
        .success()
        .stdout(predicate::str::contains("EUR FI"));
}

#[test]
fn split() {
    cli()
        .args(["split", "100.00", "EUR", "--parts", "3"])
        .assert()
        .success()
        .stdout("33.34 EUR\n33.33 EUR\n33.33 EUR\n");
    cli()
        .args(["split", "1000", "JPY", "--ratios", "1,2,3"])
        .assert()
        .success()
        .stdout("167 JPY\n333 JPY\n500 JPY\n");
    cli()
        .args([
            "--json", "split", "10.00", "CHF", "--parts", "3", "--unit", "0.05",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""amount": "3.35""#));
    cli()
        .args(["split", "10.001", "EUR", "--parts", "3"])
        .assert()
        .failure();
    // Floats never sneak in: "1e2" is exact text, "0.1" stays 0.1.
    cli()
        .args(["split", "1e2", "EUR", "--parts", "2"])
        .assert()
        .success()
        .stdout("50.00 EUR\n50.00 EUR\n");
}

#[test]
fn tax() {
    let input = r#"{"rates":[{"id":"de-std","percent":"19"}],"lines":[
        {"amount":{"amount":"0.33","currency":"EUR"},"rates":["de-std"]},
        {"amount":{"amount":"0.33","currency":"EUR"},"rates":["de-std"]},
        {"amount":{"amount":"0.33","currency":"EUR"},"rates":["de-std"]}]}"#;
    cli()
        .args(["tax", "-"])
        .write_stdin(input)
        .assert()
        .success()
        .stdout(predicate::str::contains("gross 1.17 EUR"));
    cli()
        .args(["tax", "-", "--level", "group"])
        .write_stdin(input)
        .assert()
        .success()
        .stdout(predicate::str::contains("gross 1.18 EUR"));
    cli()
        .args(["--json", "tax", "-", "--inclusive"])
        .write_stdin(input)
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""gross": {"#));
    cli()
        .args(["net-for", "9.99", "GBP", "--rates", "20"])
        .assert()
        .success()
        .stdout(predicate::str::contains("no net price"));
    cli()
        .args(["net-for", "10.00", "GBP", "--rates", "20"])
        .assert()
        .success()
        .stdout("8.33 GBP\n");
}

#[test]
fn fx() {
    cli()
        .args(["convert", "100", "EUR", "--rate", "EUR/USD=1.0832"])
        .assert()
        .success()
        .stdout("108.32 USD\n");
    cli()
        .args([
            "convert",
            "100",
            "DEM",
            "--rate",
            "EUR/DEM=1.95583",
            "--via",
            "EUR/FRF=6.55957",
            "--intermediate-places",
            "3",
        ])
        .assert()
        .success()
        .stdout("335.38 FRF\n");
    cli()
        .args(["cross", "EUR/USD=1.0832", "EUR/GBP=0.8571"])
        .assert()
        .success()
        .stdout("USD/GBP=0.791267\n");
    cli()
        .args(["convert", "1", "EUR", "--rate", "EUR/USD=0"])
        .assert()
        .failure();
}

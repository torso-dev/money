# Rust

The crate isn't on crates.io. Add it from Git:

```toml
[dependencies]
torso-money = { git = "https://github.com/torso-dev/money" }
```

```rust
use torso_money::{Money, allocate};

let bill = Money::parse("100.00", "EUR")?;
let shares = allocate::split(&bill, 3, None)?;
assert_eq!(shares[0].amount_string(), "33.34");
```

For the full API, run `cargo doc -p torso-money --open` in a checkout. There are more examples in
[`crates/money/examples`](../../crates/money/examples).

Amounts are `rust_decimal::Decimal`. `rust_decimal`'s own operators round silently when a result needs
more than 28 decimal places, so use `Money`'s methods, which return `Error::Precision` instead.

`Money` works with Serde, as `{"amount": "12.30", "currency": "EUR"}`. It doesn't accept a JSON number
for the amount.

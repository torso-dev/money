# torso-money

The Rust code behind Torso Money. It does no I/O. See [docs/MONEY.md](../../docs/MONEY.md) for the
design, and [docs/money/rust.md](../../docs/money/rust.md) for how to use it.

`node scripts/datagen.ts` generates, from `data`, the currency table in
`crates/currency-data` and the cash rounding rules in `src/data.rs`.

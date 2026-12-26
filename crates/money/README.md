# torso-money

The Rust code behind Torso Money. It does no I/O. See [docs/MONEY.md](../../docs/MONEY.md) for the
design, and [docs/money/rust.md](../../docs/money/rust.md) for how to use it.

`src/data.rs`, the currency table, is generated from `data` by `node scripts/datagen.ts`.

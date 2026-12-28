# Swift and Kotlin

`crates/money-ffi` is a UniFFI crate, so Swift and Kotlin bindings come from the same
definition as the JavaScript ones. Generate them with `uniffi-bindgen` from the same UniFFI
version as the crate (`uniffi` in the workspace's `Cargo.toml`, 0.31.2):

```sh
cargo install uniffi --version 0.31.2 --features cli --locked
cargo build --locked -p torso-money-ffi
# libtorso_money_ffi.dylib on macOS, .so on Linux
uniffi-bindgen generate --library target/debug/libtorso_money_ffi.dylib \
  --language swift --language kotlin --out-dir target/bindings/money --no-format
```

That writes:

- `TorsoMoney.swift`, `TorsoMoneyFFI.h` and `TorsoMoneyFFI.modulemap`, for a target linking
  `libtorso_money_ffi`;
- `dev/torso/money/torso_money.kt`, which loads `torso_money_ffi` through JNA.

The functions match the FFI crate's exports (`moneyAdd`, `allocateSplit`, `cashRound`,
`taxCalculate`, `fxConvert`, …), amounts as `String` and minor units as `Int64`/`Long`. Errors are
`MoneyError` cases named after the stable [codes](errors.md).

There is no Swift package or Gradle module for Money yet: build the
FFI crate for your targets (`cargo build -p torso-money-ffi --release --target …`) and add the
generated files.

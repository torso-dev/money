# Fuzzing

`parse` puts any text through the parser, then rounds, multiplies, divides and splits what it reads.
A number has to print and parse back to the same value. Any panic, or an error other than `parse`
from the parser, is a finding. An input can hold two numbers, as `a|b`.

It needs nightly Rust and [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz):

```sh
rustup toolchain install nightly
cargo +nightly install cargo-fuzz --locked
cd crates/money/fuzz
mkdir -p corpus/parse
cargo fuzz run -O -a parse corpus/parse seeds/parse -- -max_len=300
```

A finding is saved in `artifacts/parse`. Run it again with
`cargo fuzz run -O -a parse artifacts/parse/<file>`.

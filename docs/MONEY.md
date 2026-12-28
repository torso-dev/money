# Torso Money: design and limitations

The guides are in [docs/money](money/getting-started.md). This page is for people working on Money, or
deciding whether to use it.

| Path                                      | What                                                  |
| ----------------------------------------- | ----------------------------------------------------- |
| [`crates/money`](../crates/money)         | The maths, in Rust, with the currency data            |
| [`crates/money-ffi`](../crates/money-ffi) | What the Rust exposes to JavaScript                   |
| [`crates/money-cli`](../crates/money-cli) | The `torso-money` command line                        |
| [`packages/money`](../packages/money)     | The npm package: WebAssembly, and JSI on React Native |

## Exactness

- Amounts are never floating point numbers. They cross from JavaScript to Rust as strings, and minor
  units as 64-bit integers.
- An amount has up to 28 decimal places and can be up to about ±7.9 × 10²⁸, the limits of
  [`rust_decimal`](https://docs.rs/rust_decimal). A result outside them is an error.
- `rust_decimal`'s own operators round silently when a result needs more than 28 places. Money does
  the arithmetic in 1024-bit integers instead (`crates/money/src/wide.rs`), so it can tell.
- Division, conversion and tax are worked out exactly and then rounded once.
- The parser takes digits, one decimal point, a sign and an exponent. It doesn't take thousands
  separators, spaces, `NaN` or hex.

## Data

The currency table is a few kilobytes, compiled in. It lives in its own dependency-free crate,
`crates/currency-data`. `crates/money/scripts/datagen.ts`
generates it from ISO 4217 and Unicode CLDR 49. Where they disagree about a current currency's minor units, it uses
ISO's: HUF has 2 in ISO and 0 in CLDR.

`crates/money/data/cash-rounding.json` has the cash rounding rules. The generator fails if one marked
`cldr-49` doesn't match CLDR, or if CLDR has one that's missing.

## Limitations

- It doesn't know which tax rates apply where, and doesn't fetch exchange rates.
- It doesn't format amounts for display.
- Cash rounding covers the countries in the table only, and the rules can change. The laws for
  Estonia, Finland and Lithuania were checked through official guidance, not the text of the law. Danish and Czech
  law don't say how to round an exact half, so Money rounds it up.

## Tests

| Tests                             | What they check                                                                                |
| --------------------------------- | ---------------------------------------------------------------------------------------------- |
| `crates/money/tests/fixtures`     | Worked examples of tax, cash rounding, splits and conversion, each with its source             |
| `crates/money/tests/differential` | 2,792 cases against Python's `decimal`, and random ones against `rust_decimal`                 |
| `crates/money/tests/properties`   | Random values: splits add up, net plus tax is gross, rounding twice changes nothing, no panics |
| `crates/money/fuzz`               | Random text through the parser and the arithmetic                                              |
| `packages/money/test`             | The TypeScript API, a production Vite build and a Cloudflare Worker                            |

# @torso/money

## 0.3.0

### Minor Changes

- **Breaking (Rust):** `TaxPolicy::default()`, and a tax policy read from JSON without `mode`, now
  round tax half-up, as documented and as the JavaScript API and the CLI already did. They rounded
  half-even before. Set `mode: RoundingMode::HalfEven` to keep the old results.

  `"group"` tax rounding now rounds once per rate over every line that has it, as EU invoices
  require, including lines that also carry other rates. It used to round once per distinct list of
  rates, which gave a different VAT total for a rate when only some of its lines had a second rate.
  Invoices where each line has a single rate are unchanged.

  An exchange rate read from JSON is now checked like one made with `Rate::new`: a zero or negative
  rate, or the same currency twice, is an error.

## 0.2.1

### Patch Changes

- Now published from GitHub Actions with npm provenance, so you can check which commit a release was built from. No code changes.

## 0.2.0

### Minor Changes

- Initial release: exact money maths in the browser, Node.js, Cloudflare Workers and React Native.

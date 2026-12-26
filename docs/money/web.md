# Web and Node

The package is a WebAssembly module that loads with top-level await when you import it.

- **Browsers**: your bundler needs to target ES2022 or later. With Vite, set `build.target` to
  `es2022` and add `@torso/money` to `optimizeDeps.exclude`; otherwise Vite's pre-bundling breaks the
  URL of the `.wasm` file.
- **Node.js** needs no setup, but use `import`, not `require`.
- **Cloudflare Workers** needs no setup.

## API

Your editor shows the documentation for each of these.

| Guide                              | Exports                                                                              |
| ---------------------------------- | ------------------------------------------------------------------------------------ |
| [Amounts](getting-started.md)      | `Money`, `normalizeDecimal`, `decimalFromNumberLossy`                                |
| [Rounding](rounding.md)            | `Money#round`, `Money#roundTo`, `roundDecimal`, `roundSignificant`, `ROUNDING_MODES` |
| [Splitting amounts](allocation.md) | `Money#split`, `Money#allocate`, `Money#allocateByWeights`, `Money#prorate`          |
| [Cash rounding](cash-rounding.md)  | `cashRound`, `cashRules`                                                             |
| [Tax](tax.md)                      | `calculateTax`, `netForGross`                                                        |
| [Currency conversion](fx.md)       | `ExchangeRate`, `crossRate`, `triangulate`                                           |
| [Currencies](currencies.md)        | `currency`, `currencies`, `currenciesForRegion`, `dataInfo`                          |
| [Errors](errors.md)                | `MoneyError`, `fixFor`                                                               |

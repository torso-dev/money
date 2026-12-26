# Torso Money

Exact money maths in the browser, Node.js, Cloudflare Workers and React Native.

Add, split, round, tax and convert amounts without floating point errors. Amounts are decimal
strings, and nothing is rounded unless you ask. The same Rust code runs on every platform, so your
app and your server get the same answers.

- Nine rounding modes, to decimal places or to any increment.
- Cash rounding by country, such as 0.05 in Switzerland.
- Splits that always add up to the original amount.
- Tax-inclusive and exclusive prices, with tax rounded per line, per rate or per total.
- Currency conversion with your own rates.
- Every ISO 4217 currency, including withdrawn ones.

## Install

```sh
npm install @torso/money
```

On React Native, also install the library that loads the native code, then rebuild the app:

```sh
npm install @torso/money @ubjs/react-native@0.31.0-8
```

You need the New Architecture, and Android 10 (API 29) or iOS 15.1 or later. The package has Android
builds for `arm64-v8a` and `x86_64`, and iOS builds for devices and Apple silicon simulators.

In the browser, Money is a WebAssembly module that loads with top-level await, so your bundler needs
to target ES2022 or later. With Vite, set `build.target` to `es2022` and add `@torso/money` to
`optimizeDeps.exclude`.

Cloudflare Workers needs no extra setup.

## Use

```ts
import { ExchangeRate, Money, calculateTax, cashRound } from "@torso/money";

const bill = Money.of("100.00", "EUR");
bill.plus(Money.of("0.10", "EUR")).amount; // "100.10"
bill.split(3).map(String); // ["33.34 EUR", "33.33 EUR", "33.33 EUR"]

// Swiss cash payments are rounded to 0.05.
cashRound(Money.of("17.97", "CHF"), { region: "CH" }).total.amount; // "17.95"

const vat = [{ id: "vat", percent: "20" }];
calculateTax([{ amount: bill, rates: ["vat"] }], vat).gross.amount; // "120.00"

ExchangeRate.of("EUR", "USD", "1.0832").convert(bill).amount; // "108.32"
```

Pass amounts as strings or bigints. A `number` throws, because it can't hold most decimals exactly.

Money doesn't format amounts for display. `Intl.NumberFormat` does, and it accepts decimal strings:

```ts
new Intl.NumberFormat("de-DE", { style: "currency", currency: "EUR" }).format(bill.amount);
// "100,00 €"
```

## Guides

- [Getting started](https://github.com/torso-dev/money/blob/main/docs/money/getting-started.md)
- [Rounding](https://github.com/torso-dev/money/blob/main/docs/money/rounding.md)
- [Cash rounding](https://github.com/torso-dev/money/blob/main/docs/money/cash-rounding.md)
- [Splitting amounts](https://github.com/torso-dev/money/blob/main/docs/money/allocation.md)
- [Tax](https://github.com/torso-dev/money/blob/main/docs/money/tax.md)
- [Currency conversion](https://github.com/torso-dev/money/blob/main/docs/money/fx.md)
- [Currencies](https://github.com/torso-dev/money/blob/main/docs/money/currencies.md)
- [Errors](https://github.com/torso-dev/money/blob/main/docs/money/errors.md)
- [Command line](https://github.com/torso-dev/money/blob/main/docs/money/cli.md)
- [Design and limitations](https://github.com/torso-dev/money/blob/main/docs/MONEY.md)

## Licence

[MIT](https://github.com/torso-dev/money/blob/main/LICENSE).

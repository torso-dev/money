# Getting started

## Install

```sh
$ pnpm add @torso/money
```

In the browser, Node.js and Cloudflare Workers the package uses WebAssembly, which loads with
top-level await when you import it. The API is synchronous after that. See [Web and Node](web.md) for
bundler settings, and [React Native](react-native.md) for the extra package it needs.

## Amounts

```ts
import { Money } from "@torso/money";

const price = Money.of("12.30", "EUR");
price.times("3").amount; // "36.90"
price.plus(Money.of("0.70", "EUR")).toString(); // "13.00 EUR"
```

- Pass amounts as strings or bigints. A `number` throws, because it can't hold most decimals
  exactly.
- A `Money` never changes: every method returns a new one.
- Adding or comparing two currencies throws `currency_mismatch`. [Convert](fx.md) one first.
- `toString()` gives `"12.30 EUR"`, for logs. To show an amount to people, pass `price.amount` to
  `Intl.NumberFormat`, which accepts decimal strings.
- `JSON.stringify(price)` gives `{"amount":"12.30","currency":"EUR"}`, and `Money.fromJSON` reads it
  back.

## Examples

- [`split-bill.ts`](../../packages/money/examples/split-bill.ts) splits 100.00 CHF three ways and
  rounds each share for cash.
- [`vat-invoice.ts`](../../packages/money/examples/vat-invoice.ts) shows the same invoice with VAT
  rounded per rate and per line.
- [`fx.ts`](../../packages/money/examples/fx.ts) converts with a rate, and between two old
  currencies through the euro.

# Currency conversion

You supply the rates: Money never fetches one.

```ts
import { ExchangeRate, Money, crossRate } from "@torso/money";

const eurusd = ExchangeRate.of("EUR", "USD", "1.0832"); // 1 EUR = 1.0832 USD
eurusd.convert(Money.of("100.00", "EUR")).amount; // "108.32"
eurusd.convert(Money.of("108.32", "USD")).amount; // "100.00"
```

`convert` works in both directions and rounds once, to the target currency's minor unit. The default
mode is `halfUp`. Pass a rounding rule as the third argument to round to something else.

## Working out other rates

An inverse or a cross rate rarely ends, so you choose how many significant digits to keep:

- `eurusd.inverse(6)` gives USD/EUR.
- `crossRate(eurusd, eurgbp, 6)` gives USD/GBP.
- `eurusd.roundSignificant(4)` rounds the rate itself.

## Converting through a third currency

`triangulate(money, fromRate, toRate)` converts through the currency that the two rates share, without
working out a cross rate. It rounds once, at the end.

The EU's rule for converting between two former national currencies (Council Regulation (EC) No
1103/97, article 4) also rounds the euro amount in between, to at least three places. For that, pass
`{ intermediate: { places: 3, mode: "halfUp" } }`. It can change the answer: 100 DEM is 335.38 FRF by
the EU's rule, and 335.39 FRF without it. [`fx.ts`](../../packages/money/examples/fx.ts) has the code.

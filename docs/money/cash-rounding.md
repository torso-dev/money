# Cash rounding

Some countries have no 1 or 2 cent coins, so shops round the total when you pay in cash. Round only
the total of a cash payment, not the lines, the tax or a card payment.

```ts
import { Money, cashRound } from "@torso/money";

const paid = cashRound(Money.of("17.97", "CHF"), { region: "CH" });
paid.total.amount; // "17.95"
paid.adjustment.amount; // "-0.02", to print on the receipt
paid.rule?.source; // where the rule comes from
```

Pass the `region` as a two-letter country code. Euro rounding depends on the country, so without a
region, or with one that doesn't round, such as `DE`, a euro total is only rounded to the cent.

## Rules

`cashRules()` returns every rule, and they're also in
[`data/cash-rules.json`](data/cash-rules.json). Each has its increment, start date and source, and
whether it's set in law.

- Euro countries: Belgium, Estonia, Finland, Ireland, Italy, Lithuania, the Netherlands and Slovakia
  round to 0.05.
- Very small totals can have their own rule. Finland and Estonia don't round 1 or 2 cents, Belgium
  and Lithuania don't round anything under 5 cents, and Slovakia rounds 1 and 2 cents up to 5.
- New Zealand rounds to 0.10, and leaves it to shops how to round exactly 5 cents. The default is
  down. Pass `mode: "halfUp"` for up.
- The United States has no rule here. Since November 2026, shops there may round to 5 cents when they
  can't give exact change. To do that, use `total.roundTo({ increment: "0.05", mode: "halfUp" })`.

Rules marked `"cldr"` have increments that match Unicode CLDR's data. Those marked `"cited"` aren't in
CLDR, and were checked against the source they name in December 2026. Some of the `"cldr"` rules
have no start date or national source. Rules change, so check the ones you rely on.

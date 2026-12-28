# Tax

`calculateTax(lines, rates, policy)` works out the tax on some lines in one currency. You decide which
rates apply.

```ts
import { Money, calculateTax } from "@torso/money";

const rates = [{ id: "vat", percent: "20" }];
const lines = [{ amount: Money.of("9.99", "GBP"), rates: ["vat"] }];

const { net, tax, gross } = calculateTax(lines, rates, { prices: "inclusive" });
// net 8.32, tax 1.67, gross 9.99
```

- A **rate** has an `id` and a `percent`, as a string. A `compound` rate is charged on the net amount
  plus the taxes listed before it on the line, as Quebec's QST was before 2013.
- A **line** has an `amount` and the ids of its rates, in the order they're charged.

For every line and for the totals, `net + tax` is exactly `gross`. The lines and the rates add up to
the totals.

## Policy

| Option   | Values                                | Default       |
| -------- | ------------------------------------- | ------------- |
| `prices` | `"exclusive"` or `"inclusive"` of tax | `"exclusive"` |
| `level`  | `"line"`, `"group"` or `"total"`      | `"line"`      |
| `mode`   | A [rounding mode](rounding.md)        | `"halfUp"`    |

`level` is where tax is rounded, which can change the total by a cent or more:

- `"line"` rounds the tax on each line, as many receipts do.
- `"group"` rounds once for each rate, over every line that has it (a line with two rates counts
  towards both). Use it for EU invoices, which show the VAT for each rate (Directive 2006/112/EC
  article 226, EN 16931).
- `"total"` rounds once for the whole document.

For three lines of 0.33 at 19%, the tax is 0.18 per line and 0.19 per rate. With `"group"` and
`"total"`, the rounded tax is then shared out over the lines, so they still add up.
[`vat-invoice.ts`](../../packages/money/examples/vat-invoice.ts) compares the two on an invoice.

## Finding a net price

`netForGross(gross, rates)` gives the net price that comes to exactly `gross` once tax is added, or
`undefined` if there isn't one. At 20%, no net price in whole pence comes to 9.99.

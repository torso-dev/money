# Errors

Every failure is a `MoneyError`. Its `code` doesn't change between versions, its `message` says what
went wrong and its `fix` says what to do.

```ts
import { Money, MoneyError } from "@torso/money";

try {
  Money.of("1,000", "EUR");
} catch (error) {
  if (error instanceof MoneyError && error.code === "parse") {
    // Not a plain decimal.
  }
}
```

| Code                | Cause                                                                                |
| ------------------- | ------------------------------------------------------------------------------------ |
| `parse`             | The text isn't a plain decimal: it has separators or spaces, say, or over 28 places  |
| `unknown_currency`  | There's no such ISO 4217 currency                                                    |
| `currency_mismatch` | The amounts are in different currencies                                              |
| `overflow`          | The result is too large (over about 7.9 × 10²⁸)                                      |
| `precision`         | The result needs more than 28 decimal places, or isn't a whole number of minor units |
| `division_by_zero`  | A divisor is zero, or the ratios add up to zero                                      |
| `no_minor_unit`     | The currency has no minor unit to round to, such as XAU                              |
| `invalid_argument`  | An argument is out of range. The message says which                                  |
| `type`              | An argument has the wrong type, such as a `number` for an amount. TypeScript only    |

`fixFor(code)` gives the `fix` for a code. In Rust, these are the variants of `torso_money::Error`.

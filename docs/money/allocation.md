# Splitting amounts

These methods divide an amount into parts that always add up to it:

- `money.split(3)` makes equal parts.
- `money.allocate(["1", "1", "2"])` divides by ratios. A ratio of zero gets nothing.
- `money.allocateByWeights(weights)` is the same, but weights can be negative. Use it to spread a
  discount over an invoice that has refunds on it. The weights can't add up to zero.

| Amount      | Divided       | Parts                  |
| ----------- | ------------- | ---------------------- |
| 100.00 EUR  | in 3          | 33.34, 33.33, 33.33    |
| 0.05 EUR    | in 3          | 0.02, 0.02, 0.01       |
| 1000 JPY    | by 1, 2 and 3 | 167, 333, 500          |
| −100.00 EUR | in 3          | −33.34, −33.33, −33.33 |

Each part is rounded down to a whole cent, then the cents left over go to the parts that lost the most
by rounding. If two lost the same, the earlier one gets it. This is known as the largest remainder
method.

To split into amounts that can be paid in cash, pass a `unit`: `money.split(3, { unit: "0.05" })`. The
amount has to be a multiple of it.

`money.prorate("12", "31")` gives one share, rounded to the cent: 12 days of a 31-day month, say. If
you need all the shares, use `allocate`, because shares that are rounded separately might not add up.

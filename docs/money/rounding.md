# Rounding

- `money.round(mode)` rounds to the currency's minor unit: 2 places for EUR, 0 for JPY, 3 for BHD.
- `money.roundTo({ places: 4 })` or `money.roundTo({ increment: "0.05", mode: "halfUp" })` rounds to
  something else.
- `roundDecimal("2.675", { places: 2, mode: "halfUp" })` rounds a number that isn't money.
- `roundSignificant("12345", 2)` gives `"12000"`.

The default mode is `halfEven`. For tax and currency conversion, it's `halfUp`.

| Mode          | 2.5 | −2.5 | 2.4 | 2.6 | 2.1 | −2.1 |
| ------------- | --- | ---- | --- | --- | --- | ---- |
| `halfEven`    | 2   | −2   | 2   | 3   | 2   | −2   |
| `halfUp`      | 3   | −3   | 2   | 3   | 2   | −2   |
| `halfDown`    | 2   | −2   | 2   | 3   | 2   | −2   |
| `halfCeiling` | 3   | −2   | 2   | 3   | 2   | −2   |
| `halfFloor`   | 2   | −3   | 2   | 3   | 2   | −2   |
| `up`          | 3   | −3   | 3   | 3   | 3   | −3   |
| `down`        | 2   | −2   | 2   | 2   | 2   | −2   |
| `ceiling`     | 3   | −2   | 3   | 3   | 3   | −2   |
| `floor`       | 2   | −3   | 2   | 2   | 2   | −3   |

`up` and `down` go away from and towards zero, as in Java and Python. `ceiling` and `floor` go up and
down the number line.

Rounding works on the exact value, so 2.675 rounds `halfUp` to 2.68. With JavaScript numbers,
`(2.675).toFixed(2)` gives 2.67, because 2.675 is stored as slightly less.

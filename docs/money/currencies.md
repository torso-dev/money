# Currencies

- `currency("EUR")` or `currency(978)` gives a currency's code, number, English name, minor units (2
  for EUR, 0 for JPY), the regions that use it today and when it was withdrawn, if it was.
- `currencies()` lists the current ones, and `currencies({ historic: true })` includes withdrawn ones.
- `currenciesForRegion("CH")` lists the ones used in a region.

They're all in [`data/currencies.json`](data/currencies.json).

XAU (gold), XDR, XTS, XXX and a few others have no minor units. You can calculate with them, but need
to say how many decimal places to round to.

When ISO has given a withdrawn currency's number to a new one, looking it up by number finds the new
one.

## Where the data comes from

The versions are in [`data/data-versions.json`](data/data-versions.json), and `dataInfo()` returns
them.

- The currencies come from ISO 4217, as of January 2026, through
  [datasets/currency-codes](https://github.com/datasets/currency-codes).
- The regions, and the minor units of withdrawn currencies, come from Unicode CLDR 49. ISO doesn't
  list them.

`crates/money/scripts/datagen.ts` explains how to update it.

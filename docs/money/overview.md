# Overview

Torso Money does exact money maths in the browser, Node.js, Cloudflare Workers and React Native. The
same Rust code runs on every platform and on the command line, so your app and your server get the
same answers. It's free and open source (MIT).

- **Amounts are decimal strings or bigints.** `0.1 + 0.2` is `0.3`.
- **Nothing is rounded unless you ask.** Division, conversion and tax take a rounding mode, and every
  other operation is exact or throws.
- **[Rounding](rounding.md)** has nine modes, to decimal places, increments or significant digits.
- **[Cash rounding](cash-rounding.md)** has each country's rule, with its source.
- **[Splits](allocation.md)** always add up to the original amount.
- **[Tax](tax.md)** can be included in prices or added, and rounded per line, per rate or per total.
- **[Currency conversion](fx.md)** uses the rates you give it.
- **[Currencies](currencies.md)** covers ISO 4217, including withdrawn currencies.

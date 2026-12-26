import {
  type DecimalInput,
  type RoundingModeName,
  type RoundingRule,
  code,
  count,
  text,
  toMode,
  toRule,
} from "./decimal";
import { call } from "./errors";
import * as ffi from "./ffi";
import { Money, wire } from "./money";

/** An exchange rate: 1 `base` = `rate` `quote`. Immutable. */
export class ExchangeRate {
  readonly base: string;
  readonly quote: string;
  /** Exact, as quoted. */
  readonly rate: string;

  private constructor(r: ffi.ExchangeRate) {
    this.base = r.base;
    this.quote = r.quote;
    this.rate = r.rate;
    Object.freeze(this);
  }

  /** `ExchangeRate.of("EUR", "USD", "1.0832")`: 1 EUR = 1.0832 USD. Positive, two currencies. */
  static of(base: string, quote: string, rate: DecimalInput): ExchangeRate {
    const r = { base: code(base), quote: code(quote), rate: text(rate, "rate") };
    // Rounding to 29 digits, the most a decimal has, changes nothing but checks the rate.
    return new ExchangeRate(call(() => ffi.fxRoundRate(r, 29, ffi.RoundingMode.HalfEven)));
  }

  private get wire(): ffi.ExchangeRate {
    return { base: this.base, quote: this.quote, rate: this.rate };
  }

  /**
   * Converts `money` (in either currency of the pair), rounded to the target's minor unit with
   * `mode`, or by `rule` when given.
   */
  convert(money: Money, mode: RoundingModeName = "halfUp", rule?: RoundingRule): Money {
    return Money.from(
      call(() => ffi.fxConvert(wire(money), this.wire, toMode(mode), rule && toRule(rule))),
    );
  }

  /** `1 ÷ rate`, to `digits` significant digits. */
  inverse(digits: number, mode: RoundingModeName = "halfEven"): ExchangeRate {
    return new ExchangeRate(
      call(() => ffi.fxInverse(this.wire, count(digits, "digits"), toMode(mode))),
    );
  }

  /** Rounded to `digits` significant digits. */
  roundSignificant(digits: number, mode: RoundingModeName = "halfEven"): ExchangeRate {
    return new ExchangeRate(
      call(() => ffi.fxRoundRate(this.wire, count(digits, "digits"), toMode(mode))),
    );
  }

  /** `"EUR/USD=1.0832"`. */
  toString(): string {
    return `${this.base}/${this.quote}=${this.rate}`;
  }

  /** @internal */
  static from(r: ffi.ExchangeRate): ExchangeRate {
    return new ExchangeRate(r);
  }
}

/** The cross rate between the currencies two rates don't share, to `digits` significant digits. */
export function crossRate(
  first: ExchangeRate,
  second: ExchangeRate,
  digits = 6,
  mode: RoundingModeName = "halfEven",
): ExchangeRate {
  const w = (r: ExchangeRate): ffi.ExchangeRate => ({ base: r.base, quote: r.quote, rate: r.rate });
  return ExchangeRate.from(
    call(() => ffi.fxCross(w(first), w(second), count(digits, "digits"), toMode(mode))),
  );
}

/**
 * Converts through the currency two rates share, without forming a cross rate. `intermediate`
 * rounds the amount in the shared currency (the EU rule: `{ places: 3, mode: "halfUp" }`);
 * without it the conversion is one exact calculation, rounded once.
 */
export function triangulate(
  money: Money,
  fromRate: ExchangeRate,
  toRate: ExchangeRate,
  options: { intermediate?: RoundingRule; mode?: RoundingModeName } = {},
): Money {
  const w = (r: ExchangeRate): ffi.ExchangeRate => ({ base: r.base, quote: r.quote, rate: r.rate });
  return Money.from(
    call(() =>
      ffi.fxTriangulate(
        wire(money),
        w(fromRate),
        w(toRate),
        options.intermediate && toRule(options.intermediate),
        toMode(options.mode ?? "halfUp"),
      ),
    ),
  );
}

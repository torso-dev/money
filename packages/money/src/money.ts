import {
  type DecimalInput,
  type RoundingModeName,
  type RoundingRule,
  code,
  count,
  decimalFromNumberLossy,
  text,
  toMode,
  toRule,
} from "./decimal";
import { MoneyError, call, typeError } from "./errors";
import * as ffi from "./ffi";

const BRAND = Symbol("@torso/money/Money");

/** `{ amount, currency }`: how a {@link Money} serialises (the amount is always a string). */
export interface MoneyJSON {
  readonly amount: string;
  readonly currency: string;
}

/** Splitting options. */
export interface AllocateOptions {
  /** Parts are whole multiples of this (default: the currency's minor unit; `"0.05"` for cash). */
  readonly unit?: DecimalInput;
}

/**
 * An amount of one currency. Immutable: every method returns a new `Money`. Operations are exact or
 * throw a {@link MoneyError}, and only round if you ask them to.
 *
 * Amounts are decimal strings or bigints. A `number` throws, as do `+money` and `money * 2`; to
 * convert anyway, use {@link Money.fromNumberLossy} and {@link Money.toNumberLossy}.
 *
 * ```ts
 * const bill = Money.of("100.00", "EUR");
 * bill.split(3).map(String); // ["33.34 EUR", "33.33 EUR", "33.33 EUR"]
 * ```
 */
export class Money {
  /** Plain decimal text with at least the currency's minor-unit places: `"12.30"`. */
  readonly amount: string;
  /** The ISO 4217 code: `"EUR"`. */
  readonly currency: string;
  private readonly [BRAND] = true;

  private constructor(v: ffi.MoneyValue) {
    this.amount = v.amount;
    this.currency = v.currency;
    Object.freeze(this);
  }

  /** @internal */
  static from(v: ffi.MoneyValue): Money {
    return new Money(v);
  }

  /** `amount` of `currency`: `Money.of("12.30", "EUR")`, `Money.of(5n, "JPY")`. */
  static of(amount: DecimalInput, currency: string): Money {
    return new Money(call(() => ffi.moneyParse(text(amount), code(currency))));
  }

  /** Whether `value` is a `Money`. */
  static isMoney(value: unknown): value is Money {
    return typeof value === "object" && value !== null && (value as Money)[BRAND] === true;
  }

  /** From `{ amount, currency }` (JSON), validating both. */
  static fromJSON(json: MoneyJSON): Money {
    return Money.of(json.amount, json.currency);
  }

  /** Zero, at the currency's minor-unit scale (`0.00 EUR`). */
  static zero(currency: string): Money {
    return new Money(call(() => ffi.moneyZero(code(currency))));
  }

  /** From integer minor units: `Money.fromMinor(1234n, "EUR")` is 12.34 EUR. */
  static fromMinor(units: bigint, currency: string): Money {
    if (typeof units !== "bigint") {
      throw typeError("minor units must be a bigint");
    }
    // Rust takes the low 64 bits.
    if (BigInt.asIntN(64, units) !== units) {
      throw new MoneyError("overflow", "more minor units than a 64-bit integer holds");
    }
    return new Money(call(() => ffi.moneyFromMinor(units, code(currency))));
  }

  /** From a `number` (see {@link decimalFromNumberLossy}). */
  static fromNumberLossy(value: number, currency: string): Money {
    return Money.of(decimalFromNumberLossy(value), currency);
  }

  /** The sum of amounts in `currency` (zero for none). */
  static sum(currency: string, items: Iterable<Money>): Money {
    return new Money(call(() => ffi.moneySum(code(currency), [...items].map(wire))));
  }

  /** Integer minor units, as a bigint. Throws `precision` unless the amount is a whole number of them. */
  toMinor(): bigint {
    return call(() => ffi.moneyToMinor(this));
  }

  /** The amount as a `number`, for charts and other uses that don't need it to be exact. */
  toNumberLossy(): number {
    return Number(this.amount);
  }

  /** `this + other`, same currency. */
  plus(other: Money): Money {
    return new Money(call(() => ffi.moneyAdd(this, wire(other))));
  }

  /** `this - other`, same currency. */
  minus(other: Money): Money {
    return new Money(call(() => ffi.moneySub(this, wire(other))));
  }

  /** `-this`. */
  negate(): Money {
    return this.times("-1");
  }

  /** `|this|`. */
  abs(): Money {
    return this.isNegative() ? this.negate() : this;
  }

  /** `this × factor`, exactly: `Money.of("0.10", "EUR").times("0.333")` is 0.03330 EUR. */
  times(factor: DecimalInput): Money {
    return new Money(call(() => ffi.moneyMul(this, text(factor, "factor"))));
  }

  /** `this × numerator ÷ denominator`, exact until one rounding by `rule`. */
  mulDiv(numerator: DecimalInput, denominator: DecimalInput, rule: RoundingRule): Money {
    return new Money(
      call(() =>
        ffi.moneyMulDiv(
          this,
          text(numerator, "numerator"),
          text(denominator, "denominator"),
          toRule(rule),
        ),
      ),
    );
  }

  /** `this ÷ divisor`, rounded by `rule` (default: the minor unit, half-even). */
  dividedBy(divisor: DecimalInput, rule?: RoundingRule): Money {
    return this.mulDiv("1", divisor, rule ?? { places: this.minorUnits ?? 0 });
  }

  /** `this ÷ other` as a plain decimal string, to `places`. */
  ratio(other: Money, places = 10, mode: RoundingModeName = "halfEven"): string {
    return call(() => ffi.moneyRatio(this, wire(other), count(places, "places"), toMode(mode)));
  }

  /** Rounded to the currency's minor unit. */
  round(mode: RoundingModeName = "halfEven"): Money {
    return new Money(call(() => ffi.moneyRound(this, toMode(mode))));
  }

  /** Rounded by a rule: `{ places: 3 }` or `{ increment: "0.05", mode: "halfUp" }`. */
  roundTo(rule: RoundingRule): Money {
    return new Money(call(() => ffi.moneyRoundWith(this, toRule(rule))));
  }

  /** -1, 0 or 1. Throws `currency_mismatch` across currencies. */
  compare(other: Money): -1 | 0 | 1 {
    return call(() => ffi.moneyCompare(this, wire(other))) as -1 | 0 | 1;
  }

  /** The same value and currency (`1.5` equals `1.50`). Never throws. */
  equals(other: Money): boolean {
    return this.currency === other.currency && this.compare(other) === 0;
  }

  /** `this < other`. */
  lessThan(other: Money): boolean {
    return this.compare(other) < 0;
  }

  /** `this > other`. */
  greaterThan(other: Money): boolean {
    return this.compare(other) > 0;
  }

  /** Whether the amount is zero. */
  isZero(): boolean {
    return /^-?0*\.?0*$/.test(this.amount);
  }

  /** Whether the amount is below zero. */
  isNegative(): boolean {
    return this.amount.startsWith("-") && !this.isZero();
  }

  /** Whether the amount is a whole number of minor units. */
  isRounded(): boolean {
    return call(() => ffi.moneyIsRounded(this));
  }

  /** The currency's minor-unit places, or `undefined` (XAU, XDR). */
  get minorUnits(): number | undefined {
    return call(() => ffi.currencyInfo(this.currency)).minorUnits;
  }

  /** Splits into `parts` equal parts that add up to `this`. The first ones may be a unit larger. */
  split(parts: number, options: AllocateOptions = {}): Money[] {
    return call(() => ffi.allocateSplit(this, count(parts, "parts"), unit(options))).map(
      Money.from,
    );
  }

  /** Splits by non-negative ratios (`["1", "1", "2"]`), largest remainder, ties to earlier parts. */
  allocate(ratios: readonly DecimalInput[], options: AllocateOptions = {}): Money[] {
    return call(() =>
      ffi.allocateByRatios(
        this,
        ratios.map((r) => text(r, "ratio")),
        unit(options),
      ),
    ).map(Money.from);
  }

  /** Splits by signed weights (line totals including credits); they mustn't sum to zero. */
  allocateByWeights(weights: readonly DecimalInput[], options: AllocateOptions = {}): Money[] {
    return call(() =>
      ffi.allocateByWeights(
        this,
        weights.map((w) => text(w, "weight")),
        unit(options),
      ),
    ).map(Money.from);
  }

  /** `this × part ÷ whole`, rounded to the minor unit: 12 of 31 days of a subscription. */
  prorate(part: DecimalInput, whole: DecimalInput, mode: RoundingModeName = "halfUp"): Money {
    return new Money(
      call(() => ffi.prorate(this, text(part, "part"), text(whole, "whole"), toMode(mode))),
    );
  }

  /** The same number in another currency, unconverted. For FX use {@link ExchangeRate}. */
  withCurrency(currency: string): Money {
    return Money.of(this.amount, currency);
  }

  /** `{ amount, currency }`. */
  toJSON(): MoneyJSON {
    return { amount: this.amount, currency: this.currency };
  }

  /** `"12.30 EUR"`, for logs. It isn't localised: for people, pass `amount` to `Intl.NumberFormat`. */
  toString(): string {
    return `${this.amount} ${this.currency}`;
  }

  /** Throws, so that `+money` and `money * 2` don't silently lose precision. */
  valueOf(): never {
    throw typeError("Money can't be used as a number: use its methods, or toNumberLossy()");
  }

  [Symbol.toPrimitive](hint: string): string {
    if (hint === "string") {
      return this.toString();
    }
    return this.valueOf();
  }
}

/** @internal Plain `{ amount, currency }` for the FFI. */
export function wire(m: Money): ffi.MoneyValue {
  if (!Money.isMoney(m)) {
    throw typeError("expected a Money");
  }
  return { amount: m.amount, currency: m.currency };
}

function unit(o: AllocateOptions): string | undefined {
  return o.unit === undefined ? undefined : text(o.unit, "unit");
}

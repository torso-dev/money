import { type DecimalInput, type RoundingModeName, text, toMode } from "./decimal";
import { call, typeError } from "./errors";
import * as ffi from "./ffi";
import { Money, wire } from "./money";

/** A rate. `percent` is a percentage: `"20"` for 20 %. */
export interface TaxRate {
  readonly id: string;
  readonly percent: DecimalInput;
  /** Charged on the net amount plus the taxes listed before it on a line. */
  readonly compound?: boolean;
}

/** A line: its amount (net or gross, per `prices`) and its rate ids, in order. */
export interface TaxLineInput {
  readonly amount: Money;
  readonly rates: readonly string[];
}

/**
 * How to calculate. `level`: `"line"` rounds each line's tax, `"group"` rounds once per rate over
 * the lines that have it (the EU's VAT per rate, EN 16931), `"total"` once for the document.
 */
export interface TaxPolicy {
  /** Default `"exclusive"`. */
  readonly prices?: "exclusive" | "inclusive";
  /** Default `"line"`. */
  readonly level?: "line" | "group" | "total";
  /** Default `"halfUp"`, which most VAT administrations use. */
  readonly mode?: RoundingModeName;
}

/** A taxed line. */
export interface TaxedLine {
  readonly net: Money;
  readonly taxes: readonly { readonly rate: string; readonly amount: Money }[];
  readonly tax: Money;
  readonly gross: Money;
}

/** The total for one rate: the VAT summary row. */
export interface RateTotal {
  readonly rate: string;
  readonly percent: string;
  /** What the rate was charged on. */
  readonly base: Money;
  readonly tax: Money;
}

/** The result. `net + tax = gross` for every line and the totals; everything adds up. */
export interface TaxResult {
  readonly lines: readonly TaxedLine[];
  readonly rates: readonly RateTotal[];
  readonly net: Money;
  readonly tax: Money;
  readonly gross: Money;
}

const PRICES = { exclusive: ffi.Prices.Exclusive, inclusive: ffi.Prices.Inclusive } as const;
const LEVELS = {
  line: ffi.RoundingLevel.Line,
  group: ffi.RoundingLevel.Group,
  total: ffi.RoundingLevel.Total,
} as const;

const rates = (r: readonly TaxRate[]): ffi.TaxRate[] =>
  r.map((x) => ({ id: x.id, percent: text(x.percent, "percent"), compound: x.compound ?? false }));

/** Calculates tax on `lines` (one currency). */
export function calculateTax(
  lines: readonly TaxLineInput[],
  taxRates: readonly TaxRate[],
  policy: TaxPolicy = {},
): TaxResult {
  const prices = PRICES[policy.prices ?? "exclusive"];
  const level = LEVELS[policy.level ?? "line"];
  if (prices === undefined) {
    throw typeError(`unknown prices ${String(policy.prices)}`);
  }
  if (level === undefined) {
    throw typeError(`unknown level ${String(policy.level)}`);
  }
  const r = call(() =>
    ffi.taxCalculate(
      lines.map((l) => ({ amount: wire(l.amount), rates: [...l.rates] })),
      rates(taxRates),
      { prices, level, mode: toMode(policy.mode ?? "halfUp") },
    ),
  );
  const m = Money.from;
  return Object.freeze({
    lines: Object.freeze(
      r.lines.map((l) =>
        Object.freeze({
          net: m(l.net),
          taxes: Object.freeze(
            l.taxes.map((t) => Object.freeze({ rate: t.rate, amount: m(t.amount) })),
          ),
          tax: m(l.tax),
          gross: m(l.gross),
        }),
      ),
    ),
    rates: Object.freeze(
      r.rates.map((t) =>
        Object.freeze({ rate: t.rate, percent: t.percent, base: m(t.base), tax: m(t.tax) }),
      ),
    ),
    net: m(r.net),
    tax: m(r.tax),
    gross: m(r.gross),
  });
}

/**
 * The net price, in whole minor units, whose tax-exclusive gross is exactly `gross`, or
 * `undefined` when none is (at 20 %, no net price gives 9.99).
 */
export function netForGross(
  gross: Money,
  taxRates: readonly TaxRate[],
  mode: RoundingModeName = "halfUp",
): Money | undefined {
  const r = call(() => ffi.taxNetForGross(wire(gross), rates(taxRates), toMode(mode)));
  return r && Money.from(r);
}

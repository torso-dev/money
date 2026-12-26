import { type RoundingModeName, fromMode, toMode } from "./decimal";
import { call } from "./errors";
import * as ffi from "./ffi";
import { Money, wire } from "./money";

/** A cash rounding rule and its source. */
export interface CashRule {
  readonly currency: string;
  /** ISO 3166 alpha-2, or `undefined` for everywhere the currency is used. */
  readonly region?: string | undefined;
  /** In major units: `"0.05"`. */
  readonly increment: string;
  /** When it took effect, where known. */
  readonly since?: string | undefined;
  /**
   * Whether the law sets it, even if buyer and seller can agree otherwise. If not, it's what shops
   * do.
   */
  readonly mandatory: boolean;
  /** How an exact midpoint rounds. */
  readonly tie: RoundingModeName;
  /** `"cldr"`: checked against CLDR; `"cited"`: from the named authority. */
  readonly verified: "cldr" | "cited";
  /** Totals smaller than this aren't rounded: Finland leaves 1 and 2 cents as they are. */
  readonly exactBelow?: string | undefined;
  /**
   * Whether a total that would round to nothing rounds up to one increment instead: in Slovakia, 1
   * and 2 cents become 5.
   */
  readonly neverZero: boolean;
  readonly source: string;
}

/** A cash-rounded total. */
export interface CashRounded {
  /** What to pay in cash. */
  readonly total: Money;
  /** `total − original`: the "rounding" line on a receipt. */
  readonly adjustment: Money;
  /** The rule for the region, or `undefined` where cash isn't rounded. */
  readonly rule: CashRule | undefined;
}

const rule = (r: ffi.CashRuleInfo): CashRule =>
  Object.freeze({ ...r, tie: fromMode(r.tie), verified: r.verified as CashRule["verified"] });

/** Every cash rounding rule. */
export function cashRules(): CashRule[] {
  return ffi.cashRules().map(rule);
}

/**
 * Rounds `total` for payment in cash in `region` (`"CH"`; euro rounding is per country: `"FI"`,
 * `"NL"`…). `mode` overrides the rule's tie handling.
 */
export function cashRound(
  total: Money,
  options: { region?: string; mode?: RoundingModeName } = {},
): CashRounded {
  const r = call(() =>
    ffi.cashRound(
      wire(total),
      options.region,
      options.mode === undefined ? undefined : toMode(options.mode),
    ),
  );
  return Object.freeze({
    total: Money.from(r.total),
    adjustment: Money.from(r.adjustment),
    rule: r.rule && rule(r.rule),
  });
}

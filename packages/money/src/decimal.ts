import { call, typeError } from "./errors";
import * as ffi from "./ffi";

/**
 * A decimal: text (`"12.30"`, `"-0.5"`, `"1e3"`) or a whole number as a bigint. Not a `number`,
 * which can't hold most decimals exactly: 0.1 is already slightly off.
 */
export type DecimalInput = string | bigint;

/**
 * A rounding mode. `up` and `down` go away from and towards zero; `ceiling` and `floor` go towards
 * positive and negative infinity. The `half` modes round to the nearest, and differ only on a tie.
 */
export type RoundingModeName =
  | "halfEven"
  | "halfUp"
  | "halfDown"
  | "halfCeiling"
  | "halfFloor"
  | "up"
  | "down"
  | "ceiling"
  | "floor";

/** Every rounding mode. */
export const ROUNDING_MODES: readonly RoundingModeName[] = Object.freeze([
  "halfEven",
  "halfUp",
  "halfDown",
  "halfCeiling",
  "halfFloor",
  "up",
  "down",
  "ceiling",
  "floor",
]);

const MODES: Record<RoundingModeName, ffi.RoundingMode> = {
  halfEven: ffi.RoundingMode.HalfEven,
  halfUp: ffi.RoundingMode.HalfUp,
  halfDown: ffi.RoundingMode.HalfDown,
  halfCeiling: ffi.RoundingMode.HalfCeiling,
  halfFloor: ffi.RoundingMode.HalfFloor,
  up: ffi.RoundingMode.Up,
  down: ffi.RoundingMode.Down,
  ceiling: ffi.RoundingMode.Ceiling,
  floor: ffi.RoundingMode.Floor,
};

/** @internal */
export function toMode(mode: RoundingModeName): ffi.RoundingMode {
  const m = MODES[mode];
  if (m === undefined) {
    throw typeError(`unknown rounding mode ${String(mode)}`);
  }
  return m;
}

/** @internal */
export function fromMode(mode: ffi.RoundingMode): RoundingModeName {
  return ROUNDING_MODES[mode] ?? "halfEven";
}

/** @internal A decimal input as text, refusing numbers. */
export function text(value: DecimalInput, what = "amount"): string {
  if (typeof value === "string") {
    return value;
  }
  if (typeof value === "bigint") {
    return value.toString();
  }
  if (typeof value === "number") {
    throw typeError(
      `${what} is a number: pass a decimal string or a bigint (or use a *Lossy method)`,
    );
  }
  throw typeError(`${what} must be a decimal string or a bigint, not ${typeof value}`);
}

/**
 * Where to round: `{ places: 2 }` or `{ increment: "0.05" }`, with an optional `mode`
 * (default `halfEven`).
 */
export type RoundingRule =
  | { places: number; increment?: undefined; mode?: RoundingModeName }
  | { increment: DecimalInput; places?: undefined; mode?: RoundingModeName };

/**
 * @internal A whole number for Rust, which takes the low 32 bits of anything else without complaint:
 * 2 ** 32 + 1 would arrive as 1.
 */
export function count(value: number, what: string): number {
  if (!Number.isInteger(value) || value < 0 || value > 0xffff_ffff) {
    throw typeError(`${what} must be a whole number, not ${String(value)}`);
  }
  return value;
}

/** @internal */
export function toRule(rule: RoundingRule): ffi.RoundingRule {
  return {
    places: rule.places === undefined ? undefined : count(rule.places, "places"),
    increment: rule.increment === undefined ? undefined : text(rule.increment, "increment"),
    mode: toMode(rule.mode ?? "halfEven"),
  };
}

/** @internal An ISO 4217 code, checked to be text. */
export function code(value: string): string {
  if (typeof value !== "string") {
    throw typeError("currency must be an ISO 4217 code");
  }
  return value;
}

/** Validates and normalises a decimal: `"1e3"` → `"1000"`, `"-0"` → `"0"`, `".5"` → `"0.5"`. */
export function normalizeDecimal(value: DecimalInput): string {
  return call(() => ffi.parseDecimal(text(value, "value")));
}

/** Rounds a plain decimal by a rule: `roundDecimal("2.675", { places: 2, mode: "halfUp" })`. */
export function roundDecimal(value: DecimalInput, rule: RoundingRule): string {
  return call(() => ffi.roundDecimal(text(value, "value"), toRule(rule)));
}

/** Rounds a plain decimal to significant digits. */
export function roundSignificant(
  value: DecimalInput,
  digits: number,
  mode: RoundingModeName = "halfEven",
): string {
  return call(() =>
    ffi.roundSignificant(text(value, "value"), count(digits, "digits"), toMode(mode)),
  );
}

/**
 * A `number` as decimal text: the shortest that reads back as the same number (`0.1` → `"0.1"`,
 * but `0.1 + 0.2` → `"0.30000000000000004"`). For amounts you only have as a `number`.
 */
export function decimalFromNumberLossy(value: number): string {
  if (!Number.isFinite(value)) {
    throw typeError(`${value} isn't a finite number`);
  }
  return normalizeDecimal(String(value));
}

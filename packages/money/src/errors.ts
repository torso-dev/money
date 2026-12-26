import * as ffi from "./ffi";

/** The stable error codes. `type` is raised in TypeScript, before Rust, for a wrong argument type. */
export type MoneyErrorCode =
  | "parse"
  | "unknown_currency"
  | "currency_mismatch"
  | "overflow"
  | "precision"
  | "division_by_zero"
  | "no_minor_unit"
  | "invalid_argument"
  | "type";

const CODES: Record<ffi.MoneyError_Tags, MoneyErrorCode> = {
  [ffi.MoneyError_Tags.Parse]: "parse",
  [ffi.MoneyError_Tags.UnknownCurrency]: "unknown_currency",
  [ffi.MoneyError_Tags.CurrencyMismatch]: "currency_mismatch",
  [ffi.MoneyError_Tags.Overflow]: "overflow",
  [ffi.MoneyError_Tags.Precision]: "precision",
  [ffi.MoneyError_Tags.DivisionByZero]: "division_by_zero",
  [ffi.MoneyError_Tags.NoMinorUnit]: "no_minor_unit",
  [ffi.MoneyError_Tags.InvalidArgument]: "invalid_argument",
};

let fixes: Map<string, string> | undefined;

/** What to do about an error code: one stable sentence. */
export function fixFor(code: MoneyErrorCode): string {
  if (code === "type") {
    return "Pass amounts as decimal strings or bigint, never number (or use a *Lossy method).";
  }
  fixes ??= new Map(ffi.errorCodes().map((c) => [c.code, c.fix]));
  return fixes.get(code) ?? "";
}

/** Why a money operation failed. `code` is stable; `message` says what; `fix` says what to do. */
export class MoneyError extends Error {
  override readonly name = "MoneyError";
  readonly code: MoneyErrorCode;
  readonly fix: string;

  constructor(code: MoneyErrorCode, message: string, options?: { cause?: unknown }) {
    super(message, options);
    this.code = code;
    this.fix = fixFor(code);
  }
}

const isFfiError = (e: unknown): e is { tag: ffi.MoneyError_Tags; inner: { message: string } } =>
  typeof e === "object" &&
  e !== null &&
  "tag" in e &&
  Object.prototype.hasOwnProperty.call(CODES, (e as { tag: string }).tag) &&
  typeof (e as { inner?: { message?: unknown } }).inner?.message === "string";

/**
 * Runs a Rust call, turning its error into a {@link MoneyError}. UniFFI's own error classes have
 * the variant's name as their `message`.
 */
export function call<T>(f: () => T): T {
  try {
    return f();
  } catch (e) {
    if (isFfiError(e)) {
      throw new MoneyError(CODES[e.tag], e.inner.message, { cause: e });
    }
    throw e;
  }
}

/** A {@link MoneyError} with code `type`. */
export const typeError = (message: string): MoneyError => new MoneyError("type", message);

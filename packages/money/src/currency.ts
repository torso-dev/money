import { code } from "./decimal";
import { MoneyError, call } from "./errors";
import * as ffi from "./ffi";

/** An ISO 4217 currency. */
export interface Currency {
  /** `"EUR"`. */
  readonly code: string;
  /** `978`; some withdrawn fund codes have none. */
  readonly numeric?: number | undefined;
  /** The English ISO name: `"Euro"`. */
  readonly name: string;
  /** Minor-unit places (2 for EUR, 0 for JPY, 3 for BHD); `undefined` for XAU, XDR, XTS, XXX. */
  readonly minorUnits?: number | undefined;
  /** Whether ISO has withdrawn it. */
  readonly historic: boolean;
  /** When (`YYYY-MM` or `YYYY`). */
  readonly withdrawn?: string | undefined;
  /** ISO 3166 regions where it's legal tender today. */
  readonly regions: readonly string[];
}

const freeze = (c: ffi.CurrencyInfo): Currency =>
  Object.freeze({ ...c, regions: Object.freeze([...c.regions]) });

/** The currency with this code (`"EUR"`) or numeric code (`978`). */
export function currency(id: string | number): Currency {
  if (typeof id !== "number") {
    return freeze(call(() => ffi.currencyInfo(code(id))));
  }
  // Rust takes the low 16 bits.
  if (!Number.isInteger(id) || id < 0 || id > 999) {
    throw new MoneyError("unknown_currency", `unknown currency ${id}`);
  }
  return freeze(call(() => ffi.currencyByNumeric(id)));
}

/** Every current currency, by code; with `{ historic: true }`, withdrawn ones too. */
export function currencies(options: { historic?: boolean } = {}): Currency[] {
  return ffi.currencies(options.historic ?? false).map(freeze);
}

/** The currencies legal tender in a region (ISO 3166 alpha-2) today. */
export function currenciesForRegion(region: string): Currency[] {
  return ffi.currenciesForRegion(region).map(freeze);
}

/** Which pinned data this build carries. */
export interface DataInfo {
  /** The ISO 4217 table's source, a pinned commit. */
  readonly isoSource: string;
  /** The month of the latest ISO change it includes. */
  readonly isoAsOf: string;
  /** The CLDR release for historic minor units and cash rules. */
  readonly cldr: string;
}

/** The pinned data versions. */
export function dataInfo(): DataInfo {
  return Object.freeze(ffi.dataInfo());
}

/** The library version. */
export function version(): string {
  return ffi.version();
}

/**
 * Generates the pinned currency data from the files in `data/`: the ISO 4217 table into
 * `crates/currency-data/src/data.rs`, and the cash rounding rules into
 * this crate's `src/data.rs`. The inputs:
 *
 * - `iso4217.csv`: ISO 4217 Table A.1 (current) and Table A.3 (historic), as published by SIX
 *   Group and combined by github.com/datasets/currency-codes at the commit in `ISO_SOURCE`.
 * - `cldr-currency-data.json`: CLDR's supplemental currencyData (fractions, cash digits and cash
 *   rounding, and which regions use which currency when), from CLDR 49.
 * - `cash-rounding.json`: the cash rounding rules, with sources. Rules marked `cldr-49` are
 *   checked against CLDR here, and the script fails if they disagree.
 *
 *     node crates/money/scripts/datagen.ts            # write both data.rs files
 *     node crates/money/scripts/datagen.ts --check    # fail if either is stale
 *
 * To update: replace data/iso4217.csv with codes-all.csv from a newer commit of
 * datasets/currency-codes and set ISO_SOURCE; for a newer CLDR, regenerate
 * cldr-currency-data.json from cldr-core's supplemental/currencyData.json. Then run this and
 * `cargo test -p torso-currency-data -p torso-money`, and the tests of every other crate
 * that reads the table.
 */
// CLDR JSON names its attributes `_digits`, `_cashRounding`…
// oxlint-disable eslint/no-underscore-dangle
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const ISO_SOURCE = "github.com/datasets/currency-codes@31cfa1380316ecc8a213fd6e17ec46cea49a3991";
/** The latest withdrawal or change the pinned table records: the data's "as of" month. */
const ISO_AS_OF = "2026-01";

const crate = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (f: string): string => readFileSync(join(crate, "data", f), "utf8");

// ---------- CSV ----------

const parseCsv = (text: string): string[][] => {
  const rows: string[][] = [];
  let row: string[] = [];
  let field = "";
  let quoted = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quoted) {
      if (c === '"' && text[i + 1] === '"') {
        field += '"';
        i++;
      } else if (c === '"') {
        quoted = false;
      } else {
        field += c;
      }
    } else if (c === '"') {
      quoted = true;
    } else if (c === ",") {
      row.push(field);
      field = "";
    } else if (c === "\n" || c === "\r") {
      if (c === "\r" && text[i + 1] === "\n") {
        i++;
      }
      row.push(field);
      if (row.some((f) => f !== "")) {
        rows.push(row);
      }
      row = [];
      field = "";
    } else {
      field += c;
    }
  }
  if (field !== "" || row.length) {
    row.push(field);
    rows.push(row);
  }
  return rows;
};

const [header, ...body] = parseCsv(read("iso4217.csv"));
const col = (name: string): number => {
  const i = header.indexOf(name);
  if (i < 0) {
    throw new Error(`iso4217.csv has no ${name} column`);
  }
  return i;
};
const C = {
  entity: col("Entity"),
  name: col("Currency"),
  code: col("AlphabeticCode"),
  numeric: col("NumericCode"),
  minor: col("MinorUnit"),
  withdrawn: col("WithdrawalDate"),
};

interface Cldr {
  cldr: string;
  fractions: Record<
    string,
    { _digits: string; _rounding: string; _cashDigits?: string; _cashRounding?: string }
  >;
  regions: Record<string, Array<{ code: string; from?: string; to?: string; tender?: string }>>;
}
const cldr = JSON.parse(read("cldr-currency-data.json")) as Cldr;

interface Entry {
  code: string;
  numeric: number | null;
  name: string;
  minor: number | null;
  minorSource: "iso" | "cldr";
  withdrawn: string | null;
  regions: string[];
}

const entries = new Map<string, Entry>();
const tidy = (s: string): string => s.replace(/\s+/g, " ").trim();
/** `1990-07 to 1990-09`, `1989-1990`: the last date mentioned. */
const lastDate = (s: string): string => {
  const dates = s.match(/\d{4}(-\d{2})?/g);
  if (!dates) {
    throw new Error(`Unreadable withdrawal date ${s}`);
  }
  return dates.toSorted().at(-1)!;
};

for (const r of body) {
  const code = r[C.code].trim();
  if (!code) {
    continue;
  }
  if (!/^[A-Z]{3}$/.test(code)) {
    throw new Error(`Bad code ${code}`);
  }
  const numeric = r[C.numeric].trim() ? Number(r[C.numeric].trim()) : null;
  const withdrawn = r[C.withdrawn].trim() ? lastDate(r[C.withdrawn].trim()) : null;
  const minorRaw = r[C.minor].trim();
  const prev = entries.get(code);
  const current = withdrawn === null;
  // A current row wins over withdrawn ones; among withdrawn rows the latest withdrawal wins.
  if (prev) {
    if (prev.withdrawn === null && !current) {
      continue;
    }
    if (prev.withdrawn !== null && !current && prev.withdrawn >= withdrawn!) {
      continue;
    }
    if (prev.withdrawn === null && current) {
      // Another entity using the same current currency.
      continue;
    }
  }
  entries.set(code, {
    code,
    numeric,
    name: tidy(r[C.name]),
    minor: minorRaw === "" || minorRaw === "-" ? null : Number(minorRaw),
    minorSource: "iso",
    withdrawn,
    regions: [],
  });
}

// Table A.3 has no minor units: CLDR's fractions fill them in for historic currencies.
for (const e of entries.values()) {
  if (e.withdrawn !== null) {
    const f = cldr.fractions[e.code] ?? cldr.fractions.DEFAULT;
    e.minor = Number(f._digits);
    e.minorSource = "cldr";
  }
}

// Regions currently using each currency as legal tender, from CLDR.
for (const [region, list] of Object.entries(cldr.regions)) {
  if (!/^[A-Z]{2}$/.test(region)) {
    continue;
  }
  for (const c of list) {
    if (c.to || c.tender === "false") {
      continue;
    }
    entries.get(c.code)?.regions.push(region);
  }
}

// ---------- Cash rules ----------

interface Rule {
  currency: string;
  region: string | null;
  increment: string;
  since: string | null;
  mandatory: boolean;
  tie: string;
  verified: "cldr-49" | "cited";
  exactBelow?: string;
  neverZero?: boolean;
  source: string;
}
const rules = (JSON.parse(read("cash-rounding.json")) as { rules: Rule[] }).rules;
const TIES = new Set([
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
const failures: string[] = [];
for (const r of rules) {
  const e = entries.get(r.currency);
  if (!e || e.withdrawn) {
    failures.push(`${r.currency}: not a current currency`);
  }
  if (!TIES.has(r.tie)) {
    failures.push(`${r.currency}: unknown tie ${r.tie}`);
  }
  for (const amount of [r.increment, r.exactBelow ?? "0"]) {
    if (!/^\d+(\.\d+)?$/.test(amount)) {
      failures.push(`${r.currency}: bad amount ${amount}`);
    }
  }
  if (r.region && !e?.regions.includes(r.region)) {
    failures.push(`${r.currency}/${r.region}: CLDR doesn't list ${r.region} using ${r.currency}`);
  }
  if (r.verified === "cldr-49") {
    if (cldr.cldr !== "49.0.0") {
      failures.push(`cldr-currency-data.json is CLDR ${cldr.cldr}`);
    }
    const f = cldr.fractions[r.currency];
    if (!f) {
      failures.push(`${r.currency}: CLDR has no fractions entry`);
      continue;
    }
    const digits = Number(f._cashDigits ?? f._digits);
    const step = Number(f._cashRounding ?? f._rounding) || 1;
    // CLDR's cash increment: `step` units of 10^-digits.
    const scaled = step * 10 ** (8 - digits);
    const [int, frac = ""] = r.increment.split(".");
    const mine = Number(int + frac.padEnd(8, "0"));
    if (scaled !== mine) {
      failures.push(
        `${r.currency}: increment ${r.increment} disagrees with CLDR (${step}e-${digits})`,
      );
    }
  }
}
// Every CLDR cash rule must be in the table.
for (const [code, f] of Object.entries(cldr.fractions)) {
  if (code === "DEFAULT" || (!f._cashDigits && !f._cashRounding)) {
    continue;
  }
  const e = entries.get(code);
  if (!e || e.withdrawn) {
    continue;
  }
  if (!rules.some((r) => r.currency === code && r.region === null)) {
    failures.push(`${code}: CLDR has a cash rule that cash-rounding.json lacks`);
  }
}
if (failures.length) {
  throw new Error(`Cash rounding data:\n  ${failures.join("\n  ")}`);
}

// ---------- Rust ----------

const str = (s: string): string => JSON.stringify(s);
const opt = (v: string | number | null, f: (x: never) => string = String): string =>
  v === null ? "None" : `Some(${f(v as never)})`;
const sorted = [...entries.values()].toSorted((a, b) => (a.code < b.code ? -1 : 1));
const numericIndex = sorted
  .map((e, i) => ({ e, i }))
  .filter(({ e }) => e.numeric !== null)
  // Current first, so a reused numeric code (532: XCG, then ANG) finds today's currency.
  .toSorted(
    (a, b) => a.e.numeric! - b.e.numeric! || Number(!!a.e.withdrawn) - Number(!!b.e.withdrawn),
  )
  .map(({ e, i }) => `(${e.numeric}, ${i})`);

const tie = (t: string): string => t[0].toUpperCase() + t.slice(1);
const decimal = (s: string): string => {
  const [int, frac = ""] = s.split(".");
  return `Decimal::from_parts(${Number(int + frac)}, 0, 0, false, ${frac.length})`;
};

const generated = `// @generated by crates/money/scripts/datagen.ts from crates/money/data. Do not edit.
//
// ISO 4217: ${ISO_SOURCE} (as of ${ISO_AS_OF}).
// CLDR: ${cldr.cldr} supplemental currencyData.
`;

const table = `${generated}
use crate::CurrencyInfo;

/// Where the ISO 4217 data came from.
pub const ISO_4217_SOURCE: &str = ${str(ISO_SOURCE)};
/// The month of the latest change the pinned ISO 4217 table includes.
pub const ISO_4217_AS_OF: &str = ${str(ISO_AS_OF)};
/// The CLDR release the minor units of historic currencies, the regions and Torso Money's cash
/// rules come from.
pub const CLDR_VERSION: &str = ${str(cldr.cldr)};

/// Every currency, current and historic, sorted by code.
pub static CURRENCIES: [CurrencyInfo; ${sorted.length}] = [
${sorted
  .map(
    (e) =>
      `    CurrencyInfo { code: ${str(e.code)}, numeric: ${opt(e.numeric)}, name: ${str(e.name)}, minor_units: ${opt(e.minor)}, minor_units_from_cldr: ${e.minorSource === "cldr"}, withdrawn: ${opt(e.withdrawn, str)}, regions: &[${e.regions
        .toSorted()
        .map(str)
        .join(", ")}] },`,
  )
  .join("\n")}
];

/// (numeric code, index into [\`CURRENCIES\`]), by numeric code, current before historic.
pub static BY_NUMERIC: [(u16, u16); ${numericIndex.length}] = [
    ${numericIndex.join(", ")}
];
`;

const cash = `${generated}
use rust_decimal::Decimal;

use crate::cash::{CashRule, Verified};
use crate::rounding::RoundingMode;

pub use torso_currency_data::{CLDR_VERSION, ISO_4217_AS_OF, ISO_4217_SOURCE};

/// Cash rounding rules, region-specific rules after the currency-wide one.
pub(crate) static CASH_RULES: [CashRule; ${rules.length}] = [
${rules
  .map(
    (r) =>
      `    CashRule { currency: ${str(r.currency)}, region: ${opt(r.region, str)}, increment: ${decimal(r.increment)}, since: ${opt(r.since, str)}, mandatory: ${r.mandatory}, tie: RoundingMode::${tie(r.tie)}, verified: Verified::${r.verified === "cldr-49" ? "Cldr" : "Cited"}, exact_below: ${opt(r.exactBelow ?? null, decimal)}, never_zero: ${r.neverZero ?? false}, source: ${str(r.source)} },`,
  )
  .join("\n")}
];
`;

const outputs: Array<[string, string]> = [
  [join(crate, "..", "currency-data", "src", "data.rs"), table],
  [join(crate, "src", "data.rs"), cash],
];
if (process.argv.includes("--check")) {
  const stale = outputs.filter(([path, text]) => readFileSync(path, "utf8") !== text);
  for (const [path] of stale) {
    process.stderr.write(
      `${relative(join(crate, "..", ".."), path)} is stale: run node crates/money/scripts/datagen.ts\n`,
    );
  }
  if (stale.length > 0) {
    process.exit(1);
  }
} else {
  for (const [path, text] of outputs) {
    writeFileSync(path, text);
  }
  process.stdout.write(`Wrote ${sorted.length} currencies and ${rules.length} cash rules\n`);
}

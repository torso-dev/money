import { describe, expect, it } from "vitest";

import {
  ExchangeRate,
  Money,
  MoneyError,
  ROUNDING_MODES,
  calculateTax,
  cashRound,
  cashRules,
  crossRate,
  currencies,
  currency,
  dataInfo,
  decimalFromNumberLossy,
  netForGross,
  normalizeDecimal,
  roundDecimal,
  roundSignificant,
  triangulate,
} from "../src/index";

const eur = (a: string) => Money.of(a, "EUR");

const code = (f: () => unknown): string => {
  try {
    f();
  } catch (e) {
    expect(e).toBeInstanceOf(MoneyError);
    return (e as MoneyError).code;
  }
  throw new Error("did not throw");
};

describe("Money", () => {
  it("is exact where floats aren't", () => {
    expect(eur("0.1").plus(eur("0.2")).amount).toBe("0.30");
    expect(0.1 + 0.2).not.toBe(0.3);
    expect(eur("10.00").dividedBy("3").amount).toBe("3.33");
    expect(eur("0.10").times("0.333").amount).toBe("0.03330");
    expect(Money.of(5n, "JPY").toString()).toBe("5 JPY");
  });

  it("is immutable", () => {
    const a = eur("1.00");
    expect(Object.isFrozen(a)).toBe(true);
    expect(() => {
      (a as { amount: string }).amount = "2";
    }).toThrow(TypeError);
    a.plus(eur("1"));
    expect(a.amount).toBe("1.00");
  });

  it("refuses numbers unless lossy", () => {
    expect(code(() => Money.of(1.5 as unknown as string, "EUR"))).toBe("type");
    expect(code(() => eur("1").times(2 as unknown as string))).toBe("type");
    expect(() => +eur("1")).toThrow(MoneyError);
    expect(`${eur("1")}`).toBe("1.00 EUR");
    expect(Money.fromNumberLossy(0.1 + 0.2, "EUR").amount).toBe("0.30000000000000004");
    expect(eur("12.34").toNumberLossy()).toBe(12.34);
    expect(decimalFromNumberLossy(1e21)).toBe("1000000000000000000000");
  });

  it("converts minor units as bigint", () => {
    expect(eur("12.34").toMinor()).toBe(1234n);
    expect(Money.fromMinor(-7n, "KWD").amount).toBe("-0.007");
    expect(Money.fromMinor(9007199254740993n, "EUR").amount).toBe("90071992547409.93");
    expect(code(() => eur("1.005").toMinor())).toBe("precision");
  });

  it("errors carry a code, a message and a fix", () => {
    const err = (() => {
      try {
        eur("1").plus(Money.of("1", "USD"));
      } catch (e) {
        return e as MoneyError;
      }
    })()!;
    expect(err.code).toBe("currency_mismatch");
    expect(err.message).toMatch(/EUR and USD/);
    expect(err.fix).toMatch(/Convert/);
    expect(code(() => Money.of("1,5", "EUR"))).toBe("parse");
    expect(code(() => Money.of("1", "ZZZ"))).toBe("unknown_currency");
    expect(code(() => eur("1").dividedBy("0"))).toBe("division_by_zero");
    expect(code(() => Money.of("1", "XAU").round())).toBe("no_minor_unit");
  });

  it("rounds", () => {
    expect(Money.of("2.665", "USD").round().amount).toBe("2.66");
    expect(Money.of("2.665", "USD").round("halfUp").amount).toBe("2.67");
    expect(Money.of("1.024", "CHF").roundTo({ increment: "0.05" }).amount).toBe("1.00");
    expect(roundDecimal("-2.5", { places: 0, mode: "halfCeiling" })).toBe("-2");
    expect(roundSignificant("12345", 2)).toBe("12000");
    expect(normalizeDecimal("1e3")).toBe("1000");
    expect(ROUNDING_MODES).toHaveLength(9);
  });

  it("compares and serialises", () => {
    expect(eur("1.5").equals(eur("1.50"))).toBe(true);
    expect(eur("1").equals(Money.of("1", "USD"))).toBe(false);
    expect(eur("1").lessThan(eur("2"))).toBe(true);
    expect(eur("-0.00").isZero()).toBe(true);
    expect(eur("-0.01").isNegative()).toBe(true);
    expect(JSON.stringify(eur("12.3"))).toBe('{"amount":"12.30","currency":"EUR"}');
    expect(Money.fromJSON({ amount: "1", currency: "GBP" }).amount).toBe("1.00");
    expect(Money.sum("EUR", [eur("1"), eur("2.5")]).amount).toBe("3.50");
  });
});

describe("allocation", () => {
  it("never loses or invents a cent", () => {
    expect(
      eur("100.00")
        .split(3)
        .map((m) => m.amount),
    ).toEqual(["33.34", "33.33", "33.33"]);
    expect(
      eur("-100.00")
        .split(3)
        .map((m) => m.amount),
    ).toEqual(["-33.34", "-33.33", "-33.33"]);
    expect(
      Money.of("1000", "JPY")
        .allocate(["1", "2", "3"])
        .map((m) => m.amount),
    ).toEqual(["167", "333", "500"]);
    expect(
      Money.of("10.00", "CHF")
        .split(3, { unit: "0.05" })
        .map((m) => m.amount),
    ).toEqual(["3.35", "3.35", "3.30"]);
    expect(
      eur("-10.00")
        .allocateByWeights(["150", "-50"])
        .map((m) => m.amount),
    ).toEqual(["-15.00", "5.00"]);
    expect(eur("31.00").prorate("12", "31").amount).toBe("12.00");
    for (let n = 1; n < 30; n++) {
      expect(Money.sum("EUR", eur("123.45").split(n)).amount).toBe("123.45");
    }
  });
});

describe("numbers too big for Rust", () => {
  it("throws instead of keeping the low bits", () => {
    const bill = eur("100.00");
    for (const f of [
      () => Money.fromMinor(2n ** 70n, "EUR"),
      () => bill.split(2 ** 32 + 1),
      () => bill.roundTo({ places: 2 ** 32 + 2 }),
      () => bill.ratio(bill, 1.5),
      () => roundSignificant("123", 2 ** 32 + 1),
      () => ExchangeRate.of("EUR", "USD", "1.0832").inverse(-1),
      () => currency(65_536 + 978),
    ]) {
      expect(f).toThrow(MoneyError);
    }
    expect(Money.fromMinor(-(2n ** 63n), "EUR").amount).toBe("-92233720368547758.08");
  });

  it("keeps every digit of a rate", () => {
    const rate = "1.2345678901234567890123456785";
    expect(ExchangeRate.of("EUR", "USD", rate).rate).toBe(rate);
  });
});

describe("cash rounding", () => {
  it("rounds per currency and country", () => {
    const ch = cashRound(Money.of("17.97", "CHF"), { region: "CH" });
    expect(ch.total.amount).toBe("17.95");
    expect(ch.adjustment.amount).toBe("-0.02");
    expect(ch.rule?.verified).toBe("cldr");
    expect(cashRound(Money.of("2.05", "NZD"), { region: "NZ" }).total.amount).toBe("2.00");
    expect(cashRound(eur("1.03"), { region: "FI" }).total.amount).toBe("1.05");
    expect(cashRound(eur("0.02"), { region: "FI" }).total.amount).toBe("0.02");
    expect(cashRound(eur("0.02"), { region: "SK" }).total.amount).toBe("0.05");
    expect(cashRound(eur("1.03"), { region: "DE" }).rule).toBeUndefined();
    expect(cashRules().every((r) => r.source.length > 0)).toBe(true);
  });
});

describe("tax", () => {
  const lines = ["0.33", "0.33", "0.33"].map((a) => ({ amount: eur(a), rates: ["de"] }));
  const rates = [{ id: "de", percent: "19" }];

  it("rounds per line, per group or per total", () => {
    expect(calculateTax(lines, rates).gross.amount).toBe("1.17");
    expect(calculateTax(lines, rates, { level: "group" }).gross.amount).toBe("1.18");
    const inc = calculateTax(
      [{ amount: eur("9.99"), rates: ["at"] }],
      [{ id: "at", percent: "20" }],
      {
        prices: "inclusive",
      },
    );
    expect([inc.net.amount, inc.tax.amount]).toEqual(["8.32", "1.67"]);
  });

  it("compounds", () => {
    const r = calculateTax(
      [{ amount: Money.of("100.00", "CAD"), rates: ["gst", "qst"] }],
      [
        { id: "gst", percent: "5" },
        { id: "qst", percent: "9.5", compound: true },
      ],
    );
    expect(r.rates.map((t) => t.tax.amount)).toEqual(["5.00", "9.98"]);
    expect(r.gross.amount).toBe("114.98");
  });

  it("reverses", () => {
    const uk = [{ id: "uk", percent: "20" }];
    expect(netForGross(Money.of("10.00", "GBP"), uk)?.amount).toBe("8.33");
    expect(netForGross(Money.of("9.99", "GBP"), uk)).toBeUndefined();
  });
});

describe("fx", () => {
  const eurusd = ExchangeRate.of("EUR", "USD", "1.0832");

  it("converts both ways", () => {
    expect(eurusd.convert(eur("100")).toString()).toBe("108.32 USD");
    expect(eurusd.convert(Money.of("108.32", "USD")).toString()).toBe("100.00 EUR");
    expect(eurusd.inverse(6).rate).toBe("0.923191");
    expect(String(eurusd)).toBe("EUR/USD=1.0832");
    expect(code(() => ExchangeRate.of("EUR", "USD", "0"))).toBe("invalid_argument");
    expect(code(() => ExchangeRate.of("EUR", "USD", 1.08 as unknown as string))).toBe("type");
  });

  it("crosses and triangulates", () => {
    const eurgbp = ExchangeRate.of("EUR", "GBP", "0.8571");
    expect(crossRate(eurusd, eurgbp).toString()).toBe("USD/GBP=0.791267");
    const dem = ExchangeRate.of("EUR", "DEM", "1.95583");
    const frf = ExchangeRate.of("EUR", "FRF", "6.55957");
    const money = Money.of("100.00", "DEM");
    expect(
      triangulate(money, dem, frf, { intermediate: { places: 3, mode: "halfUp" } }).amount,
    ).toBe("335.38");
    expect(triangulate(money, dem, frf).amount).toBe("335.39");
  });
});

describe("currencies", () => {
  it("has the pinned ISO 4217 table", () => {
    expect(currency("EUR")).toMatchObject({ numeric: 978, minorUnits: 2, historic: false });
    expect(currency(532).code).toBe("XCG");
    expect(currency("DEM").historic).toBe(true);
    expect(currencies().length).toBeLessThan(currencies({ historic: true }).length);
    expect(dataInfo().cldr).toBe("49.0.0");
  });
});

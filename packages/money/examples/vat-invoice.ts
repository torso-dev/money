/** VAT on the same invoice, rounded once per rate (EN 16931) and once per line. */
import { Money, calculateTax } from "../src/index";

export function vatInvoice() {
  const rates = [
    { id: "de-std", percent: "19" },
    { id: "de-red", percent: "7" },
  ];
  const lines = [
    { amount: Money.of("10.00", "EUR"), rates: ["de-std"] },
    ...Array.from({ length: 3 }, () => ({ amount: Money.of("0.25", "EUR"), rates: ["de-red"] })),
  ];
  const perRate = calculateTax(lines, rates, { level: "group" });
  const perLine = calculateTax(lines, rates, { level: "line" });
  return {
    perRate: perRate.rates.map(
      (r) => `${r.rate} ${r.percent} % on ${r.base.amount}: ${r.tax.amount}`,
    ),
    grossPerRate: perRate.gross.amount,
    grossPerLine: perLine.gross.amount,
  };
}

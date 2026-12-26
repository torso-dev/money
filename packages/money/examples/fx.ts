/** Convert with a rate, and between two old currencies through the euro by the EU's rule. */
import { ExchangeRate, Money, triangulate } from "../src/index";

export function fx() {
  const eurusd = ExchangeRate.of("EUR", "USD", "1.0832");
  const dem = ExchangeRate.of("EUR", "DEM", "1.95583");
  const frf = ExchangeRate.of("EUR", "FRF", "6.55957");
  const marks = Money.of("100.00", "DEM");
  return {
    usd: eurusd.convert(Money.of("100.00", "EUR")).toString(),
    francs: triangulate(marks, dem, frf, {
      intermediate: { places: 3, mode: "halfUp" },
    }).toString(),
  };
}

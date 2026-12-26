/** Split a bill three ways and pay each share in Swiss cash. Run by test/examples.test.ts. */
import { Money, cashRound } from "../src/index";

export function splitBill() {
  const bill = Money.of("100.00", "CHF");
  return bill.split(3).map((share) => {
    const cash = cashRound(share, { region: "CH" });
    return { share: share.amount, cash: cash.total.amount, rounding: cash.adjustment.amount };
  });
}

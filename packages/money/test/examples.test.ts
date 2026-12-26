import { expect, it } from "vitest";

import { fx } from "../examples/fx";
import { splitBill } from "../examples/split-bill";
import { vatInvoice } from "../examples/vat-invoice";

it("splits a bill", () => {
  expect(splitBill()).toEqual([
    { share: "33.34", cash: "33.35", rounding: "0.01" },
    { share: "33.33", cash: "33.35", rounding: "0.02" },
    { share: "33.33", cash: "33.35", rounding: "0.02" },
  ]);
});

it("rounds VAT per rate and per line", () => {
  expect(vatInvoice()).toEqual({
    perRate: ["de-std 19 % on 10.00: 1.90", "de-red 7 % on 0.75: 0.05"],
    grossPerRate: "12.70",
    grossPerLine: "12.71",
  });
});

it("converts", () => {
  expect(fx()).toEqual({ usd: "108.32 USD", francs: "335.38 FRF" });
});

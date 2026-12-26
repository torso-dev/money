// Resolved through `package.json`'s `exports`, as it is for users.
import { Money, MoneyError } from "@torso/money";

const code = (f: () => unknown): string => {
  try {
    f();
    return "no error";
  } catch (e) {
    return e instanceof MoneyError ? e.code : `not ours: ${String(e)}`;
  }
};

export default {
  fetch: () =>
    Response.json({
      split: Money.of("100.00", "EUR").split(3).map(String),
      // Big enough to grow the WebAssembly memory.
      many: Money.of("100000.00", "EUR").split(100_000).length,
      error: code(() => Money.of("1,000", "EUR")),
    }),
};

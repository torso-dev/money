/**
 * The built package in Cloudflare's own runtime (workerd), bundled by wrangler. Reads `dist`, so
 * run after `build`.
 */
import { fileURLToPath } from "node:url";

import { expect, it } from "vitest";
import { unstable_startWorker } from "wrangler";

it("runs in a Cloudflare Worker", { timeout: 60_000 }, async () => {
  const worker = await unstable_startWorker({
    config: fileURLToPath(new URL("workers/wrangler.jsonc", import.meta.url)),
    dev: { server: { port: 0 }, inspector: false, logLevel: "error", persist: false, watch: false },
  });
  try {
    const response = await worker.fetch("http://example.com/");
    expect(await response.json()).toEqual({
      split: ["33.34 EUR", "33.33 EUR", "33.33 EUR"],
      many: 100_000,
      error: "parse",
    });
  } finally {
    await worker.dispose();
  }
});

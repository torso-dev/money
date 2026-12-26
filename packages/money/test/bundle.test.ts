/**
 * A production build must keep the modules that `package.json`'s `sideEffects` lists: `ffi.ts`, which
 * opens the WebAssembly, and the error codes. Vite 8 (Rolldown) drops modules it thinks have no
 * side effects. Reads `dist`, so run after `build`.
 */
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { build } from "vite";
import { afterAll, describe, expect, it } from "vitest";

const entry = fileURLToPath(new URL("../dist/index.js", import.meta.url));
const root = mkdtempSync(join(tmpdir(), "money-bundle-"));

afterAll(() => rmSync(root, { recursive: true, force: true }));

describe("a production Vite build of an app importing one class", () => {
  it("keeps the wasm init, the allocation patch and the error codes", async () => {
    writeFileSync(join(root, "index.html"), '<script type="module" src="./main.js"></script>');
    writeFileSync(
      join(root, "main.js"),
      'import { Money } from "@torso/money";\ndocument.title = Money.of("0.1", "EUR").plus(Money.of("0.2", "EUR")).amount;\n',
    );
    await build({
      root,
      logLevel: "error",
      resolve: { alias: { "@torso/money": entry } },
      build: { target: "es2022", outDir: join(root, "dist") },
    });
    const assets = join(root, "dist", "assets");
    const files = readdirSync(assets);
    const js = files
      .filter((f) => f.endsWith(".js"))
      .map((f) => readFileSync(join(assets, f), "utf8"))
      .join("\n");
    // ffi.ts: the buffer-allocation patch (property name survives minification).
    expect(js).toContain("rustbuffer_alloc");
    // errors.ts: the stable codes MoneyError carries.
    expect(js).toContain("currency_mismatch");
    // The module itself is emitted.
    expect(files.some((f) => f.endsWith(".wasm"))).toBe(true);
  }, 120_000);
});

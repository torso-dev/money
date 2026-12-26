import { fileURLToPath } from "node:url";

import { defineConfig, type UserConfig } from "tsdown";

const shared: UserConfig = {
  format: "esm",
  platform: "neutral",
  // ES2022 for top-level await, which opens the WebAssembly module before the API is used.
  target: "es2022",
  sourcemap: true,
};

// `ffi.native.ts` and the JSI bindings aren't built: React Native reads `src` (Metro resolves
// `./ffi` to `ffi.native.ts`).
export default defineConfig([
  // The web and Node.
  {
    ...shared,
    entry: ["src/index.ts"],
    external: [/^@ubjs\//, /^@torso\//],
    unbundle: true,
    dts: true,
    // `ffi.js` opens `./generated/wasm/torso_money_ffi.wasm` relative to itself.
    copy: [{ from: "src/generated/wasm/torso_money_ffi.wasm", to: "dist/generated/wasm" }],
  },
  // Cloudflare Workers: one file, with `ffi.workerd.ts` as `./ffi`. It imports the same `.wasm`.
  {
    ...shared,
    entry: { "index.workerd": "src/index.ts" },
    external: [/^@ubjs\//, /\.wasm$/],
    dts: false,
    // The build above has just written to `dist`.
    clean: false,
    plugins: [
      {
        name: "ffi-workerd",
        resolveId: (id) =>
          id === "./ffi" ? fileURLToPath(new URL("src/ffi.workerd.ts", import.meta.url)) : null,
      },
    ],
  },
]);

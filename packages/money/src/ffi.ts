/**
 * The Rust library on the web and Node: the WebAssembly build, opened once.
 *
 * React Native resolves `./ffi` to `ffi.native.ts` instead (the JSI build), and Cloudflare Workers
 * gets `ffi.workerd.ts`. All export the same generated API, so everything else in the package is
 * written once.
 *
 * Top-level await: by the time any module that imports this one runs, the module is open, so the
 * whole API can be synchronous. Bundlers that target ES2022 or later (Vite, esbuild, webpack 5,
 * Rollup) and Node's ES modules support it. The `.wasm` URL is written the way bundlers recognise
 * and rewrite when they copy the file.
 */
import { uniffiInitAsync } from "./generated/wasm/index";
import { lowerOntoJsHeap } from "./lower";

export * from "./generated/wasm/torso_money";

await uniffiInitAsync(new URL("./generated/wasm/torso_money_ffi.wasm", import.meta.url));
lowerOntoJsHeap();

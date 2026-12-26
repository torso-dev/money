/**
 * `./ffi` on Cloudflare Workers (the `workerd` export condition; see `tsdown.config.ts`).
 *
 * A Worker can't fetch a file that sits beside its code, so it imports the `.wasm`: Cloudflare
 * compiles it when the Worker is deployed, and the import is a `WebAssembly.Module`.
 *
 * It can't compile WebAssembly either while handling a request, or at all before the 2025-06-01
 * compatibility date. `@ubjs/wasm`'s own `open` does, for the function that logs a Rust panic's
 * message, so this makes the instance itself and hides the export that asks for that. A panic
 * still throws; only its message isn't logged. Money passes no callbacks to Rust, which would
 * need the same.
 */
import { UniffiNativeModule } from "@ubjs/wasm";

import torsoMoney from "./generated/wasm/torso_money";
import { PLAYER_DEFINITIONS, setNativeModule } from "./generated/wasm/torso_money-ffi";
import wasm from "./generated/wasm/torso_money_ffi.wasm";
import { lowerOntoJsHeap } from "./lower";

export * from "./generated/wasm/torso_money";

// `src` has no platform types (see `tsconfig.json`).
const { WebAssembly: Wasm } = globalThis as unknown as {
  WebAssembly: { Instance: new (module: unknown) => { exports: Record<string, unknown> } };
};
// Private in its types, because `open` is the usual way in. The version is pinned.
const Player = UniffiNativeModule as unknown as new (instance: {
  exports: Record<string, unknown>;
}) => UniffiNativeModule;

const { __ubrn_set_panic_log: _, ...exports } = new Wasm.Instance(wasm).exports;
setNativeModule(new Player({ exports }).registerSync(PLAYER_DEFINITIONS));
torsoMoney.initialize();
lowerOntoJsHeap();

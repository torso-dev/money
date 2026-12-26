import nativeModule from "./generated/wasm/torso_money-ffi";

/**
 * The runtime lowers each argument into a view over wasm memory, but copies string arguments in
 * as the call is dispatched. When that copy grows memory, every view lowered before it detaches,
 * reads as empty, and Rust receives an empty buffer (`not enough bytes remaining`). This happens
 * with a large response followed by any record, list or enum argument. Lowering onto the JS heap
 * instead makes the runtime copy each argument into fresh memory at dispatch, which is safe
 * whatever grows: one extra copy per argument. Its `rustbuffer_free` already ignores JS-heap views.
 */
export function lowerOntoJsHeap(): void {
  nativeModule().rustbuffer_alloc = (n: number) => new Uint8Array(n);
}

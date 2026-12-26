/** What a Worker gets from importing a `.wasm`: a `WebAssembly.Module`. */
declare module "*.wasm" {
  const module: unknown;
  export default module;
}

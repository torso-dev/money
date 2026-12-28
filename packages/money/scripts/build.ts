/**
 * Builds the Rust library and regenerates the TypeScript bindings for both hosts:
 *
 * - wasm2: `cargo build --target wasm32-unknown-unknown --release`, then the bindings and the
 *   `.wasm` into `src/generated/wasm`.
 * - jsi2: the bindings for React Native into `src/generated/jsi`, read from a host build of the
 *   same crate. The phone binaries themselves (`ubrn build jsi2 android|ios`) need the Android
 *   NDK or Xcode; see the README.
 *
 * The generated TypeScript is committed so the package typechecks without Rust; CI rebuilds it
 * and fails if it differs (`git diff --exit-code src/generated`). `pnpm build` runs this, then
 * tsdown.
 *
 *     node scripts/build.ts
 */
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const pkg = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const root = resolve(pkg, "../..");
const cargoTargetDir = process.env["CARGO_TARGET_DIR"] ?? join(root, "target");
const run = (cmd: string, args: string[], cwd = pkg): void => {
  process.stdout.write(`$ ${cmd} ${args.join(" ")}\n`);
  execFileSync(cmd, args, { cwd, stdio: "inherit", env: { ...process.env, RUST_BACKTRACE: "0" } });
};

const ubrn = join(pkg, "node_modules", ".bin", "ubrn");
if (!existsSync(ubrn)) {
  throw new Error("uniffi-bindgen-react-native isn't installed: run pnpm install");
}

run(ubrn, ["build", "wasm2", "--config", "ubrn.config.yaml", "--release"]);
run("cargo", ["build", "-p", "torso-money-ffi"], root);
const lib = readdirSync(join(cargoTargetDir, "debug")).find((f) =>
  /^libtorso_money_ffi\.(so|dylib|dll)$/.test(f),
);
if (!lib) {
  throw new Error("No host build of torso-money-ffi in target/debug");
}
// `all` also rewrites the podspec, the Android library and src/ffi.native.ts (the entrypoint in
// ubrn.config.yaml); they come out the same each time.
run(ubrn, [
  "generate",
  "jsi2",
  "all",
  "--config",
  "ubrn.config.yaml",
  join(cargoTargetDir, "debug", lib),
]);

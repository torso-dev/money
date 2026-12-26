# Contributing

Issues and pull requests are welcome.

Each release arrives here as a single commit, so a pull request is reviewed as usual but not merged
directly: once it's accepted, we add it to the next release and close the pull request with a
comment. "Closed" doesn't mean rejected.

## Layout

| Path                | What                                                  |
| ------------------- | ----------------------------------------------------- |
| `crates/money`      | The maths, in Rust                                    |
| `crates/money/data` | The currency table and cash rounding rules            |
| `crates/money/fuzz` | Fuzzing the parser and the arithmetic: see its README |
| `crates/money-ffi`  | What the Rust exposes to JavaScript                   |
| `crates/money-cli`  | The `torso-money` command line                        |
| `packages/money`    | The npm package                                       |
| `docs`              | The guides and the design                             |

## Checking a change

You need Rust, Node.js 24 or later, pnpm, and `wasm-bindgen` 0.2.130
(`cargo install wasm-bindgen-cli@0.2.130 --locked`).

```sh
cargo test                            # the Rust
pnpm install
pnpm build                            # the WebAssembly, the bindings and the npm package
pnpm --filter @torso/money test
pnpm --filter @torso/money typecheck
pnpm --filter @torso/money lint
pnpm --filter @torso/money fmt
cargo fmt && cargo clippy --all-targets
```

To fix or add a cash rounding rule, edit `crates/money/data/cash-rounding.json` and link to the law or
the central bank's page in your pull request. Then run:

```sh
node crates/money/scripts/datagen.ts
UPDATE_DOCS_DATA=1 cargo test -p torso-money --test docs_data
```

By contributing, you agree to license your work under the [MIT licence](LICENSE).

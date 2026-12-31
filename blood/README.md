# blood/shared

On Apple Silicon macOS with Xcode command line tools, use the repository's Nix shell and run `bun run shared`. The first build downloads Blood 0.0.22 into the ignored target directory and checks its SHA-256. The UI dependency is pinned in `desktop/package.lock` for historical releases.

- `bun run shared` compiles `blood/shared` to `target/shared.wasm` and its JavaScript runtime in `blood/runtime.generated.js`.
- `bun run shared:test` runs the shared tests. `cargo test --locked` covers the Rust worker and protocol.

## Mobile and Chrome

Run `bun run shared` in the Nix shell to regenerate [runtime.generated.js](runtime.generated.js) after changing `blood/shared`. The Chrome extension imports the generated runtime directly; the Android app loads the same WebAssembly module through its Kotlin Nitro modules.

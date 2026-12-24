# Gotham in Blood

On Apple Silicon macOS with Xcode command line tools, use the repository’s Nix shell and run `bun run blood`. The first build downloads Blood 0.0.22 into the ignored target directory and checks its SHA-256. The UI dependency is pinned in [desktop/package.lock](desktop/package.lock). Builds use Apple Clang for the Metal host.

- `bun run blood:build` creates an ad-hoc signed `target/release/Gotham Blood.app` without launching it.
- `bun run blood:test` runs the Blood tests. `cargo test --locked` covers the Rust worker and protocol.
- `GOTHAM_DATA="$(mktemp -d)" bun run blood` opens an isolated database. Local sync can still read sources in your home directory.

The app uses the same workspace as Gotham by default. Changes to tasks, commitments, decisions, entities and briefs are real. Refresh with Command R after editing in another client. Control B toggles the sidebar. Appearance choices last for the current session. Calendar timestamps use UTC.

The native window uses Blood’s UI package. It starts the bundled Rust executable with `desktop-stdio` and exchanges one JSON request and reply per line. The UI polls the pipe without waiting on the worker. Requests are serialized. Quit closes the worker. SQLite, migrations, policy enforcement, account credentials and network requests stay in Rust.

This client can sync connected accounts. Use the existing app for account setup and disconnect, recording, pairing and menu bar controls. Sleep, meals and calendar history are read-only here. The Blood window does not start a listener, register for login or replace the existing app.

## Mobile and Chrome

[Calendar and sleep calculations](shared/calendar.blood) and [domain rules](shared/domains.blood) compile to WebAssembly, then Binaryen converts that module to plain JavaScript for the NitroUI runtime and Chrome service worker. The TypeScript adapter owns the temporary buffers. Dates are converted to local minutes by the host. The extension passes only the normalized hostname and exclusions into Blood.

Run `scripts/blood.sh shared` in the Nix shell to regenerate [runtime.generated.js](runtime.generated.js). Commit the generated module with source changes so mobile and extension builds can run without the Blood compiler. Update [the declarations](runtime.generated.d.ts) when changing exported signatures. Run `bun test blood/shared.test.ts extension mobile/src` to exercise the shipped code.

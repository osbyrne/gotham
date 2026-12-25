# Gotham in Blood

On Apple Silicon macOS with Xcode command line tools, use the repository’s Nix shell and run `bun run blood`. The first build downloads Blood 0.0.22 into the ignored target directory and checks its SHA-256. The UI dependency is pinned in [desktop/package.lock](desktop/package.lock). Builds use Apple Clang for the Metal host.

- `bun run blood:build` creates an ad-hoc signed `target/release/Gotham Blood.app` without launching it.
- `bun run blood:test` runs the Blood tests. `cargo test --locked` covers the Rust worker and protocol.
- `GOTHAM_DATA="$(mktemp -d)" bun run blood` opens an isolated database. Local sync can still read sources in your home directory.

The app uses the same workspace as Gotham by default. Changes to tasks, commitments, decisions, entities and briefs are real. Refresh with Command R after editing in another client. Control B toggles the sidebar. Appearance choices last for the current session. Calendar timestamps use UTC.

The native window uses Blood’s UI package plus a small macOS AppKit/ServiceManagement shim (`mac_host.m`). It starts the bundled Rust executable with `desktop-stdio --services` and exchanges one JSON request and reply per line. The UI polls the pipe without waiting on the worker. Requests are serialized. Closing the window hides it while Gotham stays running in the menu bar; choosing Quit Gotham (or Command Q) closes the worker and exits. SQLite, migrations, policy enforcement, account credentials, activity storage, and local bridges (Chrome extension on `127.0.0.1:4782`, Android LAN endpoint on port `4784`, and OAuth callback server) stay in Rust.

Use **Settings** or the menu bar icon to toggle open-at-login (`SMAppService`), foreground activity capture, window titles (Accessibility permission), and software updates. Pass `--background` and/or `--capture` when launching `Gotham Blood.app` to start hidden in the menu bar with capture enabled.

## Mobile and Chrome

[Calendar and sleep calculations](shared/calendar.blood) and [domain rules](shared/domains.blood) compile to WebAssembly, then Binaryen converts that module to plain JavaScript for the NitroUI runtime and Chrome service worker. The TypeScript adapter owns the temporary buffers. Dates are converted to local minutes by the host. The extension passes only the normalized hostname and exclusions into Blood.

Run `scripts/blood.sh shared` in the Nix shell to regenerate [runtime.generated.js](runtime.generated.js). Commit the generated module with source changes so mobile and extension builds can run without the Blood compiler. Update [the declarations](runtime.generated.d.ts) when changing exported signatures. Run `bun test blood/shared.test.ts extension mobile/src` to exercise the shipped code.

## Nix App Store and updates

On Apple Silicon, `nix build` builds the default flake package from source and places the app in `result/Applications/Gotham Blood.app`. Once this flake is published, use `github:osbyrne/gotham` in Nix App Store or open `nix-app-store://install?flake=github%3Aosbyrne%2Fgotham&name=Gotham%20Blood`. Launch the linked app from the store's Applications folder. Copying it outside the Nix store changes how it updates.

Choose **Settings → Check for updates**. The bundled worker uses `mac-app-updater` to identify the running bundle. A Nix install with a matching root input in `~/.config/nix-app-store/flake.lock` and an active store link offers to open Updates. Other Nix installations stay under their owning profile or flake. Run `nix build .#checks.aarch64-darwin.gotham-nix-updates` to test both routes and the refusal to replace an immutable bundle.

Direct installations check GitHub on demand. A newer stable release offers an explicit install and restart button. The worker verifies the release before the window quits. To release, match the package and bundle versions, tag `vX.Y.Z`, and publish `Gotham-Blood-X.Y.Z-macos-arm64.dmg` containing the single signed app alongside `Gotham-Blood-X.Y.Z-macos-arm64.dmg.sig`. Sign the final image from the repository root with the [updater's signing tool](https://github.com/osbyrne/mac-app-updater/tree/82eda239751196b09e1117382311ead626fa555e#release-signing) pinned to the Cargo revision. The private key belongs outside the repository. Only `update-ed25519.pub` ships in the bundle.

# Native Rust desktop

A separate native desktop client, written in Rust with egui/eframe, reqwest and SQLite. No Node server, browser, or Electron process is involved.

## Run

Install stable Rust, then from the repository root:

```sh
pnpm dev:native
pnpm demo:native     # isolated sample board, no credentials or network
pnpm build:native   # release executable; macOS also produces a .app and zip
```

The executable is `packages/native/target/release/github-dashboard`. It reads the same `$XDG_CONFIG_HOME/github-dashboard/config.yml` (default `~/.config/github-dashboard/config.yml`). It never writes configuration. Linux needs a graphical desktop with OpenGL and libxkbcommon-x11. On Debian/Ubuntu: `sudo apt install libxkbcommon-x11-0 libxcb-xkb1 libgl1-mesa-dri`.

Drag the window to the second monitor. Window geometry, theme, zoom, instance filter and sorting persist across launches. The three columns scroll independently. Refresh runs every minute on a worker thread; cached cards remain available through network failures. Native snapshots use `~/.cache/github-dashboard/native.sqlite`, honoring `XDG_CACHE_HOME`, separately from the original client cache.

Click a title or press Enter to inspect a PR. Overview, conversation/review comments and file patches are available. Actions include approve, draft/ready, squash auto-merge, local review dismissal, notification Done, and posting a review comment against a file/line. GitHub mutations run only after an explicit click (state toggles and approvals also show a confirmation). Failed writes are reported. Draft/auto-merge toggles re-read the current GitHub state first. Locally dismissed reviews return when their updated timestamp changes.

Keyboard: H/L or left/right switch columns; J/K or up/down move selection; Enter opens details; O opens the browser; R refreshes; Escape closes details; F1 opens help; T toggles the theme; 1/2/3 switch detail tabs. Sort controls are beside each section heading. Filter, theme, zoom and dismissal controls are in the header settings menu.

GitHub.com and Enterprise hosts are supported. Search and REST lists paginate; a failed fetch retains the previous complete snapshot for that instance. Credential changes invalidate old snapshots. Tokens are never persisted to SQLite or included in errors. Direct merge/close, CI reruns and conversation comment posting remain browser operations, matching the existing desktop client's scope. Descriptions are currently displayed as readable source Markdown; binary/large patches link to GitHub through Open in browser.

## Validation

```sh
cargo fmt --manifest-path packages/native/Cargo.toml --check
cargo clippy --manifest-path packages/native/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path packages/native/Cargo.toml
cargo run --manifest-path packages/native/Cargo.toml -- --check
```

`--check` performs a read-only real sync, prints instance health and counts, and exits nonzero when any instance fails. It updates the local cache only. Rust tests use a local HTTP fixture to verify full sync, offline retention, upstream state reads and write errors; cache restart/credential rotation tests use disposable SQLite files.

For actual native UI feedback on Linux, launch Xvfb on `:96` with an `1800x1100x24` screen, run the executable with `DISPLAY=:96 --demo`, then run `DISPLAY=:96 python3 packages/native/scripts/smoke.py`. It drives X11 keyboard/mouse events and captures PNGs under `test-results/`. It requires libX11 and libXtst, no Python packages. CI builds/tests Linux and macOS and uploads release artifacts; the X11 UI scenario runs on Linux.

Visual styling follows the web client: bundled Inter fonts (license in `assets/Inter-LICENSE.txt`), a compact instance header, 2:2:1 column proportions, PR state glyphs, muted metadata, semantic status pills, and a right-hand detail sheet. The native smoke scenario captures dark/light boards and a 1280px window in addition to the detail screens.

# Tauri desktop

The desktop dashboard, rebuilt on Tauri 2: a Rust sync engine (`src-tauri/`) behind the existing web client's React/Tailwind UI (`src/`). Scoped to your own open PRs ("My Work") — review requests and notifications are intentionally not fetched.

## Run

From the repository root:

```sh
pnpm dev:tauri      # vite dev server + Tauri window, hot-reloading UI
pnpm demo:tauri     # isolated fixture board, no credentials or network
pnpm build:tauri    # release bundle (macOS: .app / .dmg)
pnpm test:tauri     # Rust engine tests
```

The window opens at 640×900 (min 360×400) for a second monitor. It reads the same `$XDG_CONFIG_HOME/github-dashboard/config.yml` as the other clients and never writes configuration.

## Architecture

- `src-tauri/src/engine.rs` — sync engine: config, GitHub GraphQL/REST fetches, SQLite snapshot cache (`~/.cache/github-dashboard/tauri.sqlite`), rate-limit budget handling, and write actions (approve, draft toggle, squash auto-merge, review comment, local dismissal). Ported from `packages/native/src/engine.rs` with the notification and review-request paths removed.
- `src-tauri/src/lib.rs` — Tauri setup: a 60s background cycle broadcasts the board over the `board` event; commands `board`, `details`, `action`, `config_status_command`. `--check` runs a read-only sync and exits nonzero on failure; `--demo` serves fixtures.
- `src/` — Vite + React + Tailwind 4 frontend reusing the web client's components (cards, pills, detail sheet). `src/api.ts` adapts Tauri commands/events to the component-level API and translates raw GitHub payloads into the web client's shapes (normalize + patch parsing, ported from `packages/sync`).

Tokens are never persisted to SQLite or included in errors. Cached cards stay visible through network failures; credential changes invalidate old snapshots.

## Linux build dependencies

Compiling Tauri needs webkit2gtk-4.1 and GTK3 development libraries. On a host without root, the dev setup extracts the required `.deb` packages into `~/.local/tauri-sysroot` and points the build at it via `src-tauri/.cargo/config.toml` (gitignored; set `PKG_CONFIG_PATH`, `PKG_CONFIG_SYSROOT_DIR`, and the linker search/rpath there). WebKit helper processes on such hosts also need the `LD_PRELOAD` path shim described in `~/.local/tauri-sysroot/webkit-shim.c`. On macOS none of this applies.

## Validation

```sh
cargo fmt --manifest-path packages/tauri/src-tauri/Cargo.toml --check
cargo clippy --manifest-path packages/tauri/src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path packages/tauri/src-tauri/Cargo.toml
pnpm --filter tauri-ui typecheck
```

For interactive visual checks on Linux, run the binary under Xvfb (see `--demo`) and grab screenshots with `ffmpeg -f x11grab`.

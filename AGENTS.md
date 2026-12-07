# Agent notes

Monorepo: `packages/tauri` — a Tauri 2 desktop app. `src-tauri/` holds the Rust sync engine, SQLite cache, and Tauri commands; `src/` holds the React/Tailwind frontend. Scoped to your own open PRs ("My Work"); notifications and review requests are intentionally not fetched.

## Validating your own work

Close the loop before declaring done. Available tools:

- `cargo fmt --manifest-path packages/tauri/src-tauri/Cargo.toml --check`
- `cargo clippy --manifest-path packages/tauri/src-tauri/Cargo.toml --all-targets -- -D warnings`
- `pnpm test` — Rust engine tests
- `pnpm typecheck` — frontend TS
- `pnpm lint` — oxlint
- `pnpm fmt:check` — oxfmt
- `pnpm demo:tauri` — isolated fixture board; no credentials or network. Use this for visual/interaction checks instead of touching real config.
- `pnpm dev:tauri` — vite dev server + Tauri window, hot-reloading frontend.

The pre-commit hook runs lint, fmt:check, typecheck and `pnpm test` — keep commits small so this stays fast.

For UI/UX changes, type-checks aren't enough. Drive the built app visually: run it under Xvfb (e.g. `Xvfb :99 -screen 0 640x900x24`) with the binary from `packages/tauri/src-tauri/target/debug/`, exercise it with `xdotool` keys, and grab screenshots with `ffmpeg -f x11grab`. On hosts without webkit2gtk system libraries, see `packages/tauri/README.md` for the rootless sysroot setup.

## Code style

Things `oxfmt`/`oxlint` won't catch but we still care about:

- **Blank lines around React hook calls.** Separate `useEffect`, `useMemo`, `useCallback`, etc. from surrounding code and from each other with a blank line above and below. Multi-statement hook bodies are easier to scan when they aren't visually fused to neighboring lines.

## Review size

Prefer small, focused commits and stacked PRs over large implementations.

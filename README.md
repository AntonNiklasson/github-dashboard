# GitHub Dashboard

A keyboard-driven dashboard for your own pull requests across multiple GitHub instances (github.com + GitHub Enterprise), built for a second monitor.

![Dashboard screenshot](./demo.png)

## Desktop app (Tauri)

The app is a Tauri 2 project in [`packages/tauri`](packages/tauri/README.md): a Rust sync engine with a SQLite snapshot cache behind the React/Tailwind UI. It focuses on your own open PRs — review requests and notifications are intentionally not fetched.

Install stable Rust and Node 22+ with pnpm, then from the repository root:

```sh
pnpm install

pnpm dev:tauri      # dev window with hot-reloading UI
pnpm demo:tauri     # isolated sample board, no credentials or network
pnpm build:tauri    # release bundle; macOS produces a .app/.dmg
pnpm test           # Rust engine tests
```

The window opens at 640×900 (min 360×400) — drag it to the second monitor. It reads the same `~/.config/github-dashboard/config.yml` as before and keeps its own SQLite cache at `~/.cache/github-dashboard/tauri.sqlite`. Refresh runs every minute; cached cards stay visible through network failures. Tokens are never persisted to SQLite or included in errors.

Click a title or press Enter to inspect a PR: overview, comments and file patches, with approve, draft/ready and squash auto-merge as explicit actions. `j`/`k` move selection, `o` opens the PR in the browser, `r` refreshes, `?` opens the action menu. GitHub Enterprise hosts are supported.

## Configuration

Reads `~/.config/github-dashboard/config.yml` (honors `$XDG_CONFIG_HOME`):

```yaml
instances: # one or more
  - domain: github.com
    token: ghp_...
  - domain: ghe.example.com
    label: GHE
    token: ghp_...
```

- **domain** — `github.com` or a GHES host. A bare host, URL or full API base all work.
- **token** — personal access token with the `repo` scope ([create one for github.com](https://github.com/settings/tokens/new?scopes=repo&description=GitHub%20Dashboard)).
- **label** — optional display name. Defaults to the domain.

## Development

```sh
pnpm typecheck      # frontend TypeScript
pnpm lint           # oxlint
pnpm fmt:check      # oxfmt
cargo clippy --manifest-path packages/tauri/src-tauri/Cargo.toml --all-targets -- -D warnings
```

Releases are drafted automatically by [.github/workflows/release.yml](.github/workflows/release.yml) on `v*` tags (macOS + Linux bundles).

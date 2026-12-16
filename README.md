# GitHub Dashboard

A keyboard-driven dashboard for your own pull requests across multiple GitHub instances (github.com + GitHub Enterprise), built for a second monitor.

## Native desktop app (default)

A single Rust binary (egui/eframe, reqwest, SQLite) in [`packages/native`](packages/native/README.md), with no webview or Node process. Install stable Rust, then:

```sh
pnpm dev         # native app (debug build)
pnpm demo        # isolated sample board, no credentials or network
pnpm build       # release executable; macOS also produces a .app and zip
pnpm playground  # PR card layout playground
```

### Build and install it yourself

There are no versioned releases yet. Build the app from source:

```sh
git clone https://github.com/AntonNiklasson/github-dashboard.git
cd github-dashboard
pnpm build   # or: sh packages/native/scripts/package.sh (no Node needed)
cp -R "packages/native/release/GitHub Dashboard.app" /Applications/
```

The build uses ad-hoc signing for this machine's arch only, so build on the Mac that runs it. To update, pull and run the same commands again. Create the config file (see [Configuration](#configuration)) before first launch, or open it later from the app menu: **Config…** (⌘,).

## Desktop app (Tauri)

The app is a Tauri 2 project in [`packages/tauri`](packages/tauri/README.md): a Rust sync engine with a SQLite snapshot cache behind the React/Tailwind UI. It focuses on your own open PRs — review requests and notifications are intentionally not fetched.

Install stable Rust and Node 22+ with pnpm, then from the repository root:

```sh
pnpm install

pnpm dev:tauri        # dev window with hot-reloading UI
pnpm demo:tauri       # isolated sample board, no credentials or network
pnpm build:tauri      # release .app/.dmg for this machine's arch
pnpm build:tauri:universal # release .app/.dmg for Apple Silicon + Intel
pnpm build:tauri:debug # debug bundle, faster to build
pnpm test             # Rust engine tests (native + Tauri)
```

The window opens at 800×800 (min 360×400) — drag it to the second monitor. It reads the same `~/.config/github-dashboard/config.yml` as before and keeps its own SQLite cache at `~/.cache/github-dashboard/tauri.sqlite`. Refresh runs every minute; cached cards stay visible through network failures. Tokens are never persisted to SQLite or included in errors.

The app is keyboard-only. Press Enter to inspect a PR: overview, comments and file patches, with approve, draft/ready and squash auto-merge as explicit actions. `j`/`k` move selection, `o` opens the PR in the browser, `r` refreshes, `i` cycles instances, `t` opens a T3 Code rebase thread, `y` opens the yank menu, `?` opens the action menu, `⌘+`/`⌘-` zoom. GitHub Enterprise hosts are supported.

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
pnpm check          # cargo fmt --check + clippy
```

Bundles land in `packages/tauri/src-tauri/target/<release|debug>/bundle/` (`target/universal-apple-darwin/release/bundle/` for universal builds).

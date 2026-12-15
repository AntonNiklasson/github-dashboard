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

Drag the window to the second monitor. Window geometry, theme, instance filter and sorting persist across launches. The desktop currently focuses on your own open PRs in a single scrolling list; review requests and notifications are not fetched. The window can shrink to 360px wide. Refresh runs every minute on a worker thread; cached cards remain available through network failures. Native snapshots use `~/.cache/github-dashboard/native.sqlite`, honoring `XDG_CACHE_HOME`, separately from the original client cache.

Click a title or press Enter to inspect a PR. Overview, conversation/review comments and file patches are available. Actions include approve, draft/ready, squash auto-merge, local review dismissal, notification Done, and posting a review comment against a file/line. GitHub mutations run only after an explicit click (state toggles and approvals also show a confirmation). Failed writes are reported. Draft/auto-merge toggles re-read the current GitHub state first. Locally dismissed reviews return when their updated timestamp changes.

Keyboard: J/K or up/down move selection; Enter opens details; O opens the browser; R refreshes; Escape closes details; F1 opens help; T toggles the theme; 1/2/3 switch detail tabs. Sort controls are beside each section heading. The header shows one pulsing sync dot; hover it for per-instance sync state. On macOS, GitHub Dashboard → Config… (⌘,) opens `config.yml` in the default text editor.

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

Visual styling follows the web client: bundled Inter fonts (license in `assets/Inter-LICENSE.txt`), a compact instance header, a single My Work list, PR state glyphs, muted metadata, semantic status pills, and a right-hand detail sheet. The native smoke scenario captures dark/light boards and a 420px window in addition to the detail screens.

## Shared remote desktop preview

`bash packages/native/scripts/preview.sh` runs the actual native app in Xvfb, serves it through x11vnc + noVNC on loopback port 6080, and watches Rust sources/assets for successful rebuilds. A failed build keeps the last working app visible. Add `--demo` for fixtures; by default it uses the remote machine's existing configuration.

Dependencies: Xvfb, xwininfo, x11vnc, noVNC and Python websockify. On Debian/Ubuntu they can be installed with `sudo apt install xvfb x11-utils x11vnc novnc python3-websockify`. Set `NOVNC_ROOT=/usr/share/novnc` for system noVNC. On this development host they are extracted without root into `~/.cache/github-dashboard/preview-tools`. Both VNC (5907) and HTTP/WebSocket (6080) bind to loopback only.

From your local computer, keep an SSH tunnel running:

```sh
ssh -N -L 6080:127.0.0.1:6080 anton@burk
```

Use your usual SSH host/address if it differs from `burk`. Open `http://localhost:6080/vnc.html?autoconnect=true&resize=scale` locally. Mouse and keyboard control the same app the agent inspects. This is the Linux native app, so final macOS behavior still needs a local check.

The current preview runs as a user service. Inspect it with `systemctl --user status github-dashboard-preview`, stop it with `systemctl --user stop github-dashboard-preview`, and read logs in `~/.local/state/github-dashboard/preview/`. Closing the browser disconnects the viewer without stopping the app. The transient service survives SSH disconnection but is not enabled across machine reboots.

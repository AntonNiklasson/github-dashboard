#!/usr/bin/env bash
# Private native desktop preview. Reach HTTP only through an SSH tunnel.
set -euo pipefail
cd "$(dirname "$0")/.."
preview_tools="${XDG_CACHE_HOME:-$HOME/.cache}/github-dashboard/preview-tools"
preview_logs="${XDG_STATE_HOME:-$HOME/.local/state}/github-dashboard/preview"
mkdir -p "$preview_logs"
export PATH="$HOME/.cargo/bin:$preview_tools/usr/bin:$PATH"
export PYTHONPATH="$preview_tools/usr/lib/python3/dist-packages${PYTHONPATH:+:$PYTHONPATH}"
export LD_LIBRARY_PATH="$preview_tools/usr/lib/x86_64-linux-gnu:$(pwd)/release/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export NATIVE_PREVIEW=1
export DISPLAY="${NATIVE_PREVIEW_DISPLAY:-:97}"
web_root="${NOVNC_ROOT:-$preview_tools/usr/share/novnc}"
if ! command -v x11vnc >/dev/null || [ ! -f "$web_root/vnc.html" ]; then
  echo "Install x11vnc, noVNC and python3-websockify, or run the setup instructions in README.md" >&2
  exit 1
fi
processes=()
cleanup() { for process in "${processes[@]}"; do kill "$process" 2>/dev/null || true; done; wait || true; }
trap cleanup EXIT INT TERM
Xvfb "$DISPLAY" -screen 0 640x900x24 -ac -nolisten tcp > "$preview_logs/display.log" 2>&1 &
processes+=("$!")
# Wait for the display to become ready rather than racing the first app launch.
for attempt in {1..50}; do
  if xwininfo -display "$DISPLAY" -root >/dev/null 2>&1; then break; fi
  sleep 0.1
done
x11vnc -display "$DISPLAY" -localhost -rfbport 5907 -nopw -forever -shared -noxdamage > "$preview_logs/vnc.log" 2>&1 &
processes+=("$!")
python3 -m websockify --web "$web_root" 127.0.0.1:6080 127.0.0.1:5907 > "$preview_logs/web.log" 2>&1 &
processes+=("$!")
python3 scripts/preview-watch.py "$@" > "$preview_logs/app.log" 2>&1 &
processes+=("$!")
echo 'Native preview: http://localhost:6080/vnc.html?autoconnect=true&resize=scale'
echo "Logs: $preview_logs"
# Any failed component tears down the entire preview instead of leaving a broken desktop.
wait -n "${processes[@]}"

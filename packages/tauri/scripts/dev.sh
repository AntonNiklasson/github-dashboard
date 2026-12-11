#!/bin/bash
# Launch `tauri dev` (or `--demo`) in a way that works both on a normal desktop
# (macOS, Linux with a display) and on a headless Linux dev host:
# - no display found: start a private Xvfb and use it
# - WebKit/GTK system libraries only available in the rootless sysroot
#   (~/.local/tauri-sysroot, see packages/tauri/README.md): preload the
#   path shim so WebKit helper processes can be spawned.
set -euo pipefail
cd "$(dirname "$0")/.." # packages/tauri

extra_args=("$@")
env_args=()

if [[ "$(uname)" == "Linux" ]]; then
  sysroot="$HOME/.local/tauri-sysroot"
  if [[ -d "$sysroot/usr/lib/x86_64-linux-gnu" ]]; then
    if [[ ! -f "$sysroot/libwebkit-path-shim.so" ]]; then
      pkg_flags=$(PKG_CONFIG_PATH="$sysroot/usr/lib/x86_64-linux-gnu/pkgconfig:$sysroot/usr/share/pkgconfig" \
        PKG_CONFIG_SYSROOT_DIR="$sysroot" \
        pkg-config --cflags --libs gio-2.0 glib-2.0)
      read -r -a pkg_args <<< "$pkg_flags"
      gcc -shared -fPIC -O1 "$sysroot/webkit-shim.c" -o "$sysroot/libwebkit-path-shim.so" \
        "${pkg_args[@]}" -ldl
    fi
    env_args+=("LD_PRELOAD=$sysroot/libwebkit-path-shim.so")
  fi

  if [[ -z "${DISPLAY:-}" ]]; then
    if ! xdpyinfo -display :99 >/dev/null 2>&1; then
      Xvfb :99 -screen 0 640x900x24 +extension GLX +extension RANDR +render \
        >/tmp/github-dashboard-xvfb.log 2>&1 &
      sleep 1.5
    fi
    env_args+=("DISPLAY=:99")
  fi
fi

# tauri dev eats the first `--` separator and forwards the rest to cargo,
# so forward an extra one when the caller passed binary arguments.
forward=()
if [[ ${#extra_args[@]} -gt 0 ]]; then
  forward=("--" "${extra_args[@]}")
fi

if [[ ${#env_args[@]} -gt 0 ]]; then
  exec env "${env_args[@]}" pnpm --filter tauri-ui tauri dev ${forward[@]+"${forward[@]}"}
else
  exec pnpm --filter tauri-ui tauri dev ${forward[@]+"${forward[@]}"}
fi

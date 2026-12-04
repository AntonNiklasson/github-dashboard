#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --release --locked
mkdir -p release
case "$(uname -s)" in
  Darwin)
    app="release/GitHub Dashboard.app"
    mkdir -p "$app/Contents/MacOS"
    cp target/release/github-dashboard "$app/Contents/MacOS/github-dashboard"
    cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleExecutable</key><string>github-dashboard</string><key>CFBundleIdentifier</key><string>com.antonn.github-dashboard.rust</string><key>CFBundleName</key><string>GitHub Dashboard</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleVersion</key><string>0.1.0</string><key>NSHighResolutionCapable</key><true/></dict></plist>
PLIST
    codesign --force --deep --sign - "$app"
    ditto -c -k --sequesterRsrc --keepParent "$app" "release/github-dashboard-macos-$(uname -m).zip"
    ;;
  *)
    cp target/release/github-dashboard release/github-dashboard.bin.new
    mv release/github-dashboard.bin.new release/github-dashboard.bin
    if [ -n "${NATIVE_RUNTIME_LIB_DIR:-}" ]; then
      mkdir -p release/lib
      cp "$NATIVE_RUNTIME_LIB_DIR"/libxkbcommon-x11.so.0* "$NATIVE_RUNTIME_LIB_DIR"/libxcb-xkb.so.1* release/lib/
    fi
    cat > release/github-dashboard <<'LAUNCH'
#!/bin/sh
set -eu
app_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
export LD_LIBRARY_PATH="$app_dir/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$app_dir/github-dashboard.bin" "$@"
LAUNCH
    chmod +x release/github-dashboard
    ;;
esac

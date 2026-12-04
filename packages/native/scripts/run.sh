#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ -d release/lib ]; then
  native_lib_dir=$(pwd)/release/lib
  export LD_LIBRARY_PATH="$native_lib_dir${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi
exec cargo run --manifest-path Cargo.toml -- "$@"

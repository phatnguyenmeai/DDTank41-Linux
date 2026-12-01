#!/usr/bin/env bash
# Clones ruffle v0.8.0 into launcher-rs/vendor/ruffle so you can patch ruffle_core /
# ruffle_render_wgpu directly in Rust without AS3 bytecode workarounds.
set -euo pipefail
cd "$(dirname "$0")/.."

RUFFLE_TAG="${RUFFLE_TAG:-v0.8.0}"
TARGET_DIR="vendor/ruffle"

if [ -d "$TARGET_DIR/.git" ]; then
  echo "Ruffle checkout already exists at launcher-rs/$TARGET_DIR"
else
  echo "Cloning ruffle-rs/ruffle ($RUFFLE_TAG) into launcher-rs/$TARGET_DIR ..."
  git clone --branch "$RUFFLE_TAG" --depth 1 https://github.com/ruffle-rs/ruffle.git "$TARGET_DIR"
fi

cat <<'EOF'

Next step:
  Uncomment the [patch."https://github.com/ruffle-rs/ruffle"] block in launcher-rs/Cargo.toml,
  then edit files directly under launcher-rs/vendor/ruffle/core/ or render/wgpu/ and run:

    cd launcher-rs && cargo build --release -p ddtank-launcher
EOF

#!/usr/bin/env bash
# Builds crates/wasm to WebAssembly and generates the JS glue in web/src/wasm (gitignored).
# Needs: rustup target wasm32-unknown-unknown, and wasm-bindgen-cli at the SAME version as the
# `wasm-bindgen` dependency (pinned in crates/wasm/Cargo.toml): cargo install wasm-bindgen-cli --version 0.2.100 --locked
set -euo pipefail
cd "$(dirname "$0")/.."

WANTED=$(sed -n 's/^wasm-bindgen = "=\(.*\)"/\1/p' crates/wasm/Cargo.toml)
HAVE=$(wasm-bindgen --version 2>/dev/null | awk '{print $2}' || true)
if [ "$HAVE" != "$WANTED" ]; then
  echo "error: wasm-bindgen CLI is '${HAVE:-missing}', need $WANTED" >&2
  echo "       cargo install wasm-bindgen-cli --version $WANTED --locked" >&2
  exit 1
fi

cargo build -p ad2028-wasm --target wasm32-unknown-unknown --profile wasm-release
rm -rf web/src/wasm
wasm-bindgen --target web --out-dir web/src/wasm \
  target/wasm32-unknown-unknown/wasm-release/ad2028_wasm.wasm
echo "ok: web/src/wasm generated ($(wc -c < web/src/wasm/ad2028_wasm_bg.wasm) bytes of wasm)"

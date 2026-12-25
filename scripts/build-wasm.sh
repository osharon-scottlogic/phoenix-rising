#!/usr/bin/env bash
# Build the WASM client and generate its JS bindings into web/src/wasm.
# Usage: scripts/build-wasm.sh [--dev]   (default: release, optimised)
set -euo pipefail
cd "$(dirname "$0")/.."

profile=release
if [[ "${1:-}" == "--dev" ]]; then profile=wasm-dev; fi

cargo build -p phoenix-web --target wasm32-unknown-unknown --profile "$profile"
wasm-bindgen --target web --out-dir web/src/wasm \
  "target/wasm32-unknown-unknown/$profile/phoenix_web.wasm"

# Optimise with wasm-opt (from the `binaryen` npm package after `npm ci`).
# It is slow on a module this size; set SKIP_WASM_OPT=1 to skip it.
wasm_opt=web/node_modules/.bin/wasm-opt
if [[ "$profile" == release && -x "$wasm_opt" && -z "${SKIP_WASM_OPT:-}" ]]; then
  "$wasm_opt" -Os --strip-debug --strip-producers \
    web/src/wasm/phoenix_web_bg.wasm -o web/src/wasm/phoenix_web_bg.wasm
fi
ls -lh web/src/wasm/phoenix_web_bg.wasm

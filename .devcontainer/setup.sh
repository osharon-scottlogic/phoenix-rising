#!/usr/bin/env bash
# One-time setup for a Codespace / dev container.
set -euo pipefail
rustup show active-toolchain || rustup toolchain install   # reads rust-toolchain.toml
cargo install wasm-bindgen-cli --version 0.2.131 --locked
(cd web && npm ci)
echo
echo "Ready. Build the client with: scripts/build-wasm.sh --dev && (cd web && npm run dev)"
echo "Run the server with: cargo run -p phoenix-server (then make port 9001 public)"

#!/usr/bin/env bash
# Builds the component, checks and tests the package and packs keyboard-plates.zip (without tests).
# Needs: Rust with wasm32-unknown-unknown, wasm-tools, solidcraft-cli (on PATH or in $SOLIDCRAFT_CLI).
set -euo pipefail
cd "$(dirname "$0")"
CLI="${SOLIDCRAFT_CLI:-solidcraft-cli}"
(cd crate && cargo test --quiet && cargo build --release --target wasm32-unknown-unknown)
wasm-tools component new crate/target/wasm32-unknown-unknown/release/keyboard_plates.wasm -o keyboard-plates/keyboard-plates.wasm
"$CLI" plugin check keyboard-plates
"$CLI" plugin test keyboard-plates --require-cases
SOLIDCRAFT_CLI="$CLI" node scripts/check-reuse.mjs keyboard-plates
rm -f keyboard-plates.zip
(cd keyboard-plates && zip -rq ../keyboard-plates.zip plugin.json keyboard-plates.wasm icons)
echo "done: keyboard-plates.zip"

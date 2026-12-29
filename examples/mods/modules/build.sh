#!/usr/bin/env bash
# Rebuilds the modules program embedded in the game executable.
set -euo pipefail
cd "$(dirname -- "$0")/../../.."
cargo build --release --locked -p modules-mod --target wasm32-unknown-unknown
mkdir -p assets/modules
cargo run -q --locked -p mod-host --bin mod-host -- pack \
    --grants examples/mods/modules/grants.json \
    "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/modules_mod.wasm" \
    assets/modules/modules.wasm

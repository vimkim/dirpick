#!/usr/bin/env bash
# Install this checkout into ~/.local/bin and print the installed version.
# Usage: scripts/sync.sh
set -euo pipefail

if ! command -v cargo >/dev/null 2>&1; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi
cd "$(dirname "$0")/.."
cargo install --locked --path . --root "$HOME/.local" --bin dirpick
"$HOME/.local/bin/dirpick" --version

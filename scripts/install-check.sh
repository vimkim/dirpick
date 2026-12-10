#!/usr/bin/env bash
# Install dirpick into a temporary root and check the installed binary.
# This does not touch an active dirpick on PATH. See docs/development.md.
# Usage: scripts/install-check.sh
set -euo pipefail

cd "$(dirname "$0")/.."
install_root="$(mktemp -d)"
trap 'rm -rf "${install_root:?}"' EXIT

cargo install --path . --locked --root "$install_root"
"$install_root/bin/dirpick" --help >/dev/null
"$install_root/bin/dirpick" --third-party-notices >/dev/null
"$install_root/bin/dirpick" --print-nu-wrapper >/dev/null
python3 -B tests/pty_install.py "$install_root/bin/dirpick"
echo "installed binary checks passed"

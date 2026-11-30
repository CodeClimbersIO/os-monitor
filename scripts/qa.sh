#!/usr/bin/env bash
#
# Automated QA runner for os-monitor.
#
# Runs every layer that can be tested without a human:
#   1. clippy (warnings denied)
#   2. cargo test            (unit + browser WebSocket integration)
#   3. optional headless-browser E2E (tests/e2e) when Playwright is present
#
# Process-kill app blocking is covered automatically by the nixosTest
# (`nix build .#checks.x86_64-linux.vm-blocking`), which is out of scope for
# this quick runner. X11 window-focus tracking remains a manual VM check
# (`nix run .#vm-x11`). Both are documented in docs/testing.md.
#
# For a logged run (tee to test.log), use scripts/test.sh instead.

set -euo pipefail

cd "$(dirname "$0")/.."

echo "==> clippy (deny warnings)"
cargo clippy --all-targets -- -D warnings

echo "==> cargo test (unit + integration)"
cargo test

# --- optional headless browser layer ---
E2E_DIR="tests/e2e"
if [ ! -d "$E2E_DIR/node_modules/@playwright" ]; then
  echo "==> SKIP headless E2E: Playwright not installed"
  echo "    run: (cd $E2E_DIR && npm install)"
else
  # Playwright's bundled Chromium cannot resolve system libs on NixOS, so a
  # system Chromium is required here. Skip clearly rather than failing with a
  # cryptic "libglib-2.0.so.0" error when none is on PATH.
  SYS_CHROMIUM="$(command -v chromium || command -v chromium-browser || true)"
  if [ -z "$SYS_CHROMIUM" ]; then
    echo "==> SKIP headless E2E: no system Chromium on PATH"
    echo "    install chromium (the dev shell provides it: 'nix develop')"
  else
    echo "==> headless browser E2E (Playwright, using $SYS_CHROMIUM)"
    # Pre-build the server example so cargo work doesn't race the test timeout.
    cargo build --example qa_block_server
    ( cd "$E2E_DIR" && PW_CHROMIUM_PATH="$SYS_CHROMIUM" npm test )
  fi
fi

echo
echo "All automated checks passed."
echo "Not run here: app-blocking nixosTest (nix build .#checks.x86_64-linux.vm-blocking),"
echo "              manual X11 focus tracking (nix run .#vm-x11)"

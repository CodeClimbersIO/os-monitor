# Testing & QA

This project has four automated test layers plus one manual VM check.

## 1. Unit + integration tests (`cargo test`)

Runs everywhere, no root, no browser, no X11:

- **Unit tests** — blocklist matching (`blocking_state`), event channels, Linux
  blocking helpers (exceptions, website detection).
- **WebSocket integration test** (`tests/browser_ws_integration.rs`) — starts the
  *real* WebSocket server and connects to it with a real WebSocket client that
  plays the role of the browser extension. It verifies the full pipeline:

  ```
  url_change -> server -> blocking_state -> redirect_tab -> extension
  ```

  Covers: blocked domain redirects, allowed domains pass through, and inactive
  blocking never redirects.

```bash
cargo test
```

## 2. Headless-browser E2E (`tests/e2e`, Playwright)

Drives a **real Chromium** that navigates to a blocked domain and asserts the
browser is actually redirected. The MV3 service worker can't be loaded headless,
so a small Node "extension simulator" speaks the exact WebSocket protocol the
real extension uses (`connection_init`, `url_change`, `redirect_tab`) and drives
the Chromium page on redirect. All network is stubbed via Playwright routes, so
the suite is hermetic (no internet needed).

The server under test is the real one, started via `examples/qa_block_server.rs`.

First-time setup:

```bash
cd tests/e2e
npm install
npx playwright install chromium   # or use a system chromium (see below)
```

Run:

```bash
cd tests/e2e
npm test
# On NixOS / where the bundled Chromium can't find system libs:
PW_CHROMIUM_PATH=$(which chromium) npm test
```

## 3. One-shot QA runner

Runs clippy (deny warnings) + `cargo test` + the headless E2E (auto-skips E2E if
Playwright isn't installed):

```bash
./scripts/qa.sh
```

## 4. Automated VM app-blocking test (`nixosTest`)

Boots a headless NixOS VM running os-monitor as a root service and asserts the
process-kill blocking path end to end: a process whose name is in
`blocklist.json` (`mousepad`) is terminated by os-monitor's periodic sweep,
while a non-blocked process (`keepme`) is left running. The blocking targets
are tiny C `sleep` programs named after the process so the test never depends
on real GUI apps.

```bash
nix build .#checks.x86_64-linux.vm-blocking -L
# or as part of:
nix flake check
```

## 5. Manual VM check (focus tracking)

App blocking is covered automatically above. Window-focus tracking cannot be
asserted in that test: os-monitor runs as a display-less root service, so its
X focus backend reports `Unknown` display server and cannot attach to a user
session. To verify focus events manually, use the interactive VM:

```bash
nix run .#vm-x11
```

Inside the VM, switch between windows and confirm window-focus events are
logged by the os-monitor service (`journalctl -u os-monitor`).

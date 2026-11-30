# Testing & QA

os-monitor is verified in two complementary ways:

- **Automated tests** run anywhere (no root, browser, or X11 needed) and cover
  the logic and the website-blocking pipeline end to end.
- **Manual QA** runs in a real desktop session and covers the behaviors that
  can only be observed with real input devices, windows, and a browser.

All commands are run from the repository root.

---

## Automated tests

### 1. Unit + integration (`cargo test`)

- **Unit tests** — blocklist matching, event channels, and the Linux blocking
  helpers (exceptions, website detection).
- **WebSocket integration** (`tests/browser_ws_integration.rs`) — starts the
  real WebSocket server and connects a real client playing the browser
  extension, exercising the full pipeline:

  ```
  url_change -> server -> blocking_state -> redirect_tab -> extension
  ```

  Covers blocked-domain redirects, allowed domains passing through, and
  inactive blocking never redirecting.

```bash
cargo test
```

### 2. Headless-browser E2E (`tests/e2e`, Playwright)

Drives a **real Chromium** that navigates to a blocked domain and asserts the
browser is actually redirected. A small Node "extension simulator" speaks the
exact WebSocket protocol the shipped extension uses (`connection_init`,
`url_change`, `redirect_tab`). All network is stubbed via Playwright routes, so
the suite is hermetic. The server under test is the real one, started via
`examples/qa_block_server.rs`.

```bash
cd tests/e2e
npm install
npm test
# On NixOS (bundled Chromium can't find system libs), use a system Chromium:
PW_CHROMIUM_PATH=$(which chromium) npm test
```

### 3. Automated VM app-blocking test (`nixosTest`)

Boots a headless NixOS VM running os-monitor as a root service and asserts the
process-kill blocking path end to end: a process whose name is in
`blocklist.json` is terminated by the periodic sweep, while a non-blocked
process is left running. The targets are tiny C `sleep` programs named after
the process, so the test never depends on real GUI apps.

```bash
nix build .#checks.x86_64-linux.vm-blocking -L
# or, together with flake evaluation checks:
nix flake check
```

### 4. One-shot runner

Runs clippy (warnings denied) + `cargo test` + the headless E2E (auto-skips the
E2E if Playwright isn't installed):

```bash
./scripts/qa.sh
```

To save a transcript of the run to `test.log` (gitignored), use:

```bash
./scripts/test.sh
```

---

## Manual QA

These checks prove the mechanisms work against real apps, a real desktop
session, and a real browser — which the automated layers cannot fully do.

Use the interactive VM (X11 + XFCE, os-monitor auto-starts as a root service,
Firefox + Chromium preinstalled):

```bash
nix run .#vm-x11
```

To run os-monitor by hand instead of the service (needs root for `/dev/input`
and process termination):

```bash
sudo RUST_LOG=info ./target/release/os-monitor
```

Watch logs with `journalctl -u os-monitor -f` (or the foreground output).

> On macOS the interactive VM cannot run natively — see
> [running-on-macos.md](./running-on-macos.md).

### 1. Application blocking

A real GUI app whose process name is in `blocklist.json` (e.g. `mousepad`,
`gnome-calculator`) should be terminated by the periodic sweep.

1. Confirm the log shows `Linux blocking started:` and the expected `Apps: [...]`.
2. Launch a blocked app from the desktop.
3. Within ~1-2 seconds its window should disappear.

Pass when: the log shows `Terminating blocked application: <name>` and
`Successfully terminated: <name>`, `pgrep -x <name>` returns nothing, and a
non-blocked app launched at the same time stays open.

### 2. Window focus tracking

Switching the focused window should emit an event with the correct app name and
title.

> Focus detection needs a real X session with `DISPLAY`/`XAUTHORITY`. The VM
> service supplies these; if you run os-monitor by hand, set them to the active
> session (e.g. `DISPLAY=:0 XAUTHORITY=/home/test/.Xauthority`).

1. Confirm the log shows `Detected display server: X11` / `Using X11 focus
   backend` (not `Unknown`).
2. Open two or three apps and click between them.

Pass when: each focus change logs a `Window event` with a plausible `app_name`
and `window_title`, and there is no event spam when focus does not change.

### 3. Website blocking (browser extension)

Website blocking is reactive URL redirection via the Ebb browser extension over
a local WebSocket — the same approach the macOS product uses.

1. Build the extension (separate `ebb-browser-extension` repo) and load it in
   Chromium via **Load unpacked**.
2. Confirm os-monitor logs the WebSocket server start and, once the browser
   connects, `New browser extension connected`.
3. Navigate to a blocked domain (e.g. `facebook.com`).

Pass when: the extension connects on an auto-discovered port (8080-8090),
navigation to the blocked domain is redirected to the configured URL
(`https://ebb.cool/vibes`), and an allowed domain loads normally.

### 4. Application icon extraction

`get_application_icon_data` should return real icon bytes for an installed app
and `None` (without panicking) for an unknown one. Exercise it via `main.rs` or
a small example against an app that has a `.desktop` entry.

---

## QA sign-off

| # | Check | Result |
|---|-------|--------|
| 1 | Application blocking | ☐ |
| 2 | Window focus tracking | ☐ |
| 3 | Website blocking (extension) | ☐ |
| 4 | Application icon extraction | ☐ |

Scope notes:

- The **typewriter/overlay** feature is intentionally a no-op on Linux; the
  client confirmed it is being removed from the product.
- **Website blocking** is delivered via the browser extension. The original
  spec mentioned a hosts-file approach, but the shipping product (including
  macOS) uses in-browser redirection, so the extension path is behavioral
  parity rather than a reduction in scope.
- **Native Wayland** support is out of scope for this delivery.

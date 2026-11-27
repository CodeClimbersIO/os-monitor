# Manual QA — pre-handoff checklist

These are the acceptance checks that the automated test layers in `testing.md`
**cannot** cover. They must be run by a human in a real X11 + GNOME session
before telling the client the Linux port is done.

Automated coverage (already green, see `testing.md`): unit tests, WebSocket
integration, headless-browser E2E, and the app-blocking `nixosTest`
(`nix build .#checks.x86_64-linux.vm-blocking`). Those prove the *mechanisms*.
The checks below prove the mechanisms work against **real apps, a real desktop
session, and a real browser** — which the headless/root-service automation
cannot.

## Scope note (from the signed project specification)

- **Core**: process-kill app blocking, window-focus detection, privacy-safe
  mouse/keyboard activity, website blocking **via hosts-file modification**,
  typewriter overlay, X11 + GNOME, root privileges.
- **Phase 2 (not required for core sign-off)**: browser-extension / CDP URL
  redirection, application icon extraction, Firefox, KDE.

So items 1 and 2 below are **core acceptance**. Items 3 and 4 are **Phase 2** —
verify them if in scope for this delivery, otherwise record them as deferred.

---

## Environment setup

Run everything from the project root on a machine (or VM) with X11 + GNOME:

```bash
cd /home/zyr/data/dev/freelance/ebb/os-monitor
```

Interactive test VM (XFCE/X11, os-monitor auto-starts as a root service):

```bash
nix run .#vm-x11
```

> Note: `vm-x11` is an output of **this** flake. If you see
> `does not provide attribute ... vm-x11`, you are in the wrong directory —
> run the command from the os-monitor repo root, not another flake.

Watch os-monitor logs inside the VM (or on the host if running directly):

```bash
journalctl -u os-monitor.service -f
```

To run directly on a host instead of the VM (needs root for `/dev/input` and
process termination):

```bash
sudo RUST_LOG=info ./target/release/os-monitor
```

---

## 1. Real application blocking — CORE

**Goal:** a real GUI application whose process name is in `blocklist.json` is
terminated by os-monitor's periodic sweep.

`blocklist.json` already lists `mousepad`, `gnome-calculator`, and
`org.gnome.Calculator`.

Steps:

1. Start os-monitor (VM auto-starts it; otherwise run it with root as above).
2. Confirm blocking started in the log:
   `Linux blocking started:` followed by `Apps: ["mousepad", ...]`.
3. Launch a real blocked app from the desktop, e.g. open **Text Editor
   (mousepad)** or **Calculator**.
4. Within ~1–2 seconds the window should disappear.

Pass criteria:

- Log shows `Terminating blocked application: <name> (PID …)` and
  `Successfully terminated: <name>`.
- `pgrep -x mousepad` (or `gnome-calculator`) returns nothing after launch.
- A **non-blocked** app (e.g. a terminal, file manager) launched at the same
  time stays open.

> The automated nixosTest proves the kill path with a fake process named
> `mousepad`. This step proves it against the real GUI binary (including the
> NixOS `.mousepad-wrapped` wrapper-name stripping).

## 2. Window focus tracking — CORE

**Goal:** switching the focused window emits a window-focus event with the
correct application name and title.

> Known limitation: focus detection needs a real X session with `DISPLAY`. It
> does **not** work when os-monitor runs as a display-less root service (the
> service logs `Could not detect display server`). Run os-monitor **inside the
> graphical user session** for this check, not only as the boot service:
>
> ```bash
> # inside the VM's desktop session, in a terminal:
> sudo -E RUST_LOG=info env DISPLAY=$DISPLAY ./target/release/os-monitor
> ```

Steps:

1. Start os-monitor inside the graphical session (with `DISPLAY` set).
2. Confirm the log shows `Using X11 focus backend` (not `Unknown` /
   `Could not detect display server`).
3. Open two or three different applications.
4. Click between them to change focus.

Pass criteria:

- Each focus change logs a `Window event:` with a plausible `app_name` and
  `window_title` matching the newly focused window.
- No event storm / duplicate spam when focus does not change.

## 3. Website blocking — CORE (hosts file) + PHASE 2 (browser extension)

The **contracted core** mechanism is **hosts-file modification**. The
WebSocket/browser-extension redirect path is Phase 2.

### 3a. Hosts-file blocking (core)

Steps:

1. Ensure a website entry is in the blocklist (`facebook.com` is present with
   `"is_browser": true`).
2. Start os-monitor with root.
3. Inspect `/etc/hosts` for an os-monitor-managed block entry redirecting the
   blocked domain (e.g. to `127.0.0.1`).
4. In any browser, navigate to the blocked domain.

Pass criteria:

- `/etc/hosts` contains the blocked domain pointing away from the real site
  while blocking is active.
- The domain fails to load / is redirected in the browser.
- On stop, os-monitor removes its entries and the domain resolves normally
  again (no leftover pollution of `/etc/hosts`).

> If hosts-file blocking is **not** implemented and only the browser-extension
> path exists, flag this: the signed spec lists hosts-file blocking as the core
> website-blocking mechanism. Confirm with the client which one is being
> delivered for core sign-off.

### 3b. Browser-extension redirect (Phase 2)

Steps:

1. Load the MV3 extension from `ebb-browser-extension/` into a real Chrome or
   Firefox.
2. Start os-monitor; confirm the log shows the WebSocket server started and
   later `Browser extension connected`.
3. Navigate to a blocked domain in a new tab.

Pass criteria:

- Extension connects to os-monitor over the auto-discovered port (8080–8089).
- Navigating to the blocked domain is redirected to the configured redirect URL
  (`https://ebb.cool/vibes`).
- An allowed domain loads normally.

> Automated E2E already proves this protocol with a simulated extension. This
> step proves the **shipped** extension works in a real browser.

## 4. Application icon extraction — PHASE 2

**Goal:** `get_application_icon_data` returns real icon bytes for an installed
application.

Steps:

1. With os-monitor built, exercise `get_application_icon_data` for a known
   installed app (via `main.rs` or a small example) — e.g. a desktop app that
   has a `.desktop` entry and icon.

Pass criteria:

- Returns `Some(data)` with non-empty, decodable image bytes (not a stub /
  empty vector) for an app that exists.
- Returns `None` gracefully for an unknown app id (no panic).

> This is Phase 2. If not implemented, record as deferred rather than failing
> core sign-off.

---

## Sign-off summary

| # | Check | Scope | Result |
|---|-------|-------|--------|
| 1 | Real app blocking | Core | ☐ |
| 2 | Window focus tracking | Core | ☐ |
| 3a | Website blocking (hosts file) | Core | ☐ |
| 3b | Website blocking (browser extension) | Phase 2 | ☐ |
| 4 | Application icon extraction | Phase 2 | ☐ |

Core delivery is acceptable when **1, 2, and 3a** pass. Phase-2 items (3b, 4)
are verified-or-deferred by agreement with the client.

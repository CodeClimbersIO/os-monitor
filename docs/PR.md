# PR: Linux (X11 + GNOME/XFCE) port of os-monitor

## What this does

Adds Linux support to os-monitor, which until now was macOS-only. The Linux
build delivers the core capabilities Ebb needs for its Linux beta:

- **Activity monitoring** — privacy-safe mouse/keyboard *activity* detection
  (presence only, never content) via `/dev/input/event*`.
- **Window focus tracking** — reports the focused app name + window title,
  using an X11 backend (works natively on X11 and through XWayland).
- **Application blocking** — terminates processes whose name matches the
  blocklist, with NixOS wrapper-name handling (`.app-wrapped` -> `app`) and
  sensible system/browser exceptions.
- **Website blocking** — reactive URL redirection through the Ebb browser
  extension over a local WebSocket (behavioral parity with the macOS product,
  which also redirects rather than editing `/etc/hosts`).
- **Platform abstraction** — all of the above plugs into the existing
  `src/platform/` interface without changing macOS behavior.

Runs as a root service (required for input device and process access).

## Scope notes (vs. the signed spec)

- **Typewriter/overlay mode**: intentionally a no-op on Linux — the client
  confirmed it is being removed from the product (including macOS).
- **Website blocking**: implemented via the browser extension. The spec's
  "hosts file" wording predates the product's redirect approach; macOS does
  not use hosts-file blocking either, so the extension path is parity, not a
  shortcut.
- **Wayland**: out of scope for this delivery. The focus backends are
  structured so a native Wayland backend can be added later; process blocking
  already works regardless of display server.

## How the dev/QA environment works (Nix)

Everything is reproducible through the flake — no system-wide installs.

- `nix develop` — dev shell with the Rust toolchain + X11 libs wired up
  (`direnv allow` auto-loads it).
- `nix run .#vm-x11` — boots an interactive NixOS VM (X11 + XFCE desktop,
  Firefox + Chromium, flakes enabled) with os-monitor auto-started as a root
  service. Host SSH: `ssh -p 2222 test@localhost` (user/pass `test`/`test`).
- `nix build .#checks.x86_64-linux.vm-blocking -L` — headless NixOS VM test
  that asserts application blocking end-to-end with no human.
- Shared Nix is factored into `nix/os-monitor.nix` (package),
  `nix/common-machine.nix` (shared machine config), and `nix/vm-test.nix`.

> Note: the interactive VM is an `x86_64-linux` build and needs a Linux host
> with KVM. On macOS, see `docs/running-on-macos.md`.

## How to QA

Automated (run anywhere, see `testing.md`):

```bash
cargo test                                     # unit + WebSocket integration
cd tests/e2e && npm i && npm test              # real-Chromium website-block E2E
./scripts/qa.sh                                # clippy + tests + E2E in one shot
nix build .#checks.x86_64-linux.vm-blocking -L # VM app-blocking test
```

Manual (see `qa.md`, run inside `nix run .#vm-x11`):

1. **App blocking** — launch a blocked app (mousepad / calculator); it is
   killed within ~1s; non-blocked apps survive.
2. **Focus tracking** — switch windows; `Window event` entries are logged with
   app name and title.
3. **Website blocking** — load the Ebb extension in Chromium, visit a blocked
   domain; it redirects to the configured URL.

All three were verified in the VM during QA.

## Known limitations / future work (for proper Linux support)

- **Auto-detect the active X session** — focus tracking and icon extraction
  need `DISPLAY`/`XAUTHORITY`. The VM service sets these explicitly; a
  production root service should discover the logged-in user's session
  automatically (via logind or scanning `/run/user/*`) so it "just works"
  when shipped.
- **Dynamic blocklist** — blocking currently reads a static `blocklist.json`.
  Production should consume Ebb's live blocklist and react to updates.
- **Focus-mode integration** — blocking is always-on; it should follow Ebb's
  focus-mode state.
- **Native Wayland support** — focus detection on native Wayland (GNOME/KDE
  via D-Bus); process blocking already works there.
- **Packaging / deployment** — define how the root service is installed and
  launched on target distros (not just NixOS).

These are good candidates for a follow-on contract.

# Running os-monitor's Linux build from a macOS machine

os-monitor's Linux features (input monitoring, X11 focus tracking, process
blocking) need a real Linux kernel with `/dev/input` access and an X11 session.
You cannot exercise them directly on macOS. This guide lays out the options,
from least to most effort, so you can pick what fits.

The interactive test VM in this repo (`nix run .#vm-x11`) is an
**x86_64-linux** NixOS image. It expects a Linux host with KVM acceleration, so
it will **not** launch directly on a Mac (wrong architecture, no KVM). The
sections below are the macOS-friendly paths.

---

## TL;DR recommendation

- **Just want to see it work / QA it:** use **Option B** (UTM virtual machine
  running NixOS). It is the closest thing to "double-click and go" on a Mac.
- **Shipping to real Linux users:** none of this VM tooling is needed in
  production — see **"What the end users actually need"** at the bottom.

---

## Option A — Does Nix run on macOS at all?

Yes. Nix itself installs and runs on macOS (Intel and Apple Silicon), and you
can use the dev shell:

```bash
# install Nix (Determinate installer recommended; enables flakes by default)
sh <(curl -L https://install.determinate.systems/nix)

# from the repo root
nix develop        # Rust toolchain, builds the macOS target
cargo test         # unit + WebSocket integration tests run on macOS
```

What works on macOS via Nix:

- The dev shell and the **macOS** build of os-monitor.
- `cargo test` and the browser WebSocket tests (they are OS-independent).
- The headless-browser E2E (`tests/e2e`) with a system Chromium.

What does **not** work on macOS, even with Nix:

- `nix run .#vm-x11` — it is an x86_64-linux VM.
- `nix build .#checks.x86_64-linux.vm-blocking` — a Linux-only NixOS test.
- Any actual Linux monitoring/blocking behavior.

So Nix on macOS is useful for development, but to see the **Linux** behavior you
still need a Linux environment (Option B or C).

---

## Option B — Run NixOS in a VM on the Mac (recommended for QA)

This gives you a real Linux desktop where the Linux build runs for real.

### B1. Apple Silicon (M1/M2/M3) — use UTM

1. Install [UTM](https://mac.getutm.app/) (free).
2. Download the **NixOS aarch64 graphical ISO** from
   <https://nixos.org/download> (pick the GNOME or minimal ISO, `aarch64`).
3. In UTM: create a new **Virtualize** (not Emulate) Linux VM, attach the ISO,
   give it 4 GB RAM / 2+ cores / 20 GB disk, and install NixOS normally.
4. After install, enable flakes and clone the repo inside the VM:

   ```bash
   # /etc/nixos/configuration.nix
   nix.settings.experimental-features = [ "nix-command" "flakes" ];
   services.xserver.enable = true;              # X11
   services.xserver.desktopManager.gnome.enable = true;
   ```

   then `sudo nixos-rebuild switch`.
5. Build and run os-monitor inside the VM as root:

   ```bash
   nix develop
   cargo build --release
   sudo RUST_LOG=info ./target/release/os-monitor
   ```

> On Apple Silicon the repo's own `vm-x11` output (x86_64) will not help; you
> run os-monitor directly inside your aarch64 NixOS VM instead.

### B2. Intel Mac — UTM (virtualize) or the x86_64 image

Same as B1 but download the **x86_64** NixOS ISO. Intel Macs can virtualize
x86_64 at near-native speed.

---

## Option C — Build a ready-to-boot NixOS image for the client

Instead of asking the client to install NixOS by hand, we can hand them a
prebuilt disk image that already contains os-monitor, the desktop, and the
service wired up. They import it into UTM and boot — no Nix knowledge needed.

This repo already has the building blocks (`nix/common-machine.nix` describes
exactly such a machine). To produce a portable image we would add a flake
output using `nixos-generators`, for example:

```nix
# conceptually:
packages.aarch64-linux.vm-image =
  nixos-generators.nixosGenerate {
    system = "aarch64-linux";
    modules = [ ./nix/common-machine.nix ];
    format = "qcow";          # or "utm" / "raw" / "iso"
  };
```

The client then boots the resulting `qcow2`/UTM bundle in UTM and the whole
thing comes up preconfigured.

Trade-off worth calling out: at that point the image **is** the product
environment — once we can generate a preconfigured bootable image, the client
largely stops needing the interactive dev VM at all. If the goal is only "let
the client see it running," Option C is the nicest hand-off. If the goal is the
client's *own* Linux machines, that is the production story below and no VM is
involved.

---

## What the end users actually need (production)

None of the above VM tooling ships to end users. On a real Linux box the
requirements are just:

- An X11 (or XWayland) desktop session.
- os-monitor running as a **root** service (for `/dev/input` + process
  termination), with `DISPLAY`/`XAUTHORITY` pointing at the user's session.
- The Ebb browser extension installed for website blocking.

Turning that into a clean installable package (systemd unit + session
detection + extension distribution) for common distros is follow-on work — see
the "Known limitations / future work" section of the PR.

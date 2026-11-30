# Shared NixOS machine configuration for both the interactive VM and the
# automated nixosTest: os-monitor running as a root service with a test
# blocklist and X11/XFCE. The automated test supplies its own fake blocking
# targets; the interactive VM adds real GUI apps in flake.nix.
{ pkgs }:

let
  os-monitor = import ./os-monitor.nix { inherit pkgs; };
in
{
  # X11 with XFCE (lighter than GNOME, more reliable in VMs).
  services.xserver.enable = true;
  services.xserver.displayManager.lightdm.enable = true;
  services.xserver.desktopManager.xfce.enable = true;

  environment.systemPackages = with pkgs; [
    os-monitor
  ];

  # Test blocklist, read by os-monitor from its working directory.
  environment.etc."os-monitor/blocklist.json".text = builtins.readFile ../blocklist.json;

  # Auto-start os-monitor as root (required for /dev/input access).
  #
  # The X11 focus backend and icon extraction call into Xlib, which needs a
  # DISPLAY and the X server's auth cookie. A bare root service has neither, so
  # without these it silently degrades to "Unknown display server" and focus
  # tracking cannot work. We point it at the autologin user's X session so
  # focus/icons work out of the box in the VM, no manual DISPLAY needed.
  systemd.services.os-monitor = {
    description = "OS Monitor - Activity and blocking service";
    wantedBy = [ "multi-user.target" ];
    after = [ "display-manager.service" ];
    serviceConfig = {
      ExecStart = "${os-monitor}/bin/os-monitor";
      Restart = "always";
      RestartSec = "5s";
      Environment = [
        "RUST_LOG=info"
        "DISPLAY=:0"
        "XAUTHORITY=/home/test/.Xauthority"
      ];
      User = "root";
      WorkingDirectory = "/etc/os-monitor";
    };
  };

  # Auto-login so an X session (and thus a window manager) is available.
  services.displayManager.autoLogin = {
    enable = true;
    user = "test";
  };

  users.users.test = {
    isNormalUser = true;
    extraGroups = [ "wheel" ];
    initialPassword = "test";
  };
  security.sudo.wheelNeedsPassword = false;

  system.stateVersion = "25.11";
}

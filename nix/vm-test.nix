# Automated, headless replacement for the manual VM smoke test.
#
# Boots a NixOS VM running os-monitor as a root service and asserts the core
# blocking capability that previously required a human to verify: a process
# matching the blocklist is terminated by os-monitor's periodic process sweep.
#
# App blocking is process-name based (see blocking::kill_blocked_processes),
# so it is display-server independent and does not need X. The blocked and
# control "apps" are plain `sleep` binaries exposed under process names
# `mousepad` (in blocklist.json) and `keepme` (not blocked), started as
# systemd services at boot so the test never races their launch.
#
# Focus tracking is intentionally NOT asserted here: the os-monitor service
# runs as a display-less root service, so its X focus backend cannot attach to
# a user session. Verifying focus events remains a manual/interactive check
# (see docs/testing.md).
#
# Run with: nix build .#checks.x86_64-linux.vm-blocking -L
{ pkgs }:

let
  # A long-lived process whose name (comm) is `name`. coreutils is a multicall
  # binary that dispatches on argv[0], so neither a symlink nor a copy named
  # `name` works (both are rejected as an unknown applet). Instead compile a
  # tiny C program that just calls sleep(3); its process name (comm) is `name`.
  fakeApp = name:
    pkgs.runCommandCC "fake-${name}" { } ''
      mkdir -p $out/bin
      cat > prog.c <<'EOF'
      #include <unistd.h>
      #include <stdlib.h>
      int main(int argc, char **argv) {
        unsigned long secs = argc > 1 ? strtoul(argv[1], 0, 10) : 3600;
        sleep(secs);
        return 0;
      }
      EOF
      $CC prog.c -o $out/bin/${name}
    '';

  mkFakeService = name: {
    wantedBy = [ "multi-user.target" ];
    serviceConfig = {
      ExecStart = "${fakeApp name}/bin/${name} 3600";
      # Do not resurrect a killed app; the test asserts it stays dead.
      Restart = "no";
    };
  };
in
pkgs.testers.runNixOSTest {
  name = "os-monitor-vm-blocking";

  nodes.machine =
    { ... }:
    {
      imports = [ (import ./common-machine.nix { inherit pkgs; }) ];

      virtualisation.memorySize = 2048;
      virtualisation.cores = 2;

      # mousepad is in blocklist.json; keepme is not.
      systemd.services.fake-mousepad = mkFakeService "mousepad";
      systemd.services.fake-keepme = mkFakeService "keepme";
    };

  testScript = ''
    start_all()

    # os-monitor must come up as a root service and begin blocking.
    machine.wait_for_unit("os-monitor.service")
    machine.wait_until_succeeds(
        "journalctl -u os-monitor.service | grep -q 'Linux blocking started'"
    )

    with subtest("blocked process is terminated"):
        machine.wait_until_succeeds(
            "journalctl -u os-monitor.service | grep -q 'Terminating blocked application'"
        )
        machine.wait_until_fails("pgrep -x mousepad")

    with subtest("non-blocked process is left alone"):
        machine.wait_until_succeeds("pgrep -x keepme")
        machine.sleep(5)
        machine.succeed("pgrep -x keepme")
  '';
}

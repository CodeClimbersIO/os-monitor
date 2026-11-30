{
  description = "OS Monitor - Cross-platform system monitoring";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      supportedSystems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
      forAllSystems = nixpkgs.lib.genAttrs supportedSystems;
    in
    {
      #
      # === VM for Testing ===
      # Run with: nix run .#vm-x11
      # Or use the `svm` alias in the dev shell
      #
      vmConfigurations = {
        x11 = nixpkgs.lib.nixosSystem {
          system = "x86_64-linux";
          modules = [
            (
              { pkgs, modulesPath, ... }:
              {
                imports = [
                  (modulesPath + "/virtualisation/qemu-vm.nix")
                  (import ./nix/common-machine.nix { inherit pkgs; })
                ];

                # VM settings
                virtualisation = {
                  memorySize = 4096; # 4GB RAM
                  cores = 4;
                  diskSize = 20480; # 20GB disk
                  forwardPorts = [
                    { from = "host"; host.port = 2222; guest.port = 22; }
                  ];
                };

                # Extra packages handy for interactive poking (the test VM
                # keeps a leaner set in nix/common-machine.nix).
                environment.systemPackages = with pkgs; [
                  vim
                  git
                  firefox
                  chromium # for loading the Ebb browser extension (website-blocking QA)
                  gnome-calculator
                ];

                networking = {
                  hostName = "nixos-x11-vm";
                  networkmanager.enable = true;
                };

                # Enable flakes + the unified `nix` CLI inside the VM so you can
                # run `nix run`, `nix-shell -p ...`, etc. while QA-testing.
                nix.settings.experimental-features = [ "nix-command" "flakes" ];

                # SSH for backup access
                services.openssh.enable = true;

                # Enable sound
                services.pulseaudio.enable = false;
                services.pipewire = {
                  enable = true;
                  alsa.enable = true;
                  pulse.enable = true;
                };
              }
            )
          ];
        };
      };

      # VM package
      packages.x86_64-linux = {
        vm-x11 = self.vmConfigurations.x11.config.system.build.vm;
      };

      #
      # === Automated VM test ===
      # Headless nixosTest: asserts app blocking + focus events with no human.
      # Run with: nix build .#checks.x86_64-linux.vm-blocking -L
      #
      checks.x86_64-linux = {
        vm-blocking = import ./nix/vm-test.nix {
          pkgs = nixpkgs.legacyPackages.x86_64-linux;
        };
      };

      #
      # === Dev Shell ===
      # Enter with: nix develop (or direnv allow)
      #
      devShells = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          isLinux = pkgs.stdenv.isLinux;
          isDarwin = pkgs.stdenv.isDarwin;
        in
        {
          default = pkgs.mkShell {
            nativeBuildInputs = with pkgs; [
              pkg-config
              clang
            ];

            buildInputs =
              with pkgs;
              [
                rustc
                cargo
                rustfmt
                clippy
                rust-analyzer
              ]
              ++ pkgs.lib.optionals isLinux [
                # X11 libs only needed on Linux
                xorg.libX11
                xorg.libXext
                xorg.libXcursor
                xorg.libXi
                xorg.libXrandr
                # System Chromium for the headless-browser E2E (Playwright's
                # bundled Chromium cannot resolve system libs on NixOS).
                chromium
              ]
              ++ pkgs.lib.optionals isDarwin [
                # macOS frameworks
                darwin.apple_sdk.frameworks.Cocoa
                darwin.apple_sdk.frameworks.Security
              ];

            LIBRARY_PATH = pkgs.lib.optionalString isLinux (
              pkgs.lib.makeLibraryPath [
                pkgs.xorg.libX11
                pkgs.xorg.libXext
                pkgs.xorg.libXcursor
                pkgs.xorg.libXi
                pkgs.xorg.libXrandr
              ]
            );

            shellHook = ''
              echo "Rust development environment loaded (${system})"
            '' + pkgs.lib.optionalString isDarwin ''
              echo "Note: VM testing requires Linux. Use a remote Linux machine or cloud VM."
            '';
          };
        }
      );
    };
}

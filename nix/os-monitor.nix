# os-monitor built from the current source tree.
# Shared by the interactive VM (`nix run .#vm-x11`) and the automated
# nixosTest (`checks.<system>.vm-blocking`).
{ pkgs }:

pkgs.rustPlatform.buildRustPackage {
  pname = "os-monitor";
  version = "0.4.9";
  src = ../.;

  cargoLock = {
    lockFile = ../Cargo.lock;
  };

  nativeBuildInputs = with pkgs; [
    pkg-config
    clang
  ];

  buildInputs = with pkgs; [
    xorg.libX11
    xorg.libXext
    xorg.libXcursor
    xorg.libXi
    xorg.libXrandr
  ];

  LIBRARY_PATH = pkgs.lib.makeLibraryPath [
    pkgs.xorg.libX11
    pkgs.xorg.libXext
    pkgs.xorg.libXcursor
    pkgs.xorg.libXi
    pkgs.xorg.libXrandr
  ];
}

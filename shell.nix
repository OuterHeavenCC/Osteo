# Environnement de développement pour NixOS : `nix-shell` puis `cargo run`.
#
# Iced charge les bibliothèques graphiques (Wayland, X11, Vulkan, OpenGL) au
# démarrage, sans lien à la compilation : sous NixOS il faut les rendre
# visibles via LD_LIBRARY_PATH.
{ pkgs ? import <nixpkgs> { } }:

let
  runtimeLibs = with pkgs; [
    wayland
    libxkbcommon
    vulkan-loader
    libGL
    libx11
    libxcursor
    libxi
    libxrandr
    # rfd (dialogues de fichiers) charge libdbus au moment d'ouvrir un
    # dialogue pour parler au portail xdg-desktop-portal.
    dbus
  ];
in
pkgs.mkShell {
  packages = with pkgs; [
    cargo
    rustc
    rustfmt
    clippy
    rust-analyzer
    pkg-config
  ];

  LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;
}

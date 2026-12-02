# Intégration au bureau Linux

- `osteo.desktop` : le lanceur (menu des applications). Son nom doit rester
  `osteo.desktop` : il correspond à l'identifiant de fenêtre défini dans
  `src/main.rs` (`APP_ID`), ce qui permet au bureau (Wayland surtout)
  d'associer la fenêtre à son icône.
- L'icône est `assets/osteo.svg` (et `assets/osteo.png`, 256 px).

Installation pour l'utilisateur courant, sans gestionnaire de paquets :

```sh
install -Dm755 target/release/osteo ~/.local/bin/osteo
install -Dm644 packaging/linux/osteo.desktop ~/.local/share/applications/osteo.desktop
install -Dm644 assets/osteo.svg ~/.local/share/icons/hicolor/scalable/apps/osteo.svg
```

Un paquet (Nix, AUR, .deb…) installe les mêmes fichiers sous `$out/share` ou
`/usr/share` au lieu de `~/.local/share`.

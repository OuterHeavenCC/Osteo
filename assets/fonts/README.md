# Polices

- `Inter-*.ttf` : police des PDF de factures (`src/pdf.rs`).
- `JetBrainsMonoNFP-*.ttf` : police de l'interface pour le thème « Néobrutaliste
  arrondi » (`src/theme.rs`, `FONTS`). Ce sont des sous-ensembles de
  *JetBrainsMono Nerd Font Propo* (paquet NixOS `nerd-fonts.jetbrains-mono` 3.5.0),
  réduits aux caractères latins et aux symboles dont Osteo a besoin (≈ 135 Ko au lieu
  de 2,5 Mo par graisse). Licence : `JetBrainsMono-LICENSE.txt` (SIL OFL 1.1).

## Refaire les sous-ensembles

```sh
D=$(dirname "$(fc-list | grep -m1 'JetBrainsMonoNerdFontPropo-Regular.ttf' | cut -d: -f1)")
nix-shell -p python3Packages.fonttools --run '
for w in Regular SemiBold Bold; do
  pyftsubset "'"$D"'/JetBrainsMonoNerdFontPropo-$w.ttf" \
    --unicodes="U+0020-007E,U+00A0-017F,U+2000-206F,U+20AC,U+2190-21FF,U+2500-25FF,U+2700-27BF" \
    --layout-features="*" --name-IDs="*" --name-languages="*" \
    --output-file="assets/fonts/JetBrainsMonoNFP-$w.ttf"
done'
```

`--name-IDs="*"` est indispensable : sans les noms typographiques (ID 16 et 17), le
semi-gras ne serait pas rattaché à la famille `JetBrainsMono Nerd Font Propo`.

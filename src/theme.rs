//! Les thèmes de l'application.
//!
//! Iced a sa propre notion de thème (`iced::Theme`), mais elle ne contient que
//! six couleurs. Nous avons besoin de plus de nuances (fond du menu, bordures,
//! texte secondaire…) et d'une **forme** (arrondis, épaisseur des bordures,
//! ombres) : chaque thème est donc décrit par une structure `Colors`, qui
//! contient aussi un `Shape`, et les styles de `ui/style.rs` piochent dedans.
//!
//! Six thèmes : Clair (par défaut), Néobrutaliste, Néobrutaliste arrondi,
//! Gruvbox, Nord et Catppuccin Mocha.
//!
//! Ajouter un thème = une constante `Colors`, une variante de `ThemeName`
//! (et ses branches dans `colors`, `code`, `label`). Le test de contraste en
//! bas de fichier vérifie automatiquement sa lisibilité.

use iced::font::Weight;
use iced::theme::Palette;
use iced::{Color, Font, Theme};

/// La forme des éléments : c'est elle qui distingue un style « doux »
/// (arrondi, bordures fines) d'un style néobrutaliste (angles droits,
/// bordures épaisses, ombres franches sans flou).
#[derive(Debug, Clone, Copy)]
pub struct Shape {
    /// Arrondi des cartes.
    pub radius: f32,
    /// Arrondi des boutons, champs et étiquettes.
    pub radius_small: f32,
    /// Épaisseur des bordures et séparateurs.
    pub border_width: f32,
    /// Décalage de l'ombre portée des cartes (0 = pas d'ombre).
    pub shadow_offset: f32,
    pub shadow: Color,
    /// Éléments actifs (menu, choix) cerclés d'une bordure franche.
    pub outlined: bool,
}

/// Formes douces : celles des thèmes Clair, Gruvbox, Nord, Catppuccin.
pub const SOFT: Shape = Shape {
    radius: 12.0,
    radius_small: 8.0,
    border_width: 1.0,
    shadow_offset: 0.0,
    shadow: Color::TRANSPARENT,
    outlined: false,
};

/// Formes néobrutalistes (maquette B).
pub const BRUTAL: Shape = Shape {
    radius: 0.0,
    radius_small: 0.0,
    border_width: 2.0,
    shadow_offset: 5.0,
    shadow: hex(0x111111),
    outlined: true,
};

/// Formes néobrutalistes arrondies : celles de la barre Quickshell du
/// mainteneur (palette « Brutal Latte ») — mêmes contours et ombres dures que
/// `BRUTAL`, mais avec des coins arrondis.
pub const BRUTAL_ROUNDED: Shape = Shape {
    radius: 12.0,
    radius_small: 8.0,
    border_width: 2.0,
    shadow_offset: 4.0,
    shadow: hex(0x1C1714),
    outlined: true,
};

/// Les couleurs d'un thème (« design tokens »), et sa forme.
#[derive(Debug, Clone, Copy)]
pub struct Colors {
    /// Fond général de la fenêtre.
    pub background: Color,
    /// Fond du menu latéral et des cartes.
    pub surface: Color,
    /// Fond légèrement teinté (liste des patients, zones secondaires).
    pub surface_alt: Color,
    /// Bordures et séparateurs.
    pub border: Color,
    /// Bordures des champs de saisie.
    pub input_border: Color,
    pub text: Color,
    /// Texte secondaire (dates, âges, aides).
    pub muted: Color,
    /// Couleur principale (boutons, onglet actif).
    pub accent: Color,
    /// Fond doux de la couleur principale (élément de menu actif).
    pub accent_soft: Color,
    /// Texte posé sur `accent_soft`.
    pub accent_text: Color,
    /// Fond du bouton principal survolé (texte `on_accent` dessus).
    pub accent_hover: Color,
    /// Texte posé sur `accent`.
    pub on_accent: Color,
    /// Bordure d'un champ qui a le focus clavier.
    pub focus: Color,
    /// Drapeaux rouges et alertes.
    pub danger: Color,
    pub danger_soft: Color,
    /// Fond neutre des pastilles (avatars, étiquettes).
    pub chip: Color,
    pub shape: Shape,
    /// Police de l'interface : `None` = police sans-serif du système ;
    /// `Some(famille)` = une police intégrée (voir `apply_font`).
    pub font: Option<&'static str>,
}

/// Transforme une couleur hexadécimale (0xRRGGBB) en `Color`.
///
/// `const fn` : la conversion se fait à la compilation, pas au lancement.
const fn hex(value: u32) -> Color {
    Color::from_rgb8((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

/// Le thème « Clair », celui de la maquette A.
pub const CLAIR: Colors = Colors {
    background: hex(0xF5F6F8),
    surface: hex(0xFFFFFF),
    surface_alt: hex(0xFBFBFC),
    border: hex(0xE4E7EC),
    input_border: hex(0xD0D5DD),
    text: hex(0x101828),
    muted: hex(0x5B6474),
    accent: hex(0x0E6B5C),
    accent_soft: hex(0xE6F2EF),
    accent_text: hex(0x0B4F44),
    accent_hover: hex(0x0B4F44),
    on_accent: hex(0xFFFFFF),
    focus: hex(0x0E6B5C),
    danger: hex(0x9A1C12),
    danger_soft: hex(0xFEF3F2),
    chip: hex(0xEEF0F3),
    shape: SOFT,
    font: None,
};

/// Néobrutaliste (maquette B) : crème, noir franc et jaune.
pub const NEOBRUTAL: Colors = Colors {
    background: hex(0xF3F0E8),
    surface: hex(0xFFFFFF),
    surface_alt: hex(0xFBF8F1),
    border: hex(0x111111),
    input_border: hex(0x111111),
    text: hex(0x111111),
    muted: hex(0x3D3D3D),
    accent: hex(0xFFD23F),
    accent_soft: hex(0xFFE58F),
    accent_text: hex(0x111111),
    accent_hover: hex(0xFFBF00),
    on_accent: hex(0x111111),
    focus: hex(0x2F5BFF),
    danger: hex(0xA4161A),
    danger_soft: hex(0xFFD9D6),
    chip: hex(0xF1EBDC),
    shape: BRUTAL,
    font: None,
};

/// Néobrutaliste arrondi : crème, encre et pastels de la palette « Brutal
/// Latte ». Le gris secondaire et le rouge sont plus foncés que dans
/// Quickshell, pour rester lisibles sur le crème (contraste ≥ 4,5:1).
pub const NEOBRUTAL_ROUNDED: Colors = Colors {
    background: hex(0xF1E6DA),
    surface: hex(0xFBF5EE),
    surface_alt: hex(0xF6EDE3),
    border: hex(0x1C1714),
    input_border: hex(0x1C1714),
    text: hex(0x1C1714),
    muted: hex(0x6F635B),
    accent: hex(0xFFB07C),
    accent_soft: hex(0xC6DBA0),
    accent_text: hex(0x1C1714),
    accent_hover: hex(0xFF9A5C),
    on_accent: hex(0x1C1714),
    focus: hex(0x4A7BBD),
    danger: hex(0xA8352C),
    danger_soft: hex(0xFFD9DC),
    chip: hex(0xE6D5C4),
    shape: BRUTAL_ROUNDED,
    font: Some(JETBRAINS),
};

/// Gruvbox (sombre) — palette de Pavel Pertsev.
pub const GRUVBOX: Colors = Colors {
    background: hex(0x282828),
    surface: hex(0x32302F),
    surface_alt: hex(0x2C2A29),
    border: hex(0x504945),
    input_border: hex(0x665C54),
    text: hex(0xEBDBB2),
    muted: hex(0xBDAE93),
    accent: hex(0xD79921),
    accent_soft: hex(0x4A4130),
    accent_text: hex(0xFABD2F),
    accent_hover: hex(0xFABD2F),
    on_accent: hex(0x282828),
    focus: hex(0xD79921),
    danger: hex(0xFF8A7A),
    danger_soft: hex(0x48302B),
    chip: hex(0x45403D),
    shape: SOFT,
    font: None,
};

/// Nord — palette d'Arctic Ice Studio.
pub const NORD: Colors = Colors {
    background: hex(0x2E3440),
    surface: hex(0x3B4252),
    surface_alt: hex(0x353B49),
    border: hex(0x434C5E),
    input_border: hex(0x4C566A),
    text: hex(0xECEFF4),
    muted: hex(0xC0C8D6),
    accent: hex(0x88C0D0),
    accent_soft: hex(0x3E5363),
    accent_text: hex(0xB4DDE8),
    accent_hover: hex(0xB4DDE8),
    on_accent: hex(0x2E3440),
    focus: hex(0x88C0D0),
    danger: hex(0xF0A0A6),
    danger_soft: hex(0x4F3F4A),
    chip: hex(0x434C5E),
    shape: SOFT,
    font: None,
};

/// Catppuccin Mocha — palette de la communauté Catppuccin.
pub const CATPPUCCIN_MOCHA: Colors = Colors {
    background: hex(0x181825),
    surface: hex(0x1E1E2E),
    surface_alt: hex(0x1B1B29),
    border: hex(0x313244),
    input_border: hex(0x45475A),
    text: hex(0xCDD6F4),
    muted: hex(0xA6ADC8),
    accent: hex(0xCBA6F7),
    accent_soft: hex(0x35294A),
    accent_text: hex(0xDDC6FA),
    accent_hover: hex(0xDDC6FA),
    on_accent: hex(0x1E1E2E),
    focus: hex(0xCBA6F7),
    danger: hex(0xF38BA8),
    danger_soft: hex(0x3E2535),
    chip: hex(0x313244),
    shape: SOFT,
    font: None,
};

/// Les thèmes disponibles, choisis dans les paramètres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeName {
    #[default]
    Clair,
    Neobrutal,
    NeobrutalRounded,
    Gruvbox,
    Nord,
    CatppuccinMocha,
}

impl ThemeName {
    pub const ALL: [ThemeName; 6] = [
        ThemeName::Clair,
        ThemeName::Neobrutal,
        ThemeName::NeobrutalRounded,
        ThemeName::Gruvbox,
        ThemeName::Nord,
        ThemeName::CatppuccinMocha,
    ];

    pub fn colors(self) -> &'static Colors {
        match self {
            ThemeName::Clair => &CLAIR,
            ThemeName::Neobrutal => &NEOBRUTAL,
            ThemeName::NeobrutalRounded => &NEOBRUTAL_ROUNDED,
            ThemeName::Gruvbox => &GRUVBOX,
            ThemeName::Nord => &NORD,
            ThemeName::CatppuccinMocha => &CATPPUCCIN_MOCHA,
        }
    }

    /// Le code enregistré dans les paramètres (stable, indépendant du libellé).
    pub fn code(self) -> &'static str {
        match self {
            ThemeName::Clair => "clair",
            ThemeName::Neobrutal => "neobrutal",
            ThemeName::NeobrutalRounded => "neobrutal-rounded",
            ThemeName::Gruvbox => "gruvbox",
            ThemeName::Nord => "nord",
            ThemeName::CatppuccinMocha => "catppuccin-mocha",
        }
    }

    /// Thème inconnu (paramètres d'une version future, par exemple) : défaut.
    pub fn from_code(code: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|t| t.code() == code)
            .unwrap_or_default()
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeName::Clair => "Clair (par défaut)",
            ThemeName::Neobrutal => "Néobrutaliste",
            ThemeName::NeobrutalRounded => "Néobrutaliste arrondi",
            ThemeName::Gruvbox => "Gruvbox",
            ThemeName::Nord => "Nord",
            ThemeName::CatppuccinMocha => "Catppuccin Mocha",
        }
    }

    /// Le thème Iced correspondant, utilisé par les widgets que l'on ne
    /// stylise pas nous-mêmes (barres de défilement, cases à cocher…).
    pub fn iced_theme(self) -> Theme {
        let c = self.colors();
        Theme::custom(
            self.label(),
            Palette {
                background: c.background,
                text: c.text,
                primary: c.accent,
                success: c.accent,
                warning: hex(0xB4531A),
                danger: c.danger,
            },
        )
    }
}

/// `Display` permet d'afficher le thème dans un menu déroulant (`pick_list`
/// a besoin de `ToString`, que `Display` fournit automatiquement).
impl std::fmt::Display for ThemeName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// Famille de la police intégrée du thème « Néobrutaliste arrondi » (celle de
/// Quickshell), telle que déclarée dans les fichiers de `assets/fonts/`.
pub const JETBRAINS: &str = "JetBrainsMono Nerd Font Propo";

/// Les trois graisses de la police intégrée (regular, semi-gras, gras),
/// chargées au démarrage par `main.rs`. Ce sont des sous-ensembles : voir
/// `assets/fonts/README.md`.
pub const FONTS: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/JetBrainsMonoNFP-Regular.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMonoNFP-SemiBold.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMonoNFP-Bold.ttf"),
];

/// Applique la police du thème à toute l'interface.
///
/// Tous nos textes utilisent la famille générique *sans-serif*
/// (`Font::DEFAULT`, et `SEMIBOLD`/`BOLD` qui en dérivent). Iced fixe sa
/// police par défaut au démarrage, mais sa base de polices (fontdb, partagée
/// et globale) dit quelle vraie police se cache derrière *sans-serif* : on
/// change cette correspondance, au lieu de passer une police à chacun des
/// centaines de widgets.
///
/// Iced ne remet un texte en forme que si la « version » de sa base de
/// polices a changé, et cette version n'augmente qu'au chargement d'une
/// police : on « charge » donc des octets vides, qui n'ajoutent rien mais
/// font avancer la version. ⚠ Ce mécanisme dépend d'Iced 0.14 : à revérifier
/// lors d'une montée de version.
pub fn apply_font(theme: ThemeName) {
    use iced::advanced::graphics::text::cosmic_text::fontdb::Family;
    use iced::advanced::graphics::text::font_system;
    use std::borrow::Cow;
    use std::sync::OnceLock;

    // La police sans-serif du système, mémorisée au premier appel pour
    // pouvoir y revenir.
    static SYSTEM: OnceLock<String> = OnceLock::new();

    let Ok(mut fonts) = font_system().write() else {
        return;
    };
    let current = fonts.raw().db().family_name(&Family::SansSerif).to_string();
    let system = SYSTEM.get_or_init(|| current.clone());
    let wanted = theme.colors().font.unwrap_or(system.as_str());
    if current == wanted {
        return;
    }
    // `db_mut` vide aussi le cache de correspondances de cosmic-text.
    fonts.raw().db_mut().set_sans_serif_family(wanted);
    fonts.load_font(Cow::Owned(Vec::new()));
}

/// Graisses de police réutilisables.
pub const SEMIBOLD: Font = Font {
    weight: Weight::Semibold,
    ..Font::DEFAULT
};
pub const BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Luminance relative d'une couleur (définition WCAG 2).
    fn luminance(c: Color) -> f32 {
        let channel = |v: f32| {
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
    }

    /// Rapport de contraste entre deux couleurs, de 1:1 à 21:1.
    fn contrast(a: Color, b: Color) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn le_calcul_de_contraste_est_juste() {
        // Valeur de référence WCAG : noir sur blanc = 21:1.
        assert!((contrast(Color::BLACK, Color::WHITE) - 21.0).abs() < 0.01);
    }

    #[test]
    fn chaque_theme_est_lisible() {
        for theme in ThemeName::ALL {
            let c = theme.colors();
            // (texte, fond, où on les trouve) — minimum WCAG AA : 4,5:1.
            let pairs = [
                (c.text, c.background, "texte sur fond"),
                (c.text, c.surface, "texte sur carte"),
                (c.text, c.surface_alt, "texte sur fond secondaire"),
                (c.muted, c.surface, "texte secondaire sur carte"),
                (c.muted, c.surface_alt, "texte secondaire sur liste"),
                (c.on_accent, c.accent, "bouton principal"),
                (c.on_accent, c.accent_hover, "bouton principal survolé"),
                (c.accent_text, c.accent_soft, "menu actif"),
                (c.accent_text, c.surface, "texte d'accent sur carte"),
                (c.danger, c.danger_soft, "alerte"),
                (c.danger, c.surface, "erreur sur carte"),
                (c.text, c.chip, "pastille"),
            ];
            for (fg, bg, usage) in pairs {
                let ratio = contrast(fg, bg);
                assert!(
                    ratio >= 4.5,
                    "{} : {usage} trop peu contrasté ({ratio:.2}:1)",
                    theme.label()
                );
            }
            // Indicateur de focus : 3:1 suffit pour un élément non textuel.
            let ratio = contrast(c.focus, c.surface);
            assert!(
                ratio >= 3.0,
                "{} : focus peu visible ({ratio:.2}:1)",
                theme.label()
            );
        }
    }

    #[test]
    fn forme_neobrutaliste_arrondie() {
        let c = ThemeName::NeobrutalRounded.colors();
        assert_eq!(c.shape.radius, 12.0);
        assert_eq!(c.shape.radius_small, 8.0);
        assert_eq!(c.shape.border_width, 2.0);
        assert_eq!(c.shape.shadow_offset, 4.0);
        assert_eq!(c.shape.shadow, hex(0x1C1714));
        assert!(c.shape.outlined);
        assert_eq!(c.font, Some(JETBRAINS));
        for theme in ThemeName::ALL {
            if theme != ThemeName::NeobrutalRounded {
                assert_eq!(theme.colors().font, None, "{}", theme.label());
            }
        }
    }

    #[test]
    fn polices_integrees_lisibles() {
        use iced::advanced::graphics::text::cosmic_text::fontdb;
        let mut weights = Vec::new();
        for bytes in FONTS {
            assert!(bytes.len() < 200_000, "sous-ensemble trop gros");
            let mut db = fontdb::Database::new();
            db.load_font_data(bytes.to_vec());
            let face = db.faces().next().expect("police lisible");
            assert!(
                face.families.iter().any(|(name, _)| name == JETBRAINS),
                "{:?}",
                face.families
            );
            weights.push(face.weight.0);
        }
        assert_eq!(weights, [400, 600, 700]);
    }

    /// Seul test qui touche la base de polices globale d'Iced (research R4) :
    /// il la remet dans son état d'origine en finissant.
    #[test]
    fn apply_font_redirige_sans_serif() {
        use iced::advanced::graphics::text::cosmic_text::fontdb::Family;
        use iced::advanced::graphics::text::font_system;
        let sans_serif = || {
            let mut fonts = font_system().write().unwrap();
            fonts.raw().db().family_name(&Family::SansSerif).to_string()
        };
        let version = || font_system().read().unwrap().version();

        apply_font(ThemeName::Clair);
        let system = sans_serif();
        assert_ne!(system, JETBRAINS);

        let before = version();
        apply_font(ThemeName::NeobrutalRounded);
        assert_eq!(sans_serif(), JETBRAINS);
        assert!(version() > before, "les textes seront remis en forme");

        apply_font(ThemeName::Nord);
        assert_eq!(sans_serif(), system, "retour à la police du système");
    }

    #[test]
    fn codes_aller_retour() {
        for theme in ThemeName::ALL {
            assert_eq!(ThemeName::from_code(theme.code()), theme);
        }
        assert_eq!(ThemeName::from_code("inconnu"), ThemeName::Clair);
    }
}

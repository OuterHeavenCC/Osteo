//! Les thèmes de l'application.
//!
//! Iced a sa propre notion de thème (`iced::Theme`), mais elle ne contient que
//! six couleurs. Nous avons besoin de plus de nuances (fond du menu, bordures,
//! texte secondaire…) et d'une **forme** (arrondis, épaisseur des bordures) :
//! chaque thème est donc décrit par une structure `Colors`, qui contient aussi
//! un `Shape`, et les styles de `ui/style.rs` piochent dedans.
//!
//! Cinq thèmes : Clair (par défaut), Gruvbox, Nord, Catppuccin Latte et
//! Catppuccin Mocha.
//!
//! Ajouter un thème = une constante `Colors`, une variante de `ThemeName`
//! (et ses branches dans `colors`, `code`, `label`). Le test de contraste en
//! bas de fichier vérifie automatiquement sa lisibilité.

use iced::font::Weight;
use iced::theme::Palette;
use iced::{Color, Font, Theme};

/// La forme des éléments : arrondis et épaisseur des bordures. Les styles
/// la lisent toujours ici plutôt que d'écrire des valeurs en dur.
#[derive(Debug, Clone, Copy)]
pub struct Shape {
    /// Arrondi des cartes.
    pub radius: f32,
    /// Arrondi des boutons, champs et étiquettes.
    pub radius_small: f32,
    /// Épaisseur des bordures et séparateurs.
    pub border_width: f32,
}

/// Formes douces, communes à tous les thèmes.
pub const SOFT: Shape = Shape {
    radius: 12.0,
    radius_small: 8.0,
    border_width: 1.0,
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
    /// Mise en garde moins grave qu'une alerte (drapeau rouge « avis médical »).
    pub warning: Color,
    pub warning_soft: Color,
    /// Fond neutre des pastilles (avatars, étiquettes).
    pub chip: Color,
    pub shape: Shape,
}

/// Les pastilles des drapeaux (rouge, orange, jaune, bleu, noir).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagDot {
    Red,
    Orange,
    Yellow,
    Blue,
    Black,
}

impl Colors {
    /// Thème sombre ? On le déduit de la luminosité du fond, ce qui évite
    /// d'ajouter un réglage à chaque thème.
    pub fn is_dark(&self) -> bool {
        let b = self.background;
        0.2126 * b.r + 0.7152 * b.g + 0.0722 * b.b < 0.5
    }

    /// La couleur d'une pastille de drapeau, un peu plus vive en thème
    /// sombre pour rester lisible.
    pub fn flag_dot(&self, dot: FlagDot) -> Color {
        let dark = self.is_dark();
        match (dot, dark) {
            (FlagDot::Red, false) => hex(0xC8281C),
            (FlagDot::Red, true) => hex(0xEF5A4C),
            (FlagDot::Orange, false) => hex(0xE07B12),
            (FlagDot::Orange, true) => hex(0xF29A3F),
            (FlagDot::Yellow, false) => hex(0xE7B416),
            (FlagDot::Yellow, true) => hex(0xF0C93E),
            (FlagDot::Blue, false) => hex(0x2F6FD0),
            (FlagDot::Blue, true) => hex(0x5B93E8),
            (FlagDot::Black, false) => hex(0x1D2229),
            (FlagDot::Black, true) => hex(0x05070A),
        }
    }

    /// Le liseré autour des pastilles : sans lui, la pastille noire
    /// disparaîtrait sur un fond sombre.
    pub fn flag_ring(&self) -> Color {
        if self.is_dark() {
            Color::from_rgba8(255, 255, 255, 0.45)
        } else {
            Color::from_rgba8(16, 24, 40, 0.18)
        }
    }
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
    warning: hex(0x8A4B00),
    warning_soft: hex(0xFFF4E0),
    chip: hex(0xEEF0F3),
    shape: SOFT,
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
    warning: hex(0xFE8019),
    warning_soft: hex(0x4A3424),
    chip: hex(0x45403D),
    shape: SOFT,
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
    warning: hex(0xEBCB8B),
    warning_soft: hex(0x4C4A42),
    chip: hex(0x434C5E),
    shape: SOFT,
};

/// Catppuccin Latte — pendant clair de Mocha, même accent mauve.
/// Le texte secondaire prend subtext1 (subtext0 est trop pâle), et le mauve
/// du texte d'accent comme le rouge sont assombris : sans cela, ils
/// n'atteindraient pas le contraste de 4,5:1 sur leurs fonds clairs.
pub const CATPPUCCIN_LATTE: Colors = Colors {
    background: hex(0xE6E9EF),
    surface: hex(0xEFF1F5),
    surface_alt: hex(0xEAEDF2),
    border: hex(0xCCD0DA),
    input_border: hex(0xBCC0CC),
    text: hex(0x4C4F69),
    muted: hex(0x5C5F77),
    accent: hex(0x8839EF),
    accent_soft: hex(0xE8DCFB),
    accent_text: hex(0x6B21C8),
    accent_hover: hex(0x7028D8),
    on_accent: hex(0xEFF1F5),
    focus: hex(0x8839EF),
    danger: hex(0xB80D32),
    danger_soft: hex(0xF6DCE2),
    warning: hex(0x9A4300),
    warning_soft: hex(0xFBE4D2),
    chip: hex(0xDCE0E8),
    shape: SOFT,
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
    warning: hex(0xFAB387),
    warning_soft: hex(0x3E2F2A),
    chip: hex(0x313244),
    shape: SOFT,
};

/// Les thèmes disponibles, choisis dans les paramètres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeName {
    #[default]
    Clair,
    Gruvbox,
    Nord,
    CatppuccinLatte,
    CatppuccinMocha,
}

impl ThemeName {
    pub const ALL: [ThemeName; 5] = [
        ThemeName::Clair,
        ThemeName::Gruvbox,
        ThemeName::Nord,
        ThemeName::CatppuccinLatte,
        ThemeName::CatppuccinMocha,
    ];

    pub fn colors(self) -> &'static Colors {
        match self {
            ThemeName::Clair => &CLAIR,
            ThemeName::Gruvbox => &GRUVBOX,
            ThemeName::Nord => &NORD,
            ThemeName::CatppuccinLatte => &CATPPUCCIN_LATTE,
            ThemeName::CatppuccinMocha => &CATPPUCCIN_MOCHA,
        }
    }

    /// Le code enregistré dans les paramètres (stable, indépendant du libellé).
    pub fn code(self) -> &'static str {
        match self {
            ThemeName::Clair => "clair",
            ThemeName::Gruvbox => "gruvbox",
            ThemeName::Nord => "nord",
            ThemeName::CatppuccinLatte => "catppuccin-latte",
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
            ThemeName::Gruvbox => "Gruvbox",
            ThemeName::Nord => "Nord",
            ThemeName::CatppuccinLatte => "Catppuccin Latte",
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
                warning: c.warning,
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
    fn themes_sombres_et_pastilles() {
        let dark: Vec<bool> = ThemeName::ALL.map(|t| t.colors().is_dark()).to_vec();
        assert_eq!(dark, [false, true, true, false, true]);
        let dots = [
            FlagDot::Red,
            FlagDot::Orange,
            FlagDot::Yellow,
            FlagDot::Blue,
            FlagDot::Black,
        ];
        for theme in ThemeName::ALL {
            let c = theme.colors();
            // Cinq teintes bien distinctes deux à deux (distance entre les
            // couleurs, pas contraste : orange et jaune ont une luminosité
            // voisine mais se distinguent par la teinte).
            for (i, a) in dots.iter().enumerate() {
                for b in &dots[i + 1..] {
                    let (x, y) = (c.flag_dot(*a), c.flag_dot(*b));
                    let distance =
                        ((x.r - y.r).powi(2) + (x.g - y.g).powi(2) + (x.b - y.b).powi(2)).sqrt();
                    assert!(distance > 0.15, "{theme:?} : {a:?} / {b:?}");
                }
            }
            // Le liseré se détache du fond de la carte.
            let ring = c.flag_ring();
            assert!(ring.a > 0.0);
        }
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
                (c.warning, c.warning_soft, "mise en garde"),
                (c.warning, c.surface, "mise en garde sur carte"),
                (c.text, c.chip, "pastille"),
                // Bulle du menu réduit ; les icônes du menu reprennent les
                // couleurs de texte de `nav_item` (paires déjà listées).
                (c.text, c.surface, "bulle d'aide"),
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
    fn liste_des_themes() {
        use ThemeName::*;
        assert_eq!(
            ThemeName::ALL,
            [Clair, Gruvbox, Nord, CatppuccinLatte, CatppuccinMocha]
        );
    }

    /// Un profil enregistré avec un thème retiré s'affiche en Clair.
    #[test]
    fn theme_retire_donne_clair() {
        assert_eq!(ThemeName::from_code("neobrutal"), ThemeName::Clair);
        assert_eq!(ThemeName::from_code("neobrutal-rounded"), ThemeName::Clair);
    }

    #[test]
    fn codes_aller_retour() {
        for theme in ThemeName::ALL {
            assert_eq!(ThemeName::from_code(theme.code()), theme);
        }
        assert_eq!(ThemeName::from_code("inconnu"), ThemeName::Clair);
    }
}

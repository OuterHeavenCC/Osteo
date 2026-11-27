//! Les thèmes de l'application.
//!
//! Iced a sa propre notion de thème (`iced::Theme`), mais elle ne contient que
//! six couleurs. Nous avons besoin de plus de nuances (fond du menu, bordures,
//! texte secondaire…) : chaque thème est donc décrit par une structure
//! `Colors`, et les styles de `ui/style.rs` piochent dedans.
//!
//! Ajouter un thème = ajouter une variante à `ThemeName` et une constante
//! `Colors`.

use iced::font::Weight;
use iced::theme::Palette;
use iced::{Color, Font, Theme};

/// Les couleurs d'un thème (« design tokens »).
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
    /// Texte posé sur `accent`.
    pub on_accent: Color,
    /// Drapeaux rouges et alertes.
    pub danger: Color,
    pub danger_soft: Color,
    /// Fond neutre des pastilles (avatars, étiquettes).
    pub chip: Color,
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
    on_accent: hex(0xFFFFFF),
    danger: hex(0x9A1C12),
    danger_soft: hex(0xFEF3F2),
    chip: hex(0xEEF0F3),
};

/// Le nom des thèmes disponibles (sera choisi dans les paramètres).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeName {
    #[default]
    Clair,
}

impl ThemeName {
    pub fn colors(self) -> &'static Colors {
        match self {
            ThemeName::Clair => &CLAIR,
        }
    }

    /// Le thème Iced correspondant, utilisé par les widgets que l'on ne
    /// stylise pas nous-mêmes (barres de défilement, sélection de texte…).
    pub fn iced_theme(self) -> Theme {
        let c = self.colors();
        Theme::custom(
            "Clair",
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

/// Graisses de police réutilisables.
pub const SEMIBOLD: Font = Font {
    weight: Weight::Semibold,
    ..Font::DEFAULT
};
pub const BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};

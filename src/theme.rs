//! Les thèmes de l'application.
//!
//! Iced a sa propre notion de thème (`iced::Theme`), mais elle ne contient que
//! six couleurs. Nous avons besoin de plus de nuances (fond du menu, bordures,
//! texte secondaire…) et d'une **forme** (arrondis, épaisseur des bordures) :
//! chaque thème est donc décrit par une structure `Colors`, qui contient aussi
//! un `Shape`, et les styles de `ui/style.rs` piochent dedans.
//!
//! Treize thèmes : Clair (par défaut) et son pendant Sombre, puis
//! Catppuccin Latte et Mocha, Dracula, Everforest, Gruvbox clair et sombre,
//! Kanagawa, Nord, Rosé Pine Dawn et Moon, Tokyo Night.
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

/// Le thème « Sombre », pendant de Clair : mêmes gris bleutés, même accent
/// sarcelle, éclairci pour rester lisible sur fond sombre.
pub const SOMBRE: Colors = Colors {
    background: hex(0x111418),
    surface: hex(0x181C21),
    surface_alt: hex(0x15191D),
    border: hex(0x2A3038),
    input_border: hex(0x3A424D),
    text: hex(0xE6E9EE),
    muted: hex(0xA3ACB9),
    accent: hex(0x2FA58E),
    accent_soft: hex(0x143A34),
    accent_text: hex(0x6FD3BF),
    accent_hover: hex(0x46BBA3),
    on_accent: hex(0x0B1412),
    focus: hex(0x2FA58E),
    danger: hex(0xF28B82),
    danger_soft: hex(0x3A1F1D),
    warning: hex(0xF2B55C),
    warning_soft: hex(0x3A2C17),
    chip: hex(0x252A31),
    shape: SOFT,
};

/// Rosé Pine Dawn — palette de la communauté Rosé Pine (variante claire).
/// Même accent iris que Moon. Le texte secondaire, l'iris du bouton, le rouge
/// (love) et le doré (gold) sont assombris dans leur teinte : sinon, ils
/// n'atteindraient pas 4,5:1 sur les fonds clairs.
pub const ROSE_PINE_DAWN: Colors = Colors {
    background: hex(0xF2E9E1),
    surface: hex(0xFFFAF3),
    surface_alt: hex(0xFAF4ED),
    border: hex(0xDFDAD9),
    input_border: hex(0xCECACD),
    text: hex(0x575279),
    muted: hex(0x6E6A86),
    accent: hex(0x7A63A0),
    accent_soft: hex(0xE9E1F0),
    accent_text: hex(0x5F4A85),
    accent_hover: hex(0x6A5491),
    on_accent: hex(0xFFFAF3),
    focus: hex(0x907AA9),
    danger: hex(0xA8475F),
    danger_soft: hex(0xF6E4E6),
    warning: hex(0x935A12),
    warning_soft: hex(0xF8EAD5),
    chip: hex(0xF4EDE8),
    shape: SOFT,
};

/// Rosé Pine Moon — palette de la communauté Rosé Pine (variante sombre).
/// Le texte secondaire (subtle) est un peu éclairci pour atteindre 4,5:1.
pub const ROSE_PINE_MOON: Colors = Colors {
    background: hex(0x232136),
    surface: hex(0x2A273F),
    surface_alt: hex(0x26243A),
    border: hex(0x393552),
    input_border: hex(0x44415A),
    text: hex(0xE0DEF4),
    muted: hex(0x9A96B4),
    accent: hex(0xC4A7E7),
    accent_soft: hex(0x3D3557),
    accent_text: hex(0xD9C6F0),
    accent_hover: hex(0xD9C6F0),
    on_accent: hex(0x232136),
    focus: hex(0xC4A7E7),
    danger: hex(0xEB6F92),
    danger_soft: hex(0x3A2536),
    warning: hex(0xF6C177),
    warning_soft: hex(0x463C35),
    chip: hex(0x393552),
    shape: SOFT,
};

/// Kanagawa (variante Wave) — palette de Tommaso Laurenzi.
pub const KANAGAWA: Colors = Colors {
    background: hex(0x1A1A22),
    surface: hex(0x1F1F28),
    surface_alt: hex(0x1C1C24),
    border: hex(0x2A2A37),
    input_border: hex(0x363646),
    text: hex(0xDCD7BA),
    muted: hex(0xC8C093),
    accent: hex(0x7E9CD8),
    accent_soft: hex(0x223249),
    accent_text: hex(0x9CB4E3),
    accent_hover: hex(0x9CB4E3),
    on_accent: hex(0x1F1F28),
    focus: hex(0x7E9CD8),
    danger: hex(0xFF5D62),
    danger_soft: hex(0x43242B),
    warning: hex(0xFF9E3B),
    warning_soft: hex(0x43311F),
    chip: hex(0x2A2A37),
    shape: SOFT,
};

/// Dracula — palette de Zeno Rocha. Le commentaire officiel (6272A4) est
/// trop sombre pour du texte secondaire : on l'éclaircit ; le rouge aussi.
pub const DRACULA: Colors = Colors {
    background: hex(0x21222C),
    surface: hex(0x282A36),
    surface_alt: hex(0x252630),
    border: hex(0x44475A),
    input_border: hex(0x6272A4),
    text: hex(0xF8F8F2),
    muted: hex(0xC8CBDB),
    accent: hex(0xBD93F9),
    accent_soft: hex(0x3F3557),
    accent_text: hex(0xD6BCFB),
    accent_hover: hex(0xD6BCFB),
    on_accent: hex(0x282A36),
    focus: hex(0xBD93F9),
    danger: hex(0xFF6E6E),
    danger_soft: hex(0x4A2A33),
    warning: hex(0xFFB86C),
    warning_soft: hex(0x4A3A2C),
    chip: hex(0x44475A),
    shape: SOFT,
};

/// Tokyo Night (variante Night) — palette d'Enkia.
pub const TOKYO_NIGHT: Colors = Colors {
    background: hex(0x16161E),
    surface: hex(0x1A1B26),
    surface_alt: hex(0x181820),
    border: hex(0x292E42),
    input_border: hex(0x3B4261),
    text: hex(0xC0CAF5),
    muted: hex(0xA9B1D6),
    accent: hex(0x7AA2F7),
    accent_soft: hex(0x283350),
    accent_text: hex(0xA4C0FA),
    accent_hover: hex(0xA4C0FA),
    on_accent: hex(0x1A1B26),
    focus: hex(0x7AA2F7),
    danger: hex(0xF7768E),
    danger_soft: hex(0x3F2533),
    warning: hex(0xFF9E64),
    warning_soft: hex(0x3F2E27),
    chip: hex(0x292E42),
    shape: SOFT,
};

/// Everforest (sombre, contraste moyen) — palette de Sainnhe Park.
/// Les fonds rouge et jaune officiels sont assombris pour que le texte
/// d'alerte posé dessus atteigne 4,5:1.
pub const EVERFOREST: Colors = Colors {
    background: hex(0x232A2E),
    surface: hex(0x2D353B),
    surface_alt: hex(0x293034),
    border: hex(0x3D484D),
    input_border: hex(0x475258),
    text: hex(0xD3C6AA),
    muted: hex(0x9DA9A0),
    accent: hex(0xA7C080),
    accent_soft: hex(0x425047),
    accent_text: hex(0xC3D6A3),
    accent_hover: hex(0xBFD39E),
    on_accent: hex(0x2D353B),
    focus: hex(0xA7C080),
    danger: hex(0xE67E80),
    danger_soft: hex(0x3D3033),
    warning: hex(0xE69875),
    warning_soft: hex(0x3B3630),
    chip: hex(0x3D484D),
    shape: SOFT,
};

/// Gruvbox clair (contraste moyen) — pendant du Gruvbox sombre, même accent
/// jaune, assombri pour porter un texte clair à 4,5:1.
pub const GRUVBOX_LIGHT: Colors = Colors {
    background: hex(0xF2E5BC),
    surface: hex(0xFBF1C7),
    surface_alt: hex(0xF7EBC2),
    border: hex(0xD5C4A1),
    input_border: hex(0xBDAE93),
    text: hex(0x3C3836),
    muted: hex(0x665C54),
    accent: hex(0x8F5A0E),
    accent_soft: hex(0xF2DFAE),
    accent_text: hex(0x7A4B08),
    accent_hover: hex(0x7A4B08),
    on_accent: hex(0xFBF1C7),
    focus: hex(0x8F5A0E),
    danger: hex(0x9D0006),
    danger_soft: hex(0xF5D5C3),
    warning: hex(0xAF3A03),
    warning_soft: hex(0xF6DDB9),
    chip: hex(0xEBDBB2),
    shape: SOFT,
};

/// Les thèmes disponibles, choisis dans les paramètres. L'ordre est celui
/// du menu : Clair et Sombre d'abord, puis les familles par ordre
/// alphabétique, variante claire avant la sombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ThemeName {
    #[default]
    Clair,
    Sombre,
    CatppuccinLatte,
    CatppuccinMocha,
    Dracula,
    Everforest,
    GruvboxLight,
    Gruvbox,
    Kanagawa,
    Nord,
    RosePineDawn,
    RosePineMoon,
    TokyoNight,
}

impl ThemeName {
    pub const ALL: [ThemeName; 13] = [
        ThemeName::Clair,
        ThemeName::Sombre,
        ThemeName::CatppuccinLatte,
        ThemeName::CatppuccinMocha,
        ThemeName::Dracula,
        ThemeName::Everforest,
        ThemeName::GruvboxLight,
        ThemeName::Gruvbox,
        ThemeName::Kanagawa,
        ThemeName::Nord,
        ThemeName::RosePineDawn,
        ThemeName::RosePineMoon,
        ThemeName::TokyoNight,
    ];

    pub fn colors(self) -> &'static Colors {
        match self {
            ThemeName::Clair => &CLAIR,
            ThemeName::Sombre => &SOMBRE,
            ThemeName::CatppuccinLatte => &CATPPUCCIN_LATTE,
            ThemeName::CatppuccinMocha => &CATPPUCCIN_MOCHA,
            ThemeName::Dracula => &DRACULA,
            ThemeName::Everforest => &EVERFOREST,
            ThemeName::GruvboxLight => &GRUVBOX_LIGHT,
            ThemeName::Gruvbox => &GRUVBOX,
            ThemeName::Kanagawa => &KANAGAWA,
            ThemeName::Nord => &NORD,
            ThemeName::RosePineDawn => &ROSE_PINE_DAWN,
            ThemeName::RosePineMoon => &ROSE_PINE_MOON,
            ThemeName::TokyoNight => &TOKYO_NIGHT,
        }
    }

    /// Le code enregistré dans les paramètres (stable, indépendant du libellé :
    /// « gruvbox » s'affiche « Gruvbox sombre » mais garde son code).
    pub fn code(self) -> &'static str {
        match self {
            ThemeName::Clair => "clair",
            ThemeName::Sombre => "sombre",
            ThemeName::CatppuccinLatte => "catppuccin-latte",
            ThemeName::CatppuccinMocha => "catppuccin-mocha",
            ThemeName::Dracula => "dracula",
            ThemeName::Everforest => "everforest",
            ThemeName::GruvboxLight => "gruvbox-light",
            ThemeName::Gruvbox => "gruvbox",
            ThemeName::Kanagawa => "kanagawa",
            ThemeName::Nord => "nord",
            ThemeName::RosePineDawn => "rose-pine-dawn",
            ThemeName::RosePineMoon => "rose-pine-moon",
            ThemeName::TokyoNight => "tokyo-night",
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
            ThemeName::Sombre => "Sombre",
            ThemeName::CatppuccinLatte => "Catppuccin Latte",
            ThemeName::CatppuccinMocha => "Catppuccin Mocha",
            ThemeName::Dracula => "Dracula",
            ThemeName::Everforest => "Everforest",
            ThemeName::GruvboxLight => "Gruvbox clair",
            ThemeName::Gruvbox => "Gruvbox sombre",
            ThemeName::Kanagawa => "Kanagawa",
            ThemeName::Nord => "Nord",
            ThemeName::RosePineDawn => "Rosé Pine Dawn",
            ThemeName::RosePineMoon => "Rosé Pine Moon",
            ThemeName::TokyoNight => "Tokyo Night",
        }
    }
}

/// Le thème Iced correspondant à une palette (y compris une palette
/// intermédiaire pendant un fondu de thème), utilisé par les widgets que
/// l'on ne stylise pas nous-mêmes (barres de défilement, cases à cocher…).
pub fn iced_theme_for(c: &Colors, name: &str) -> Theme {
    Theme::custom(
        name.to_string(),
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

// ───────────────────────── Fondu entre deux thèmes ─────────────────────────

/// Nombre de palettes intermédiaires d'un fondu de thème (un pas toutes les
/// ~19 ms pour un fondu de 300 ms : invisible à l'œil).
pub const THEME_STEPS: u8 = 16;

/// Nombre maximal de palettes intermédiaires gardées en mémoire. Au-delà,
/// les changements de thème deviennent instantanés.
const BLEND_CACHE_MAX: usize = 4096;

/// Luminance relative d'une couleur (définition WCAG 2).
fn luminance(c: Color) -> f32 {
    0.2126 * to_linear(c.r) + 0.7152 * to_linear(c.g) + 0.0722 * to_linear(c.b)
}

/// Rapport de contraste entre deux couleurs, de 1:1 à 21:1.
fn contrast(a: Color, b: Color) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// sRGB → lumière linéaire (une composante).
fn to_linear(v: f32) -> f32 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Lumière linéaire → sRGB (une composante).
fn to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// Mélange de deux couleurs, en lumière linéaire : le milieu d'un blanc et
/// d'un noir est alors un gris clair (moitié de la lumière), sur lequel le
/// texte foncé reste lisible. Exact aux extrémités (`t = 0` donne `a`,
/// `t = 1` donne `b`).
fn mix(a: Color, b: Color, t: f32) -> Color {
    if t <= 0.0 {
        return a;
    }
    if t >= 1.0 {
        return b;
    }
    let ch = |x: f32, y: f32| to_srgb(to_linear(x) * (1.0 - t) + to_linear(y) * t);
    Color {
        r: ch(a.r, b.r),
        g: ch(a.g, b.g),
        b: ch(a.b, b.b),
        a: a.a * (1.0 - t) + b.a * t,
    }
}

/// Mélange de deux palettes : `t = 0` donne `a`, `t = 1` donne `b`. Chaque
/// couleur est mélangée composante par composante ; la forme (arrondis,
/// bordures) ne se mélange pas : celle de `a` jusqu'à mi-chemin, puis celle
/// de `b`.
///
/// Les couleurs de texte, elles, ne se mélangent pas : à chaque pas, on
/// garde celles des deux thèmes qui contrastent le mieux avec le fond du
/// moment. Sans cela, à mi-fondu entre un thème clair et un sombre, texte
/// et fond deviendraient tous deux gris moyen, et illisibles. Le texte
/// reste ainsi franchement clair ou foncé sur un fond qui, lui, passe en
/// douceur.
pub fn blend(a: &Colors, b: &Colors, t: f32) -> Colors {
    let t = t.clamp(0.0, 1.0);
    let m = |x: Color, y: Color| mix(x, y, t);
    let surface = m(a.surface, b.surface);
    let use_b = contrast(b.text, surface) >= contrast(a.text, surface);
    let fg = |x: Color, y: Color| if use_b { y } else { x };
    // Quelque part entre un fond sombre et un fond clair, le fond passe par
    // un gris où aucun texte des deux thèmes n'est assez lisible : pour ces
    // un ou deux pas, du noir ou du blanc pur (au moins 4,5:1 sur ce gris).
    let text = {
        let chosen = fg(a.text, b.text);
        if contrast(chosen, surface) >= 4.5 {
            chosen
        } else if contrast(Color::BLACK, surface) >= contrast(Color::WHITE, surface) {
            Color::BLACK
        } else {
            Color::WHITE
        }
    };
    Colors {
        background: m(a.background, b.background),
        surface: m(a.surface, b.surface),
        surface_alt: m(a.surface_alt, b.surface_alt),
        border: m(a.border, b.border),
        input_border: m(a.input_border, b.input_border),
        text,
        muted: fg(a.muted, b.muted),
        accent: m(a.accent, b.accent),
        accent_soft: m(a.accent_soft, b.accent_soft),
        accent_text: fg(a.accent_text, b.accent_text),
        accent_hover: m(a.accent_hover, b.accent_hover),
        on_accent: fg(a.on_accent, b.on_accent),
        focus: m(a.focus, b.focus),
        danger: m(a.danger, b.danger),
        danger_soft: m(a.danger_soft, b.danger_soft),
        warning: m(a.warning, b.warning),
        warning_soft: m(a.warning_soft, b.warning_soft),
        chip: m(a.chip, b.chip),
        shape: if t < 0.5 { a.shape } else { b.shape },
    }
}

/// La palette intermédiaire n° `step` (sur `THEME_STEPS`) du fondu de `from`
/// vers `to`.
///
/// Toutes les vues reçoivent des couleurs `&'static Colors` (valables pendant
/// toute la vie du programme). Une palette calculée à la volée ne l'est pas ;
/// on la garde donc une fois pour toutes dans un cache (`Box::leak` la rend
/// permanente). Un fondu crée au plus 15 palettes (≈ 7 Ko) et le cache est
/// borné : plein, il renvoie `None` et l'appelant saute au thème final.
///
/// `from` est identifiée par son adresse : c'est soit un thème, soit une
/// palette intermédiaire déjà gardée (fondu interrompu), donc toujours la
/// même adresse pour les mêmes couleurs.
pub fn blended(from: &'static Colors, to: ThemeName, step: u8) -> Option<&'static Colors> {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};

    type Key = (usize, ThemeName, u8);
    static CACHE: LazyLock<Mutex<HashMap<Key, &'static Colors>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));

    if step == 0 {
        return Some(from);
    }
    if step >= THEME_STEPS {
        return Some(to.colors());
    }
    let key = (std::ptr::from_ref(from) as usize, to, step);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(found) = cache.get(&key) {
        return Some(found);
    }
    if cache.len() >= BLEND_CACHE_MAX {
        return None;
    }
    let t = f32::from(step) / f32::from(THEME_STEPS);
    let palette: &'static Colors = Box::leak(Box::new(blend(from, to.colors(), t)));
    cache.insert(key, palette);
    Some(palette)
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

    fn same(a: &Colors, b: &Colors) -> bool {
        format!("{a:?}") == format!("{b:?}")
    }

    #[test]
    fn le_melange_commence_et_finit_sur_les_palettes() {
        let (a, b) = (&CLAIR, &SOMBRE);
        assert!(same(&blend(a, b, 0.0), a));
        assert!(same(&blend(a, b, 1.0), b));
        let mid = blend(a, b, 0.5);
        let lo = a.background.r.min(b.background.r);
        let hi = a.background.r.max(b.background.r);
        assert!(mid.background.r > lo && mid.background.r < hi);
    }

    #[test]
    fn le_texte_reste_lisible_a_chaque_pas_du_fondu() {
        // Entre chaque paire de thèmes, à chaque pas du fondu, le texte doit
        // rester lisible sur le fond des cartes.
        for from in ThemeName::ALL {
            for to in ThemeName::ALL {
                for step in 0..=THEME_STEPS {
                    let t = f32::from(step) / f32::from(THEME_STEPS);
                    let c = blend(from.colors(), to.colors(), t);
                    let ratio = contrast(c.text, c.surface);
                    let min = 4.5;
                    assert!(
                        ratio >= min,
                        "{from:?} → {to:?}, pas {step} : contraste {ratio:.2}"
                    );
                }
            }
        }
    }

    #[test]
    fn les_palettes_intermediaires_sont_gardees() {
        let from = ThemeName::Clair.colors();
        assert!(std::ptr::eq(
            blended(from, ThemeName::Nord, 0).unwrap(),
            from
        ));
        let p1 = blended(from, ThemeName::Nord, 5).unwrap();
        let p2 = blended(from, ThemeName::Nord, 5).unwrap();
        assert!(std::ptr::eq(p1, p2), "même pas → même palette");
        assert!(std::ptr::eq(
            blended(from, ThemeName::Nord, THEME_STEPS).unwrap(),
            ThemeName::Nord.colors()
        ));
    }

    #[test]
    fn themes_sombres_et_pastilles() {
        let dark: Vec<bool> = ThemeName::ALL.map(|t| t.colors().is_dark()).to_vec();
        assert_eq!(
            dark,
            [
                false, // Clair
                true,  // Sombre
                false, // Catppuccin Latte
                true,  // Catppuccin Mocha
                true,  // Dracula
                true,  // Everforest
                false, // Gruvbox clair
                true,  // Gruvbox sombre
                true,  // Kanagawa
                true,  // Nord
                false, // Rosé Pine Dawn
                true,  // Rosé Pine Moon
                true,  // Tokyo Night
            ]
        );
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
            [
                Clair,
                Sombre,
                CatppuccinLatte,
                CatppuccinMocha,
                Dracula,
                Everforest,
                GruvboxLight,
                Gruvbox,
                Kanagawa,
                Nord,
                RosePineDawn,
                RosePineMoon,
                TokyoNight,
            ]
        );
    }

    #[test]
    fn libelles_et_codes_uniques() {
        let labels: std::collections::HashSet<_> =
            ThemeName::ALL.iter().map(|t| t.label()).collect();
        let codes: std::collections::HashSet<_> = ThemeName::ALL.iter().map(|t| t.code()).collect();
        assert_eq!(labels.len(), ThemeName::ALL.len());
        assert_eq!(codes.len(), ThemeName::ALL.len());
    }

    /// Les profils enregistrés en « gruvbox » gardent leur thème, désormais
    /// affiché « Gruvbox sombre », avec les mêmes couleurs.
    #[test]
    fn gruvbox_garde_son_code() {
        let theme = ThemeName::from_code("gruvbox");
        assert_eq!(theme.label(), "Gruvbox sombre");
        assert_eq!(theme.colors().background, GRUVBOX.background);
        assert_eq!(theme.colors().accent, GRUVBOX.accent);
    }

    /// Sombre est le pendant de Clair : un thème sombre, avec un accent de la
    /// même famille (sarcelle : le vert domine, puis le bleu, peu de rouge).
    #[test]
    fn sombre_est_le_pendant_de_clair() {
        let (clair, sombre) = (ThemeName::Clair.colors(), ThemeName::Sombre.colors());
        assert!(!clair.is_dark() && sombre.is_dark());
        for a in [clair.accent, sombre.accent] {
            assert!(a.g > a.b && a.b > a.r, "accent sarcelle attendu : {a:?}");
        }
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

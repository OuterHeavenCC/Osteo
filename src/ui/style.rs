//! Les styles réutilisables, calculés à partir des couleurs du thème.
//!
//! Dans Iced, un style est une fonction : on lui donne le thème (et l'état
//! du widget : survolé, pressé…) et elle renvoie l'apparence. Chaque fonction
//! ci-dessous *fabrique* une telle fonction (une « closure ») qui capture nos
//! couleurs grâce au mot-clé `move`.

use iced::widget::{button, container, text_editor, text_input};
use iced::{Border, Color, Theme};

use crate::theme::Colors;

/// Simple fond uni.
pub fn filled(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        ..Default::default()
    }
}

pub fn avatar(c: &'static Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(c.accent_soft.into()),
        border: Border::default().rounded(999),
        ..Default::default()
    }
}

/// Élément du menu latéral : teinté s'il est actif, grisé au survol.
pub fn nav_item(
    c: &'static Colors,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let background = match (active, status) {
            (true, _) => Some(c.accent_soft.into()),
            (false, button::Status::Hovered | button::Status::Pressed) => Some(c.chip.into()),
            (false, _) => None,
        };
        button::Style {
            background,
            text_color: if active { c.accent_text } else { c.text },
            border: Border::default().rounded(8),
            ..Default::default()
        }
    }
}

/// Ligne de la liste des patients : encadrée si sélectionnée.
pub fn list_item(
    c: &'static Colors,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (background, border) = match (selected, status) {
            (true, _) => (Some(c.surface.into()), c.input_border),
            (false, button::Status::Hovered | button::Status::Pressed) => {
                (Some(c.chip.into()), Color::TRANSPARENT)
            }
            (false, _) => (None, Color::TRANSPARENT),
        };
        button::Style {
            background,
            text_color: c.text,
            border: Border::default().rounded(8).width(1).color(border),
            ..Default::default()
        }
    }
}

/// Bouton secondaire (fond blanc, bordure grise).
pub fn secondary_button(c: &'static Colors) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(match status {
            button::Status::Hovered | button::Status::Pressed => c.chip.into(),
            _ => c.surface.into(),
        }),
        text_color: c.text,
        border: Border::default().rounded(8).width(1).color(c.input_border),
        ..Default::default()
    }
}

/// Onglet : texte foncé et soulignement couleur accent s'il est actif.
pub fn tab(c: &'static Colors, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: None,
        text_color: match (active, status) {
            (true, _) | (false, button::Status::Hovered) => c.text,
            _ => c.muted,
        },
        ..Default::default()
    }
}

/// Champ de saisie : bordure accent quand il a le focus.
pub fn input(c: &'static Colors) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let border = match status {
            text_input::Status::Focused { .. } => c.accent,
            _ => c.input_border,
        };
        text_input::Style {
            background: c.surface.into(),
            border: Border::default().rounded(8).width(1).color(border),
            icon: c.muted,
            placeholder: c.muted,
            value: c.text,
            selection: c.accent_soft,
        }
    }
}

/// Bouton principal (fond couleur accent).
pub fn primary_button(c: &'static Colors) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(match status {
            button::Status::Hovered | button::Status::Pressed => c.accent_text.into(),
            _ => c.accent.into(),
        }),
        text_color: c.on_accent,
        border: Border::default().rounded(8),
        ..Default::default()
    }
}

/// Bouton d'un groupe à choix unique.
pub fn choice(c: &'static Colors, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (background, text_color, border) = if selected {
            (c.accent_soft, c.accent_text, c.accent)
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            (c.chip, c.text, c.input_border)
        } else {
            (c.surface, c.text, c.input_border)
        };
        button::Style {
            background: Some(background.into()),
            text_color,
            border: Border::default().rounded(8).width(1).color(border),
            ..Default::default()
        }
    }
}

/// Carte blanche bordée.
pub fn card(c: &'static Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(c.surface.into()),
        border: Border::default().rounded(12).width(1).color(c.border),
        ..Default::default()
    }
}

/// Bandeau ou pastille d'alerte (fond rouge pâle).
pub fn danger_banner(c: &'static Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(c.danger_soft.into()),
        border: Border::default().rounded(8),
        ..Default::default()
    }
}

/// Zone de texte multi-ligne, assortie aux champs de saisie.
pub fn editor(c: &'static Colors) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
    move |_, status| {
        let (background, border) = match status {
            text_editor::Status::Focused { .. } => (c.surface, c.accent),
            text_editor::Status::Disabled => (c.surface_alt, c.border),
            _ => (c.surface, c.input_border),
        };
        text_editor::Style {
            background: background.into(),
            border: Border::default().rounded(8).width(1).color(border),
            placeholder: c.muted,
            value: c.text,
            selection: c.accent_soft,
        }
    }
}

/// Petite étiquette (« En cours », « Urgence »…).
pub fn tag(background: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(background.into()),
        border: Border::default().rounded(6),
        ..Default::default()
    }
}

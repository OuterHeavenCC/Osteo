//! Les styles réutilisables, calculés à partir du thème.
//!
//! Dans Iced, un style est une fonction : on lui donne le thème (et l'état
//! du widget : survolé, pressé…) et elle renvoie l'apparence. Chaque fonction
//! ci-dessous *fabrique* une telle fonction (une « closure ») qui capture nos
//! couleurs grâce au mot-clé `move`.
//!
//! Aucun arrondi ni épaisseur n'est écrit en dur : tout vient de `c.shape`,
//! ce qui permet au thème néobrutaliste d'avoir angles droits, bordures
//! épaisses et ombres franches avec les mêmes fonctions.

use iced::widget::{button, container, overlay, pick_list, text_editor, text_input};
use iced::{Border, Color, Shadow, Theme, Vector};

use crate::theme::Colors;
use crate::ui::toast::ToastKind;

// ───────────────────────────── Briques ─────────────────────────────

/// Bordure d'un petit élément (bouton, champ, étiquette).
fn outline(c: &Colors, color: Color) -> Border {
    Border::default()
        .rounded(c.shape.radius_small)
        .width(c.shape.border_width)
        .color(color)
}

/// Ombre « franche » décalée vers le bas à droite, sans flou.
/// `scale` : 1.0 pour une carte, moins pour un bouton.
fn hard_shadow(c: &Colors, scale: f32) -> Shadow {
    let offset = c.shape.shadow_offset * scale;
    if offset <= 0.0 {
        return Shadow::default();
    }
    Shadow {
        color: c.shape.shadow,
        offset: Vector::new(offset, offset),
        blur_radius: 0.0,
    }
}

/// Ombre d'un bouton : elle disparaît dès le survol, et pendant l'appui, comme
/// une puce de la barre Quickshell : le bouton « s'enfonce » sur son ombre.
/// Seuls les thèmes néobrutalistes ont une ombre ; pour les autres, rien ne change.
fn button_shadow(c: &Colors, status: button::Status) -> Shadow {
    match status {
        button::Status::Hovered | button::Status::Pressed | button::Status::Disabled => {
            Shadow::default()
        }
        _ => hard_shadow(c, 0.6),
    }
}

fn is_hovered(status: button::Status) -> bool {
    matches!(status, button::Status::Hovered | button::Status::Pressed)
}

// ───────────────────────────── Conteneurs ─────────────────────────────

/// Simple fond uni.
pub fn filled(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        ..Default::default()
    }
}

/// Pastille d'initiales : ronde, ou carrée et cerclée en néobrutaliste.
pub fn avatar(c: &'static Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let border = if c.shape.outlined {
            outline(c, c.border)
        } else {
            Border::default().rounded(999)
        };
        container::Style {
            background: Some(c.accent_soft.into()),
            border,
            ..Default::default()
        }
    }
}

/// Carte bordée (avec ombre franche en néobrutaliste).
pub fn card(c: &'static Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(c.surface.into()),
        border: Border::default()
            .rounded(c.shape.radius)
            .width(c.shape.border_width)
            .color(c.border),
        shadow: hard_shadow(c, 1.0),
        ..Default::default()
    }
}

/// Bandeau ou pastille d'alerte (fond rouge pâle).
pub fn danger_banner(c: &'static Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(c.danger_soft.into()),
        border: if c.shape.outlined {
            outline(c, c.border)
        } else {
            Border::default().rounded(c.shape.radius_small)
        },
        ..Default::default()
    }
}

/// Petite étiquette (« En cours », « Payée »…).
pub fn tag(c: &'static Colors, background: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(background.into()),
        border: Border::default().rounded(c.shape.radius_small.min(6.0)),
        ..Default::default()
    }
}

/// Barre d'un graphique (tableau de bord), de la couleur principale.
pub fn bar(c: &'static Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(c.accent.into()),
        border: Border::default().rounded(c.shape.radius_small.min(4.0)),
        ..Default::default()
    }
}

/// Rail sur lequel court une barre horizontale.
pub fn bar_track(c: &'static Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(c.chip.into()),
        border: Border::default().rounded(c.shape.radius_small.min(4.0)),
        ..Default::default()
    }
}

// ───────────────────────────── Boutons ─────────────────────────────

/// Élément du menu latéral : teinté s'il est actif, grisé au survol.
pub fn nav_item(
    c: &'static Colors,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let background = match (active, is_hovered(status)) {
            (true, _) => Some(c.accent_soft.into()),
            (false, true) => Some(c.chip.into()),
            (false, false) => None,
        };
        let outlined = active && c.shape.outlined;
        button::Style {
            background,
            text_color: if active { c.accent_text } else { c.text },
            border: if outlined {
                outline(c, c.border)
            } else {
                Border::default().rounded(c.shape.radius_small)
            },
            shadow: if outlined {
                hard_shadow(c, 0.6)
            } else {
                Shadow::default()
            },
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
        let (background, border) = match (selected, is_hovered(status)) {
            (true, _) => (Some(c.surface.into()), c.input_border),
            (false, true) => (Some(c.chip.into()), Color::TRANSPARENT),
            (false, false) => (None, Color::TRANSPARENT),
        };
        button::Style {
            background,
            text_color: c.text,
            border: outline(c, border),
            shadow: if selected {
                hard_shadow(c, 0.6)
            } else {
                Shadow::default()
            },
            ..Default::default()
        }
    }
}

/// Bouton « réussi » (texte d'accent sur fond d'accent pâle, la paire du
/// menu actif) : par exemple « Envoyée le 27/11 ».
pub fn success_button(c: &'static Colors) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(c.accent_soft.into()),
        text_color: c.accent_text,
        border: outline(
            c,
            if is_hovered(status) {
                c.accent_text
            } else {
                c.accent_soft
            },
        ),
        shadow: button_shadow(c, status),
        ..Default::default()
    }
}

/// Le voile derrière une fenêtre modale : la page s'assombrit (aucun texte
/// n'est posé directement dessus).
pub fn backdrop(c: &'static Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Color { a: 0.45, ..c.text }.into()),
        ..Default::default()
    }
}

/// Bouton d'alerte (texte rouge sur fond rouge pâle) : survolé ou actif,
/// il prend une bordure rouge ; le fond ne change pas, pour rester lisible.
pub fn alert_button(
    c: &'static Colors,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(c.danger_soft.into()),
        text_color: c.danger,
        border: outline(
            c,
            if active || is_hovered(status) {
                c.danger
            } else {
                c.danger_soft
            },
        ),
        shadow: button_shadow(c, status),
        ..Default::default()
    }
}

/// Couleurs (texte, fond) d'une notification selon sa nature.
fn toast_colors(c: &Colors, kind: ToastKind) -> (Color, Color) {
    match kind {
        ToastKind::Info => (c.accent_text, c.accent_soft),
        ToastKind::Error => (c.danger, c.danger_soft),
    }
}

/// Carte d'une notification : fond pâle (accent ou rouge), bordure et ombre
/// du thème, pour se détacher du contenu qu'elle recouvre.
pub fn toast(c: &'static Colors, kind: ToastKind) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(toast_colors(c, kind).1.into()),
        border: outline(c, c.border),
        shadow: hard_shadow(c, 1.0),
        ..Default::default()
    }
}

/// Croix de fermeture d'une notification : même fond que la carte ; au
/// survol, une bordure de la couleur du texte (le fond ne change pas, pour
/// garder le même contraste).
pub fn toast_close(
    c: &'static Colors,
    kind: ToastKind,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (fg, bg) = toast_colors(c, kind);
        button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: outline(c, if is_hovered(status) { fg } else { bg }),
            ..Default::default()
        }
    }
}

/// Bouton principal (fond couleur accent).
pub fn primary_button(c: &'static Colors) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(
            if is_hovered(status) {
                c.accent_hover
            } else {
                c.accent
            }
            .into(),
        ),
        text_color: c.on_accent,
        border: if c.shape.outlined {
            outline(c, c.border)
        } else {
            Border::default().rounded(c.shape.radius_small)
        },
        shadow: button_shadow(c, status),
        ..Default::default()
    }
}

/// Bouton secondaire (fond de carte, bordure).
pub fn secondary_button(c: &'static Colors) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(
            if is_hovered(status) {
                c.chip
            } else {
                c.surface
            }
            .into(),
        ),
        text_color: c.text,
        border: outline(c, c.input_border),
        shadow: button_shadow(c, status),
        ..Default::default()
    }
}

/// Bouton d'un groupe à choix unique.
pub fn choice(
    c: &'static Colors,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (background, text_color, border) = if selected {
            let border = if c.shape.outlined { c.border } else { c.accent };
            (c.accent_soft, c.accent_text, border)
        } else if is_hovered(status) {
            (c.chip, c.text, c.input_border)
        } else {
            (c.surface, c.text, c.input_border)
        };
        button::Style {
            background: Some(background.into()),
            text_color,
            border: outline(c, border),
            shadow: if selected {
                hard_shadow(c, 0.6)
            } else {
                Shadow::default()
            },
            ..Default::default()
        }
    }
}

/// Onglet : texte foncé (le soulignement est dessiné à part).
pub fn tab(c: &'static Colors, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: None,
        text_color: if active || is_hovered(status) {
            c.text
        } else {
            c.muted
        },
        ..Default::default()
    }
}

// ───────────────────────────── Champs ─────────────────────────────

/// Champ de saisie : bordure de focus quand on y tape.
pub fn input(c: &'static Colors) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| text_input::Style {
        background: c.surface.into(),
        border: outline(
            c,
            match status {
                text_input::Status::Focused { .. } => c.focus,
                _ => c.input_border,
            },
        ),
        icon: c.muted,
        placeholder: c.muted,
        value: c.text,
        selection: c.accent_soft,
    }
}

/// Zone de texte multi-ligne, assortie aux champs de saisie.
pub fn editor(c: &'static Colors) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
    move |_, status| {
        let (background, border) = match status {
            text_editor::Status::Focused { .. } => (c.surface, c.focus),
            text_editor::Status::Disabled => (c.surface_alt, c.border),
            _ => (c.surface, c.input_border),
        };
        text_editor::Style {
            background: background.into(),
            border: outline(c, border),
            placeholder: c.muted,
            value: c.text,
            selection: c.accent_soft,
        }
    }
}

/// Menu déroulant, assorti aux champs de saisie.
pub fn dropdown(c: &'static Colors) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    move |_, status| pick_list::Style {
        text_color: c.text,
        placeholder_color: c.muted,
        handle_color: c.muted,
        background: c.surface.into(),
        border: outline(
            c,
            match status {
                pick_list::Status::Active => c.input_border,
                _ => c.focus,
            },
        ),
    }
}

/// La liste qui s'ouvre sous le menu déroulant.
pub fn dropdown_menu(c: &'static Colors) -> impl Fn(&Theme) -> overlay::menu::Style {
    move |_| overlay::menu::Style {
        background: c.surface.into(),
        border: outline(c, c.input_border),
        text_color: c.text,
        selected_text_color: c.accent_text,
        selected_background: c.accent_soft.into(),
        shadow: hard_shadow(c, 0.6),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{CLAIR, NEOBRUTAL, NEOBRUTAL_ROUNDED};

    #[test]
    fn bouton_sans_ombre_au_survol() {
        use button::Status::{Active, Disabled, Hovered, Pressed};
        for c in [&NEOBRUTAL_ROUNDED, &NEOBRUTAL] {
            assert_ne!(
                button_shadow(c, Active),
                Shadow::default(),
                "ombre au repos"
            );
            for status in [Hovered, Pressed, Disabled] {
                assert_eq!(
                    button_shadow(c, status),
                    Shadow::default(),
                    "le bouton s'enfonce ({status:?})"
                );
            }
        }
        // Thème doux : jamais d'ombre.
        for status in [Active, Hovered, Pressed, Disabled] {
            assert_eq!(button_shadow(&CLAIR, status), Shadow::default());
        }
    }
}

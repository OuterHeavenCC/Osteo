//! Le menu latéral : logo, sections, et en bas le praticien connecté.
//!
//! Cliquer sur le praticien ouvre son menu : « Mon profil », le choix du
//! cabinet où l'on travaille, et « Verrouiller » (retour à l'écran de
//! connexion, par exemple pour laisser la place à un collègue).

use std::sync::LazyLock;

use iced::widget::{Column, button, column, container, row, space, svg, text, tooltip};
use iced::{Alignment, Element, Length};

use super::layout::{self, SidebarMode};
use super::{Icon, avatar, hline, icon, style};
use crate::app::{Message, Page};
use crate::theme::{BOLD, Colors, SEMIBOLD};

/// Ce que le menu latéral affiche du praticien connecté.
pub struct UserBlock {
    pub initials: String,
    pub name: String,
    pub cabinet: String,
    pub menu_open: bool,
    /// Tous les cabinets : (identifiant, nom, est-ce le cabinet actuel).
    pub cabinets: Vec<(i64, String, bool)>,
}

/// `mode` : complet (icône et libellé) ou réduit aux icônes (fenêtre
/// étroite). Le menu du praticien, quand il est ouvert, s'affiche toujours
/// en entier : le menu latéral reprend alors sa largeur complète.
pub fn view(
    c: &'static Colors,
    current: Page,
    user: UserBlock,
    mode: SidebarMode,
) -> Element<'static, Message> {
    let compact = mode == SidebarMode::Compact && !user.menu_open;

    // Le logo de l'application (`assets/osteo.svg`). Le dessin laisse une
    // marge transparente autour du carré : 36 px affichent un carré d'environ
    // 32 px, la taille de l'ancien « O ».
    static LOGO: LazyLock<svg::Handle> =
        LazyLock::new(|| svg::Handle::from_memory(include_bytes!("../../assets/osteo.svg")));
    let square = svg(LOGO.clone()).width(36).height(36);
    let logo: Element<'static, Message> = if compact {
        container(square)
            .center_x(Length::Fill)
            .padding([4, 0])
            .into()
    } else {
        row![square, text("Osteo").size(18).font(BOLD).color(c.text)]
            .spacing(10)
            .align_y(Alignment::Center)
            .padding([4, 8])
            .into()
    };

    // Un bouton par page. `Column::with_children` accepte n'importe quel
    // itérateur d'éléments : pratique pour construire une liste.
    let items = Column::with_children(Page::ALL.into_iter().map(|page| {
        let active = page == current;
        let color = if active { c.accent_text } else { c.text };
        let glyph = icon(page.icon(), color);
        let item = if compact {
            button(container(glyph).center_x(Length::Fill))
                .width(Length::Fill)
                .padding([10, 0])
        } else {
            let label = text(page.label()).font(if active {
                SEMIBOLD
            } else {
                iced::Font::DEFAULT
            });
            button(row![glyph, label].spacing(10).align_y(Alignment::Center))
                .width(Length::Fill)
                .padding([10, 12])
        }
        .style(style::nav_item(c, active))
        .on_press(Message::Navigate(page));
        if compact {
            // Icône seule : le libellé apparaît dans une bulle au survol.
            bubble(c, item, page.label().to_string())
        } else {
            item.into()
        }
    }))
    .spacing(4);

    let mut sidebar = column![logo, space().height(16), items, space::vertical()];

    if user.menu_open {
        sidebar = sidebar.push(user_menu(c, current, &user.cabinets));
    }

    // Le praticien connecté : un bouton qui ouvre / ferme son menu.
    let user_button: Element<'static, Message> = if compact {
        let who = format!("{}\n{}", user.name, user.cabinet);
        let button = button(container(avatar(c, user.initials, 34.0)).center_x(Length::Fill))
            .width(Length::Fill)
            .padding([10, 0])
            .style(style::nav_item(c, false))
            .on_press(Message::ToggleUserMenu);
        bubble(c, button, who)
    } else {
        button(
            row![
                avatar(c, user.initials, 34.0),
                column![
                    text(user.name).font(SEMIBOLD).color(c.text),
                    text(user.cabinet).size(12).color(c.muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                text(if user.menu_open { "▾" } else { "▴" }).color(c.muted),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([10, 8])
        .style(style::nav_item(c, user.menu_open))
        .on_press(Message::ToggleUserMenu)
        .into()
    };

    let (width, padding_x) = if compact {
        (layout::SIDEBAR_COMPACT, 8)
    } else {
        (layout::SIDEBAR_FULL, 14)
    };
    container(
        sidebar
            .push(hline(c))
            .push(space().height(6))
            .push(user_button),
    )
    .width(width)
    .height(Length::Fill)
    .padding([20, padding_x])
    .style(style::filled(c.surface))
    .into()
}

/// Un élément du menu réduit, avec son libellé dans une bulle à droite.
fn bubble<'a>(
    c: &'static Colors,
    content: impl Into<Element<'a, Message>>,
    label: String,
) -> Element<'a, Message> {
    tooltip(
        content,
        container(text(label).size(13))
            .padding([6, 10])
            .style(style::tooltip(c)),
        tooltip::Position::Right,
    )
    .gap(8)
    .into()
}

fn user_menu(
    c: &'static Colors,
    current: Page,
    cabinets: &[(i64, String, bool)],
) -> Element<'static, Message> {
    let entry = |label: String, active: bool, message: Message| -> Element<'static, Message> {
        button(text(label).size(14))
            .width(Length::Fill)
            .padding([8, 12])
            .style(style::nav_item(c, active))
            .on_press(message)
            .into()
    };

    let mut menu = column![entry(
        "Mon profil".into(),
        current == Page::Profile,
        Message::Navigate(Page::Profile)
    )]
    .spacing(2);

    menu = menu
        .push(container(text("CABINET").size(11).font(SEMIBOLD).color(c.muted)).padding([8, 12]));
    for (id, name, is_current) in cabinets {
        let label = if *is_current {
            format!("✓ {name}")
        } else {
            format!("   {name}")
        };
        menu = menu.push(entry(label, false, Message::SwitchCabinet(*id)));
    }

    let lock = button(
        row![
            icon(Icon::Lock, c.text),
            text("Verrouiller / changer de praticien").size(14)
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([8, 12])
    .style(style::nav_item(c, false))
    .on_press(Message::Lock);
    menu = menu.push(hline(c)).push(lock);

    container(menu)
        .padding(6)
        .width(Length::Fill)
        .style(style::card(c))
        .into()
}

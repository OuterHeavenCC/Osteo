//! Le menu latéral : logo, sections, et en bas le praticien connecté.
//!
//! Cliquer sur le praticien ouvre son menu : « Mon profil », le choix du
//! cabinet où l'on travaille, et « Verrouiller » (retour à l'écran de
//! connexion, par exemple pour laisser la place à un collègue).

use iced::widget::{Column, button, column, container, row, space, text};
use iced::{Alignment, Element, Length};

use super::{avatar, hline, style};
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

pub fn view(c: &'static Colors, current: Page, user: UserBlock) -> Element<'static, Message> {
    let logo = row![
        container(text("O").size(18).font(BOLD).color(c.on_accent))
            .center(32)
            .style(move |_: &iced::Theme| container::Style {
                background: Some(c.accent.into()),
                border: iced::Border::default().rounded(c.shape.radius_small),
                ..Default::default()
            }),
        text("Osteo").size(18).font(BOLD).color(c.text),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .padding([4, 8]);

    // Un bouton par page. `Column::with_children` accepte n'importe quel
    // itérateur d'éléments : pratique pour construire une liste.
    let items = Column::with_children(Page::ALL.into_iter().map(|page| {
        let active = page == current;
        button(text(page.label()).font(if active {
            SEMIBOLD
        } else {
            iced::Font::DEFAULT
        }))
        .width(Length::Fill)
        .padding([10, 12])
        .style(style::nav_item(c, active))
        .on_press(Message::Navigate(page))
        .into()
    }))
    .spacing(4);

    let mut sidebar = column![logo, space().height(16), items, space::vertical()];

    if user.menu_open {
        sidebar = sidebar.push(user_menu(c, current, &user.cabinets));
    }

    // Le praticien connecté : un bouton qui ouvre / ferme son menu.
    let user_button = button(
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
    .on_press(Message::ToggleUserMenu);

    container(
        sidebar
            .push(hline(c))
            .push(space().height(6))
            .push(user_button),
    )
    .width(232)
    .height(Length::Fill)
    .padding([20, 14])
    .style(style::filled(c.surface))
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

    menu = menu.push(hline(c)).push(entry(
        "Verrouiller / changer de praticien".into(),
        false,
        Message::Lock,
    ));

    container(menu)
        .padding(6)
        .width(Length::Fill)
        .style(style::card(c))
        .into()
}

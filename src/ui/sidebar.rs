//! Le menu latéral : un rail d'icônes (logo, sections, et en bas l'avatar
//! du praticien connecté), le même sur toutes les pages.
//!
//! Cliquer sur l'avatar ouvre un petit menu flottant à côté (`user_menu`),
//! sans élargir le rail : « Mon profil », le choix du cabinet où l'on
//! travaille, et « Verrouiller » (retour à l'écran de connexion, par exemple
//! pour laisser la place à un collègue). Un clic ailleurs ou Échap le ferme.

use std::sync::LazyLock;

use iced::widget::{
    Column, Stack, button, column, container, mouse_area, row, space, svg, text, tooltip,
};
use iced::{Alignment, Element, Length};

use super::{Icon, avatar, hline, icon, layout, style};
use crate::app::{Message, Page};
use crate::theme::{Colors, SEMIBOLD};

/// Largeur du menu flottant du praticien.
pub const USER_MENU_WIDTH: f32 = 310.0;

/// Hauteur d'une icône du rail (icône de 18 px + 10 px de marge en haut et
/// en bas), et écart entre deux icônes. Fixes, pour que la pastille de la
/// page active sache où se poser.
const RAIL_ITEM_H: f32 = 38.0;
const RAIL_GAP: f32 = 4.0;

/// L'état des animations du rail, déjà calculé à l'instant affiché.
pub struct RailMotion {
    /// Faux : rail sans animation (comme avant), le fond des icônes vient
    /// de leur style.
    pub animated: bool,
    /// Position de la pastille (en icônes depuis le haut) ; `None` si la page
    /// active n'est pas dans le rail (« Mon profil »).
    pub pill: Option<f32>,
    /// Intensité du survol de chaque icône (0 → 1), dans l'ordre de
    /// `Page::ALL`.
    pub hover: Vec<f32>,
}

/// Ce que le menu latéral affiche du praticien connecté.
pub struct UserBlock {
    pub initials: String,
    pub name: String,
    pub cabinet: String,
    pub menu_open: bool,
    /// Tous les cabinets : (identifiant, nom, est-ce le cabinet actuel).
    pub cabinets: Vec<(i64, String, bool)>,
}

/// Le rail : une icône par page (libellé dans une bulle au survol), et
/// l'avatar du praticien en bas.
pub fn view(
    c: &'static Colors,
    current: Page,
    user: &UserBlock,
    motion: &RailMotion,
) -> Element<'static, Message> {
    // Le logo de l'application (`assets/osteo.svg`). Le dessin laisse une
    // marge transparente autour du carré : 36 px affichent un carré d'environ
    // 32 px.
    static LOGO: LazyLock<svg::Handle> =
        LazyLock::new(|| svg::Handle::from_memory(include_bytes!("../../assets/osteo.svg")));
    let logo = container(svg(LOGO.clone()).width(36).height(36))
        .center_x(Length::Fill)
        .padding([4, 0]);

    // Un bouton par page. `Column::with_children` accepte n'importe quel
    // itérateur d'éléments : pratique pour construire une liste.
    let items = Column::with_children(Page::ALL.into_iter().enumerate().map(|(i, page)| {
        let active = page == current;
        let color = if active { c.accent_text } else { c.text };
        let item = button(container(icon(page.icon(), color)).center(Length::Fill))
            .width(Length::Fill)
            .height(RAIL_ITEM_H)
            .padding(0);
        if !motion.animated {
            let item = item
                .style(style::nav_item(c, active))
                .on_press(Message::Navigate(page));
            return bubble(c, item, page.label().to_string());
        }
        // Animé : le fond de la page active est la pastille glissante posée
        // dessous ; le survol apparaît en fondu (suivi par `mouse_area`).
        let level = motion.hover.get(i).copied().unwrap_or(0.0);
        let item = item
            .style(style::nav_item_animated(c, active, level))
            .on_press(Message::Navigate(page));
        mouse_area(bubble(c, item, page.label().to_string()))
            .on_enter(Message::RailHover(Some(page)))
            .on_exit(Message::RailHover(None))
            .into()
    }))
    .spacing(RAIL_GAP);

    // La pastille de la page active, dans un calque sous les icônes.
    let items: Element<'static, Message> = match (motion.animated, motion.pill) {
        (true, Some(position)) => {
            let pill = column![
                space().height(position * (RAIL_ITEM_H + RAIL_GAP)),
                container(space())
                    .width(Length::Fill)
                    .height(RAIL_ITEM_H)
                    .style(style::rounded_fill(c.accent_soft, c.shape.radius_small)),
            ];
            Stack::new()
                .push(items)
                .push_under(pill)
                .width(Length::Fill)
                .into()
        }
        _ => items.into(),
    };

    // Le praticien connecté : son avatar ouvre / ferme son menu.
    let avatar_button =
        button(container(avatar(c, user.initials.clone(), 34.0)).center_x(Length::Fill))
            .width(Length::Fill)
            .padding([10, 0])
            .style(style::nav_item(c, user.menu_open))
            .on_press(Message::ToggleUserMenu);
    // Menu ouvert : pas de bulle par-dessus.
    let avatar_button: Element<'static, Message> = if user.menu_open {
        avatar_button.into()
    } else {
        bubble(c, avatar_button, format!("{}\n{}", user.name, user.cabinet))
    };

    container(column![
        logo,
        space().height(16),
        items,
        space::vertical(),
        hline(c),
        space().height(6),
        avatar_button,
    ])
    .width(layout::SIDEBAR_COMPACT)
    .height(Length::Fill)
    .padding([20, 8])
    .style(style::filled(c.surface))
    .into()
}

/// Un élément du rail, avec son libellé dans une bulle à droite.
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

/// Le menu flottant du praticien, posé à côté de son avatar par l'appelant.
pub fn user_menu(c: &'static Colors, current: Page, user: &UserBlock) -> Element<'static, Message> {
    let entry = |label: String, active: bool, message: Message| -> Element<'static, Message> {
        button(text(label).size(14))
            .width(Length::Fill)
            .padding([8, 12])
            .style(style::nav_item(c, active))
            .on_press(message)
            .into()
    };

    // En tête : qui est connecté, et où.
    let who = row![
        avatar(c, user.initials.clone(), 34.0),
        column![
            text(user.name.clone()).font(SEMIBOLD).color(c.text),
            text(user.cabinet.clone()).size(12).color(c.muted),
        ]
        .spacing(2),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .padding([6, 8]);

    let mut menu = column![
        who,
        hline(c),
        entry(
            "Mon profil".into(),
            current == Page::Profile,
            Message::Navigate(Page::Profile)
        ),
    ]
    .spacing(2);

    menu = menu
        .push(container(text("CABINET").size(11).font(SEMIBOLD).color(c.muted)).padding([8, 12]));
    for (id, name, is_current) in &user.cabinets {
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
        .width(USER_MENU_WIDTH)
        .style(style::popover(c))
        .into()
}

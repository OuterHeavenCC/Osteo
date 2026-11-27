//! Le menu latéral : logo, sections, praticien connecté.

use iced::widget::{Column, button, column, container, row, space, text};
use iced::{Alignment, Element, Length};

use super::{avatar, hline, style};
use crate::app::{Message, Page};
use crate::theme::{BOLD, Colors, SEMIBOLD};

pub fn view(c: &'static Colors, current: Page) -> Element<'static, Message> {
    let logo = row![
        container(text("O").size(18).font(BOLD).color(c.on_accent))
            .center(32)
            .style(move |_: &iced::Theme| container::Style {
                background: Some(c.accent.into()),
                border: iced::Border::default().rounded(9),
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
        button(text(page.label()).font(if active { SEMIBOLD } else { iced::Font::DEFAULT }))
            .width(Length::Fill)
            .padding([10, 12])
            .style(style::nav_item(c, active))
            .on_press(Message::Navigate(page))
            .into()
    }))
    .spacing(4);

    let user = row![
        avatar(c, "CC".to_string(), 34.0),
        column![
            text("C. Dupont").font(SEMIBOLD).color(c.text),
            text("Ostéopathe D.O.").size(12).color(c.muted),
        ]
        .spacing(2),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .padding([12, 8]);

    container(column![logo, space().height(16), items, space::vertical(), hline(c), user])
        .width(232)
        .height(Length::Fill)
        .padding([20, 14])
        .style(style::filled(c.surface))
        .into()
}

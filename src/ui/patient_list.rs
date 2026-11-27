//! La colonne « Patients » : titre, recherche, liste.

use std::collections::HashMap;

use chrono::NaiveDate;
use iced::widget::{Column, button, column, container, row, scrollable, space, text, text_input};
use iced::{Alignment, Element, Length};

use super::{avatar, style};
use crate::app::Message;
use crate::model::Patient;
use crate::theme::{BOLD, Colors, SEMIBOLD};

/// `editing` : pendant l'édition d'un formulaire, la liste est figée pour ne
/// pas perdre la saisie en cours par un clic malheureux.
pub fn view<'a>(
    c: &'static Colors,
    patients: &[&'a Patient],
    selected: Option<i64>,
    search: &str,
    last_visits: &HashMap<i64, NaiveDate>,
    editing: bool,
    database_empty: bool,
) -> Element<'a, Message> {
    let header = row![
        text("Patients").size(16).font(BOLD).color(c.text),
        space::horizontal(),
        button(text("+").size(16))
            .padding([4, 12])
            .style(style::secondary_button(c))
            // `on_press_maybe(None)` désactive le bouton.
            .on_press_maybe((!editing).then_some(Message::NewPatient)),
    ]
    .align_y(Alignment::Center);

    let search = text_input("Rechercher (nom, téléphone)…", search)
        .on_input(Message::SearchChanged)
        .padding([10, 12])
        .style(style::input(c));

    let list: Element<'a, Message> = if database_empty {
        empty_database(c)
    } else if patients.is_empty() {
        container(text("Aucun patient ne correspond.").color(c.muted)).padding([8, 8]).into()
    } else {
        Column::with_children(
            patients.iter().map(|p| {
                // `and_then` : seulement si le patient a un id ET une visite.
                let last_visit = p.id.and_then(|id| last_visits.get(&id).copied());
                item(c, p, last_visit, selected == p.id, editing)
            }),
        )
        .spacing(2)
        .into()
    };

    container(column![
        column![header, search].spacing(12).padding([20, 16]),
        scrollable(container(list).padding([0, 8])).height(Length::Fill),
    ])
    .width(300)
    .height(Length::Fill)
    .style(style::filled(c.surface_alt))
    .into()
}

fn item<'a>(
    c: &'static Colors,
    p: &Patient,
    last_visit: Option<NaiveDate>,
    selected: bool,
    editing: bool,
) -> Element<'a, Message> {
    let meta = match last_visit {
        Some(date) => format!("{} ans · vu(e) le {}", p.age(), date.format("%d/%m/%y")),
        None if !p.address_city.is_empty() => format!("{} ans · {}", p.age(), p.address_city),
        None => format!("{} ans", p.age()),
    };

    button(
        row![
            avatar(c, p.initials(), 36.0),
            column![
                text(p.full_name()).font(SEMIBOLD).color(c.text),
                text(meta).size(12).color(c.muted),
            ]
            .spacing(2),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([10, 10])
    .style(style::list_item(c, selected))
    .on_press_maybe(match (editing, p.id) {
        (false, Some(id)) => Some(Message::PatientSelected(id)),
        _ => None,
    })
    .into()
}

/// Premier lancement : la base est vide.
fn empty_database<'a>(c: &'static Colors) -> Element<'a, Message> {
    column![
        text("Aucun patient pour l'instant.").color(c.muted),
        button(text("Créer un patient").font(SEMIBOLD))
            .width(Length::Fill)
            .padding([10, 14])
            .style(style::primary_button(c))
            .on_press(Message::NewPatient),
        button(text("Charger des patients fictifs"))
            .width(Length::Fill)
            .padding([10, 14])
            .style(style::secondary_button(c))
            .on_press(Message::LoadDemo),
    ]
    .spacing(10)
    .padding([8, 8])
    .into()
}

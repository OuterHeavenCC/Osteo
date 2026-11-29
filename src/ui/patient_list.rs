//! La colonne « Patients » : titre, recherche, liste.

use std::collections::HashMap;

use chrono::NaiveDate;
use iced::widget::{Column, button, column, container, row, scrollable, space, text, text_input};
use iced::{Alignment, Element, Length, Padding};

use super::{avatar, layout, style};
use crate::app::Message;
use crate::model::Patient;
use crate::theme::{BOLD, Colors, SEMIBOLD};

/// Identifiant de la zone de défilement, pour la ramener en haut.
pub const LIST_ID: &str = "liste-patients";

/// Hauteur d'une ligne (bouton de 56 px + 2 px d'écart). Toutes les lignes
/// ont la même hauteur : c'est ce qui permet de savoir lesquelles sont
/// visibles sans les construire.
const STRIDE: f32 = 58.0;
/// Lignes construites en plus, au-dessus et au-dessous de la partie visible.
const MARGIN: usize = 8;

/// Position de la liste : défilement et hauteur visible, en pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scroll {
    pub offset: f32,
    pub height: f32,
}

impl Default for Scroll {
    fn default() -> Self {
        // Avant le premier défilement, on ne connaît pas la hauteur : on
        // prévoit large (une liste plus haute qu'un écran 4K).
        Self {
            offset: 0.0,
            height: 2200.0,
        }
    }
}

/// Les lignes à construire, `first..last`, parmi `count`.
fn window(count: usize, scroll: Scroll) -> (usize, usize) {
    let visible = (scroll.height / STRIDE).ceil() as usize + 1;
    let wanted = visible + 2 * MARGIN;
    let first = ((scroll.offset.max(0.0) / STRIDE) as usize)
        .saturating_sub(MARGIN)
        // Liste raccourcie (recherche) : on montre la fin plutôt que du vide.
        .min(count.saturating_sub(wanted));
    (first, (first + wanted).min(count))
}

/// Tout ce qu'il faut pour afficher la liste.
pub struct PatientList<'a, 'b> {
    /// Les patients qui correspondent à la recherche.
    pub patients: &'b [&'a Patient],
    pub selected: Option<i64>,
    pub search: &'b str,
    pub last_visits: &'b HashMap<i64, NaiveDate>,
    /// Un formulaire patient est ouvert : « + » est désactivé. Les patients
    /// restent cliquables (l'application demande confirmation si besoin).
    pub editing: bool,
    pub database_empty: bool,
    pub scroll: Scroll,
    /// Fenêtre étroite, liste seule à l'écran : elle prend toute la largeur.
    pub full_width: bool,
}

pub fn view<'a>(c: &'static Colors, list: PatientList<'a, '_>) -> Element<'a, Message> {
    // On « déballe » la structure dans des variables locales.
    let PatientList {
        patients,
        selected,
        search,
        last_visits,
        editing,
        database_empty,
        scroll,
        full_width,
    } = list;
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

    let search = text_input("Rechercher (nom, prénom, téléphone)…", search)
        .on_input(Message::SearchChanged)
        .padding([10, 12])
        .style(style::input(c));

    let list: Element<'a, Message> = if database_empty {
        empty_database(c)
    } else if patients.is_empty() {
        container(text("Aucun patient ne correspond.").color(c.muted))
            .padding([8, 8])
            .into()
    } else {
        // Avec des milliers de patients, construire toutes les lignes à chaque
        // affichage fige l'application : on ne construit que celles qui sont
        // visibles, et des espaces vides de la bonne hauteur tiennent la place
        // des autres (la barre de défilement reste juste).
        let (first, last) = window(patients.len(), scroll);
        let rows = patients[first..last].iter().map(|p| {
            // `and_then` : seulement si le patient a un id ET une visite.
            let last_visit = p.id.and_then(|id| last_visits.get(&id).copied());
            container(item(c, p, last_visit, selected == p.id))
                .height(STRIDE)
                .padding(Padding {
                    bottom: 2.0,
                    ..Padding::ZERO
                })
                .into()
        });
        Column::new()
            .push(space().height(first as f32 * STRIDE))
            .extend(rows)
            .push(space().height((patients.len() - last) as f32 * STRIDE))
            .into()
    };

    container(column![
        column![header, search].spacing(12).padding([20, 16]),
        scrollable(container(list).padding([0, 8]))
            .id(LIST_ID)
            .on_scroll(|v| Message::PatientListScrolled(Scroll {
                offset: v.absolute_offset().y,
                height: v.bounds().height,
            }))
            .height(Length::Fill),
    ])
    .width(if full_width {
        Length::Fill
    } else {
        Length::Fixed(layout::PATIENT_LIST)
    })
    .height(Length::Fill)
    .style(style::filled(c.surface_alt))
    .into()
}

fn item<'a>(
    c: &'static Colors,
    p: &Patient,
    last_visit: Option<NaiveDate>,
    selected: bool,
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
    .height(Length::Fill)
    .padding([10, 10])
    .style(style::list_item(c, selected))
    .on_press_maybe(p.id.map(Message::PatientSelected))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seules_les_lignes_visibles_sont_construites() {
        let screen = Scroll {
            offset: 0.0,
            height: 580.0,
        };
        // 580 px : 10 lignes visibles (+1 partielle), plus la marge du dessous.
        assert_eq!(window(6000, screen), (0, 27));
        // Au milieu : la marge au-dessus aussi.
        let (first, last) = window(
            6000,
            Scroll {
                offset: 58.0 * 1000.0,
                ..screen
            },
        );
        assert_eq!((first, last), (992, 1019));
        // Liste courte : tout.
        assert_eq!(window(5, screen), (0, 5));
        // Défilement resté loin alors que la recherche a raccourci la liste.
        assert_eq!(
            window(
                30,
                Scroll {
                    offset: 58.0 * 1000.0,
                    ..screen
                }
            ),
            (3, 30)
        );
    }
}

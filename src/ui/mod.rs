//! Tout ce qui s'affiche à l'écran.
//!
//! Chaque fichier correspond à une zone de l'écran et expose une fonction
//! `view(...) -> Element<Message>`. Ces fonctions ne font que *décrire*
//! l'interface : elles lisent l'état, ne le modifient jamais.

pub mod admin;
pub mod auth;
pub mod billing;
pub mod calendar;
pub mod consultation_editor;
pub mod dashboard;
pub mod delete_patient;
pub mod document_form;
pub mod focus;
pub mod history_form;
pub mod import_view;
pub mod invoice_row;
pub mod invoices_view;
pub mod pager;
pub mod patient_form;
pub mod patient_list;
pub mod patient_view;
pub mod profile_view;
pub mod send_invoice;
pub mod settings_view;
pub mod sidebar;
pub mod style;
pub mod toast;

use iced::widget::{column, container, text};
use iced::{Element, Length};

use crate::app::Message;
use crate::theme::{BOLD, Colors};

/// Séparateur vertical d'un pixel.
///
/// Générique sur le type de message `M` : il n'en émet aucun, il peut donc
/// servir aussi bien dans l'application que dans le formulaire.
pub fn vline<'a, M: 'a>(c: &'static Colors) -> Element<'a, M> {
    container(text(""))
        .width(c.shape.border_width)
        .height(Length::Fill)
        .style(style::filled(c.border))
        .into()
}

/// Séparateur horizontal d'un pixel.
pub fn hline<'a, M: 'a>(c: &'static Colors) -> Element<'a, M> {
    container(text(""))
        .width(Length::Fill)
        .height(c.shape.border_width)
        .style(style::filled(c.border))
        .into()
}

/// Pastille ronde avec des initiales.
pub fn avatar<'a, M: 'a>(c: &'static Colors, initials: String, size: f32) -> Element<'a, M> {
    container(
        text(initials)
            .size(size * 0.36)
            .font(BOLD)
            .color(c.accent_text),
    )
    .width(size)
    .height(size)
    .center(size)
    .style(style::avatar(c))
    .into()
}

/// Page provisoire pour les sections pas encore construites.
pub fn placeholder(c: &'static Colors, title: &'static str) -> Element<'static, Message> {
    container(
        column![
            text(title).size(22).font(BOLD).color(c.text),
            text("Cette section arrive bientôt.").color(c.muted),
        ]
        .spacing(8),
    )
    .padding([24, 32])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(style::filled(c.background))
    .into()
}

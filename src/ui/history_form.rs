//! Modification des antécédents d'un patient.
//!
//! Contrairement aux consultations, on enregistre explicitement
//! (« Enregistrer » / « Annuler ») : ce sont des données qui changent
//! rarement et qu'on veut pouvoir relire avant de valider.

use iced::widget::{Column, button, column, row, space, text, text_editor};
use iced::{Alignment, Element, Length};

use super::style;
use crate::model::Patient;
use crate::model::patient::HistoryField;
use crate::theme::{BOLD, Colors, SEMIBOLD};
use crate::ui::vim::{mode_indicator, vim_editor};
use crate::vim::{VimKey, VimTarget, VimView};

#[derive(Debug, Clone)]
pub enum HistoryMessage {
    Edit(HistoryField, text_editor::Action),
    /// Une touche pour le mode Vim (traitée par l'application).
    Vim(HistoryField, VimKey),
    Save,
    Cancel,
}

pub struct HistoryForm {
    patient: Patient,
    /// Un contenu par rubrique, dans l'ordre de `HistoryField::ALL`.
    contents: Vec<text_editor::Content>,
}

impl HistoryForm {
    pub fn new(patient: &Patient) -> Self {
        Self {
            patient: patient.clone(),
            contents: HistoryField::ALL
                .iter()
                .map(|&f| text_editor::Content::with_text(patient.history(f)))
                .collect(),
        }
    }

    pub fn update(&mut self, message: HistoryMessage) {
        if let HistoryMessage::Edit(field, action) = message {
            self.contents[field as usize].perform(action);
        }
    }

    /// Le contenu d'une rubrique, pour le mode Vim.
    pub fn content_mut(&mut self, field: HistoryField) -> &mut text_editor::Content {
        &mut self.contents[field as usize]
    }

    /// Le patient avec les antécédents saisis.
    pub fn patient(&self) -> Patient {
        let mut p = self.patient.clone();
        for (field, content) in HistoryField::ALL.iter().zip(&self.contents) {
            *p.history_mut(*field) = content.text().trim_end().to_string();
        }
        p
    }
}

pub fn view<'a>(
    c: &'static Colors,
    form: &'a HistoryForm,
    vim: &VimView,
) -> Element<'a, HistoryMessage> {
    let fields = Column::with_children(HistoryField::ALL.into_iter().map(|field| {
        column![
            row![
                text(field.label()).size(13).font(SEMIBOLD).color(c.text),
                space::horizontal(),
                mode_indicator(c, vim, VimTarget::History(field)),
            ]
            .align_y(Alignment::Center),
            vim_editor(
                c,
                &form.contents[field as usize],
                vim,
                VimTarget::History(field),
                None,
                move |action| HistoryMessage::Edit(field, action),
                move |key| HistoryMessage::Vim(field, key),
            )
            .placeholder("…")
            .min_height(60)
            .padding(10),
        ]
        .spacing(6)
        .into()
    }))
    .spacing(16);

    let actions = row![
        space::horizontal(),
        button(text("Annuler").font(SEMIBOLD))
            .padding([10, 16])
            .style(style::secondary_button(c))
            .on_press(HistoryMessage::Cancel),
        button(text("Enregistrer").font(SEMIBOLD))
            .padding([10, 18])
            .style(style::primary_button(c))
            .on_press(HistoryMessage::Save),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    iced::widget::container(
        column![
            text("Antécédents").size(16).font(BOLD).color(c.text),
            fields,
            actions
        ]
        .spacing(16),
    )
    .padding([18, 22])
    .width(Length::Fill)
    .max_width(super::layout::FORM_MAX)
    .style(style::card(c))
    .into()
}

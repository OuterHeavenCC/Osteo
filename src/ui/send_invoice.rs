//! La fenêtre d'envoi d'une facture par e-mail : destinataire, objet et
//! message pré-remplis, modifiables avant l'envoi.

use iced::widget::{
    Column, button, checkbox, column, container, row, space, text, text_editor, text_input,
};
use iced::{Alignment, Element, Length};

use super::style;
use crate::mail;
use crate::model::invoice_email::InvoiceEmail;
use crate::theme::{BOLD, Colors, SEMIBOLD};
use crate::ui::vim::{mode_indicator, vim_editor};
use crate::vim::{VimKey, VimTarget, VimView};

#[derive(Debug, Clone)]
pub enum SendMessage {
    To(String),
    Subject(String),
    Body(text_editor::Action),
    /// Une touche pour le mode Vim (traitée par l'application).
    BodyVim(VimKey),
    SaveAddress(bool),
    Password(String),
    Send,
    Close,
}

pub struct SendForm {
    pub invoice_id: i64,
    /// « Envoyer la facture n° 2026-0012 ».
    pub title: String,
    pub attachment_name: String,
    /// Adresse actuelle de la fiche patient (pour proposer de l'enregistrer).
    pub patient_email: String,
    pub to: String,
    pub subject: String,
    pub body: text_editor::Content,
    pub save_address: bool,
    /// Demandé seulement si le trousseau n'a pas le mot de passe.
    pub ask_password: bool,
    pub password: String,
    pub sending: bool,
    pub error: Option<String>,
    /// Envois précédents de cette facture, du plus récent au plus ancien.
    pub history: Vec<InvoiceEmail>,
    /// La facture est annulée (rappel affiché).
    pub cancelled: bool,
}

impl SendForm {
    pub fn update(&mut self, message: SendMessage) {
        match message {
            SendMessage::To(value) => self.to = value,
            SendMessage::Subject(value) => self.subject = value,
            SendMessage::Body(action) => self.body.perform(action),
            SendMessage::SaveAddress(on) => self.save_address = on,
            SendMessage::Password(value) => self.password = value,
            // Traités par l'application.
            SendMessage::Send | SendMessage::Close | SendMessage::BodyVim(_) => {}
        }
    }

    /// L'adresse saisie diffère de celle de la fiche : on propose de l'y enregistrer.
    pub fn address_changed(&self) -> bool {
        self.to.trim() != self.patient_email.trim() && mail::is_valid_address(&self.to)
    }

    pub fn can_send(&self) -> bool {
        !self.sending
            && mail::is_valid_address(&self.to)
            && (!self.ask_password || !self.password.is_empty())
    }
}

/// `window_height` : hauteur de la fenêtre (le contenu défile au besoin).
pub fn view<'a>(
    c: &'static Colors,
    form: &'a SendForm,
    window_height: f32,
    vim: &VimView,
) -> Element<'a, SendMessage> {
    let label = |t: &'a str| text(t).size(13).font(SEMIBOLD).color(c.text);
    let mut col = column![text(form.title.as_str()).size(18).font(BOLD).color(c.text)].spacing(12);
    if form.cancelled {
        col = col.push(text("Cette facture est annulée.").size(13).color(c.muted));
    }

    col = col.push(
        column![
            label("À"),
            text_input("adresse@exemple.fr", &form.to)
                .on_input(SendMessage::To)
                .padding([10, 12])
                .style(style::input(c)),
        ]
        .spacing(6),
    );
    if form.address_changed() {
        col = col.push(
            checkbox(form.save_address)
                .label("Enregistrer cette adresse dans la fiche du patient")
                .on_toggle(SendMessage::SaveAddress)
                .size(16)
                .text_size(13),
        );
    }
    col = col
        .push(
            column![
                label("Objet"),
                text_input("", &form.subject)
                    .on_input(SendMessage::Subject)
                    .padding([10, 12])
                    .style(style::input(c)),
            ]
            .spacing(6),
        )
        .push(
            column![
                row![
                    label("Message"),
                    space::horizontal(),
                    mode_indicator(c, vim, VimTarget::InvoiceEmailBody),
                ]
                .align_y(Alignment::Center),
                vim_editor(
                    c,
                    &form.body,
                    vim,
                    VimTarget::InvoiceEmailBody,
                    None,
                    SendMessage::Body,
                    SendMessage::BodyVim,
                )
                .min_height(140)
                .padding(10),
            ]
            .spacing(6),
        )
        .push(
            text(format!("Pièce jointe : {}", form.attachment_name))
                .size(13)
                .color(c.muted),
        );

    if form.ask_password {
        col = col.push(
            column![
                label("Mot de passe de votre messagerie"),
                text_input("Mot de passe d'application", &form.password)
                    .secure(true)
                    .on_input(SendMessage::Password)
                    .padding([10, 12])
                    .style(style::input(c)),
                text("Il sera rangé dans le trousseau de l'ordinateur après un envoi réussi.")
                    .size(12)
                    .color(c.muted),
            ]
            .spacing(6),
        );
    }

    if !form.history.is_empty() {
        let lines = form.history.iter().take(5).map(|e| {
            let result = if e.ok {
                "✓ envoyée".to_string()
            } else {
                format!("✗ échec : {}", e.error)
            };
            text(format!(
                "{} → {} — {result}",
                e.sent_at.format("%d/%m/%Y %H:%M"),
                e.recipient
            ))
            .size(12)
            .color(c.muted)
            .into()
        });
        col = col.push(
            column![
                label("Envois précédents"),
                Column::with_children(lines).spacing(2)
            ]
            .spacing(6),
        );
    }

    if let Some(error) = &form.error {
        col = col.push(
            container(text(error.as_str()).color(c.danger))
                .padding([10, 14])
                .width(Length::Fill)
                .style(style::danger_banner(c)),
        );
    }

    let send_label = if form.sending {
        "Envoi en cours…"
    } else {
        "Envoyer"
    };
    let actions = row![
        space::horizontal(),
        button(text("Annuler").font(SEMIBOLD))
            .padding([8, 16])
            .style(style::secondary_button(c))
            .on_press(SendMessage::Close),
        button(text(send_label).font(SEMIBOLD))
            .padding([8, 16])
            .style(style::primary_button(c))
            .on_press_maybe(form.can_send().then_some(SendMessage::Send)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    super::modal(c, col, actions, 620.0, window_height)
}

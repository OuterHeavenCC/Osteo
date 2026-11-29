//! Une ligne de facture avec ses actions (PDF, envoi, règlement, annulation).
//!
//! Partagée par la page « Factures » et l'onglet « Factures » du dossier
//! patient : une seule implémentation garantit que les deux proposent
//! exactement les mêmes boutons.

use iced::widget::{Row, button, column, container, row, space, text};
use iced::{Alignment, Element, Length};

use super::style;
use crate::app::Message;
use crate::invoicing::is_unpaid;
use crate::model::Invoice;
use crate::model::invoice::PaymentMethod;
use crate::model::invoice_email::EmailStatus;
use crate::theme::{Colors, SEMIBOLD};

/// Ce que montre la troisième colonne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThirdColumn {
    /// Le nom du patient (page « Factures »).
    Patient,
    /// Le libellé de la facture (dossier patient, où le nom serait redondant).
    /// Le dossier est étroit : les boutons passent alors sous la ligne, sinon
    /// les colonnes fixes ne laisseraient aucune place au libellé.
    Label,
}

impl ThirdColumn {
    fn title(self) -> &'static str {
        match self {
            ThirdColumn::Patient => "Patient",
            ThirdColumn::Label => "Libellé",
        }
    }
}

/// Largeur de la colonne des actions, commune à l'en-tête et aux lignes.
const ACTIONS_WIDTH: f32 = 440.0;

/// L'en-tête des colonnes, aligné sur `view`.
pub fn header<'a>(c: &'static Colors, third: ThirdColumn) -> Element<'a, Message> {
    let title = |label: &'a str| text(label).size(12).font(SEMIBOLD).color(c.muted);
    // Dans le dossier, les boutons sont sous la ligne : pas de colonne réservée.
    let actions = match third {
        ThirdColumn::Patient => ACTIONS_WIDTH,
        ThirdColumn::Label => 0.0,
    };
    row![
        title("N°").width(110),
        title("Date").width(100),
        title(third.title()).width(Length::Fill),
        title("Montant").width(110),
        title("Statut").width(100),
        space().width(actions),
    ]
    .spacing(12)
    .into()
}

pub fn view<'a>(
    c: &'static Colors,
    i: &'a Invoice,
    // `None` : pas d'envoi possible (facture d'un praticien retiré, qui
    // partirait de la messagerie d'un autre).
    email: Option<EmailStatus>,
    confirm_cancel: Option<i64>,
    confirm_paid: Option<i64>,
    third: ThirdColumn,
) -> Element<'a, Message> {
    let Some(id) = i.id else {
        return space().into();
    };

    let (tag_bg, tag_fg) = match i.status_label() {
        "Payée" => (c.accent_soft, c.accent_text),
        "Impayée" => (c.danger_soft, c.danger),
        _ => (c.chip, c.muted),
    };
    let status = container(text(i.status_label()).size(12).font(SEMIBOLD).color(tag_fg))
        .padding([3, 8])
        .style(style::tag(c, tag_bg));

    let mut actions = Row::new().spacing(6).align_y(Alignment::Center);
    actions = actions.push(small_button(c, "PDF", Message::OpenInvoicePdf(id)));
    // Envoi par e-mail : toujours cliquable, pour (r)envoyer.
    if let Some(email) = email {
        let (label, sent_style) = match &email {
            EmailStatus::Never => ("Envoyer".to_string(), None),
            EmailStatus::Sent(at) => (format!("Envoyée le {}", at.format("%d/%m")), Some(true)),
            EmailStatus::Failed(_) => ("Échec de l'envoi".to_string(), Some(false)),
        };
        let send = button(text(label).size(13))
            .padding([5, 10])
            .on_press(Message::OpenSendInvoice(id));
        actions = actions.push(match sent_style {
            None => send.style(style::secondary_button(c)),
            Some(true) => send.style(style::success_button(c)),
            Some(false) => send.style(style::alert_button(c, false)),
        });
    }
    if is_unpaid(i) {
        // Encaissement en deux temps : on choisit comment le patient a payé.
        actions = if confirm_paid == Some(id) {
            let mut choice = actions.push(text("Réglée par :").size(13).color(c.text));
            for method in PaymentMethod::ALL {
                choice = choice.push(small_button(
                    c,
                    method.label(),
                    Message::MarkInvoicePaid(id, method),
                ));
            }
            choice.push(small_button(c, "Annuler", Message::AbortInvoicePayment))
        } else {
            actions.push(small_button(
                c,
                "Marquer payée",
                Message::AskInvoicePayment(id),
            ))
        };
    }
    // `is_cancelled` couvre aussi les factures remplacées (ancien LibreOsteo).
    if !i.is_credit_note() && !i.is_cancelled() {
        // Annulation en deux temps, pour éviter un clic malheureux.
        actions = if confirm_cancel == Some(id) {
            actions
                .push(text("Émettre un avoir ?").size(13).color(c.danger))
                .push(small_button(c, "Oui", Message::ConfirmCancelInvoice(id)))
                .push(small_button(c, "Non", Message::AbortCancelInvoice))
        } else {
            actions.push(small_button(c, "Annuler…", Message::AskCancelInvoice(id)))
        };
    }

    let third_text = match third {
        ThirdColumn::Patient => i.patient_name(),
        ThirdColumn::Label => i.snapshot.label.clone(),
    };
    let muted_if_void = if i.is_cancelled() { c.muted } else { c.text };
    let line = row![
        text(i.number())
            .font(SEMIBOLD)
            .color(muted_if_void)
            .width(110),
        text(i.date.format("%d/%m/%Y").to_string())
            .color(muted_if_void)
            .width(100),
        text(third_text).color(muted_if_void).width(Length::Fill),
        text(i.amount.to_string()).color(muted_if_void).width(110),
        container(status).width(100),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    match third {
        ThirdColumn::Patient => line
            .push(container(actions).width(ACTIONS_WIDTH))
            .padding([6, 0])
            .into(),
        ThirdColumn::Label => column![line, actions].spacing(6).padding([8, 0]).into(),
    }
}

fn small_button<'a>(c: &'static Colors, label: &'a str, message: Message) -> Element<'a, Message> {
    button(text(label).size(13))
        .padding([5, 10])
        .style(style::secondary_button(c))
        .on_press(message)
        .into()
}

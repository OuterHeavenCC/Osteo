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

// Largeurs des colonnes, communes à l'en-tête et aux lignes.
const NUMBER_WIDTH: f32 = 110.0;
const DATE_WIDTH: f32 = 100.0;
const AMOUNT_WIDTH: f32 = 110.0;
const STATUS_WIDTH: f32 = 100.0;
const ACTIONS_WIDTH: f32 = 440.0;
const COLUMN_SPACING: f32 = 12.0;

/// Largeur prise par tout ce qui n'est pas la troisième colonne, quand les
/// actions sont au bout de la ligne : 5 colonnes fixes et 5 espacements.
const FIXED_WIDTH: f32 =
    NUMBER_WIDTH + DATE_WIDTH + AMOUNT_WIDTH + STATUS_WIDTH + ACTIONS_WIDTH + 5.0 * COLUMN_SPACING;

/// Place minimale laissée à la troisième colonne : de quoi afficher
/// « Consultation d'ostéopathie » sur une ligne.
pub const LABEL_MIN_WIDTH: f32 = 220.0;

/// Où mettre les boutons d'une facture.
///
/// Le choix se recalcule à chaque affichage à partir de la largeur
/// disponible ; il n'est jamais stocké. La même valeur sert à l'en-tête et à
/// toutes les lignes d'une liste, pour que les colonnes restent alignées.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionsPlacement {
    /// Au bout de la ligne, dans une colonne de `ACTIONS_WIDTH`.
    Inline,
    /// Sous la ligne : quand la place manque (dossier patient dans une
    /// fenêtre étroite), sinon le libellé n'aurait plus aucune place.
    Below,
}

impl ActionsPlacement {
    /// `width` : largeur disponible pour une ligne.
    pub fn for_row_width(width: f32) -> Self {
        if width >= FIXED_WIDTH + LABEL_MIN_WIDTH {
            ActionsPlacement::Inline
        } else {
            ActionsPlacement::Below
        }
    }
}

/// L'en-tête des colonnes, aligné sur `view`.
pub fn header<'a>(
    c: &'static Colors,
    third: ThirdColumn,
    placement: ActionsPlacement,
) -> Element<'a, Message> {
    let title = |label: &'a str| text(label).size(12).font(SEMIBOLD).color(c.muted);
    // Boutons sous la ligne : pas de colonne réservée.
    let actions = match placement {
        ActionsPlacement::Inline => ACTIONS_WIDTH,
        ActionsPlacement::Below => 0.0,
    };
    row![
        title("N°").width(NUMBER_WIDTH),
        title("Date").width(DATE_WIDTH),
        title(third.title()).width(Length::Fill),
        title("Montant").width(AMOUNT_WIDTH),
        title("Statut").width(STATUS_WIDTH),
        space().width(actions),
    ]
    .spacing(COLUMN_SPACING)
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
    placement: ActionsPlacement,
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
            .width(NUMBER_WIDTH),
        text(i.date.format("%d/%m/%Y").to_string())
            .color(muted_if_void)
            .width(DATE_WIDTH),
        text(third_text).color(muted_if_void).width(Length::Fill),
        text(i.amount.to_string())
            .color(muted_if_void)
            .width(AMOUNT_WIDTH),
        container(status).width(STATUS_WIDTH),
    ]
    .spacing(COLUMN_SPACING)
    .align_y(Alignment::Center);
    // Les confirmations dépliées (« Réglée par : … », « Émettre un avoir ? »)
    // passent à la ligne dans leur colonne au lieu de déborder.
    let actions = actions.wrap().vertical_spacing(6);
    match placement {
        ActionsPlacement::Inline => line
            .push(container(actions).width(ACTIONS_WIDTH))
            .padding([6, 0])
            .into(),
        ActionsPlacement::Below => column![line, actions].spacing(6).padding([8, 0]).into(),
    }
}

fn small_button<'a>(c: &'static Colors, label: &'a str, message: Message) -> Element<'a, Message> {
    button(text(label).size(13))
        .padding([5, 10])
        .style(style::secondary_button(c))
        .on_press(message)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::patient_view::DOSSIER_ROW_INSET;

    #[test]
    fn fixed_width_couvre_toutes_les_colonnes() {
        assert_eq!(FIXED_WIDTH, 920.0);
    }

    #[test]
    fn en_dessous_du_seuil_les_boutons_passent_dessous() {
        let seuil = FIXED_WIDTH + LABEL_MIN_WIDTH;
        assert_eq!(
            ActionsPlacement::for_row_width(seuil - 1.0),
            ActionsPlacement::Below
        );
        assert_eq!(
            ActionsPlacement::for_row_width(0.0),
            ActionsPlacement::Below
        );
    }

    #[test]
    fn au_seuil_les_boutons_sont_sur_la_ligne() {
        assert_eq!(
            ActionsPlacement::for_row_width(FIXED_WIDTH + LABEL_MIN_WIDTH),
            ActionsPlacement::Inline
        );
    }

    #[test]
    fn ecran_du_praticien() {
        // Dossier d'environ 1 335 px (écran de 1 870 px).
        assert_eq!(
            ActionsPlacement::for_row_width(1335.0 - DOSSIER_ROW_INSET),
            ActionsPlacement::Inline
        );
    }

    #[test]
    fn fenetre_par_defaut() {
        // Fenêtre de 1 280 px : dossier d'environ 747 px.
        assert_eq!(
            ActionsPlacement::for_row_width(747.0 - DOSSIER_ROW_INSET),
            ActionsPlacement::Below
        );
    }
}

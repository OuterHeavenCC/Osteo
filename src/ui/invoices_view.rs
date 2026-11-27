//! La page « Factures » : toutes les factures et avoirs, avec les actions
//! de suivi (règlement, annulation, PDF).

use chrono::{Datelike, Local, NaiveDate};
use iced::widget::{Column, Row, button, column, container, row, scrollable, space, text};
use iced::{Alignment, Element, Length};

use super::style;
use crate::app::Message;
use crate::model::{Amount, Invoice};
use crate::theme::{BOLD, Colors, SEMIBOLD};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Unpaid,
}

/// Une facture « à encaisser » : facture (pas un avoir), non annulée, non réglée.
fn is_unpaid(i: &Invoice) -> bool {
    !i.is_credit_note() && !i.is_cancelled() && i.paid_on.is_none()
}

/// Chiffre d'affaires du mois de `today` : factures moins avoirs. Une facture
/// remplacée par une autre (ancien mode LibreOsteo, sans avoir) ne compte pas.
fn month_total(invoices: &[Invoice], today: NaiveDate) -> Amount {
    invoices
        .iter()
        .filter(|i| !i.is_replaced())
        .filter(|i| i.date.year() == today.year() && i.date.month() == today.month())
        .map(|i| i.amount)
        .sum()
}

pub fn view<'a>(
    c: &'static Colors,
    invoices: &'a [Invoice],
    filter: Filter,
    confirm_cancel: Option<i64>,
) -> Element<'a, Message> {
    let today = Local::now().date_naive();
    // Chiffre d'affaires du mois : factures moins avoirs, datés de ce mois-ci.
    let month_total = month_total(invoices, today);
    let unpaid: Vec<&Invoice> = invoices.iter().filter(|i| is_unpaid(i)).collect();
    let unpaid_total: Amount = unpaid.iter().map(|i| i.amount).sum();

    let stats = row![
        stat(c, "Facturé ce mois-ci", month_total.to_string()),
        stat(
            c,
            "À encaisser",
            format!("{unpaid_total} · {} facture(s)", unpaid.len())
        ),
    ]
    .spacing(16);

    let filters = Row::with_children(
        [(Filter::All, "Toutes"), (Filter::Unpaid, "À encaisser")].map(|(f, label)| {
            button(text(label).size(13))
                .padding([8, 12])
                .style(style::choice(c, filter == f))
                .on_press(Message::InvoiceFilter(f))
                .into()
        }),
    )
    .spacing(6);

    let shown: Vec<&Invoice> = invoices
        .iter()
        .filter(|i| filter == Filter::All || is_unpaid(i))
        .collect();

    let list: Element<'a, Message> = if shown.is_empty() {
        text(match filter {
            Filter::All => "Aucune facture pour l'instant. On facture depuis une consultation.",
            Filter::Unpaid => "Tout est encaissé.",
        })
        .color(c.muted)
        .into()
    } else {
        let header = row![
            text("N°").size(12).font(SEMIBOLD).color(c.muted).width(110),
            text("Date")
                .size(12)
                .font(SEMIBOLD)
                .color(c.muted)
                .width(100),
            text("Patient")
                .size(12)
                .font(SEMIBOLD)
                .color(c.muted)
                .width(Length::Fill),
            text("Montant")
                .size(12)
                .font(SEMIBOLD)
                .color(c.muted)
                .width(110),
            text("Statut")
                .size(12)
                .font(SEMIBOLD)
                .color(c.muted)
                .width(100),
            space().width(300),
        ]
        .spacing(12);
        let rows = shown.into_iter().map(|i| invoice_row(c, i, confirm_cancel));
        column![
            header,
            super::hline(c),
            Column::with_children(rows).spacing(2)
        ]
        .spacing(8)
        .into()
    };

    scrollable(
        container(
            column![
                text("Factures").size(22).font(BOLD).color(c.text),
                stats,
                filters,
                container(list)
                    .padding([18, 22])
                    .width(Length::Fill)
                    .style(style::card(c)),
            ]
            .spacing(20)
            .max_width(1200),
        )
        .padding([24, 32]),
    )
    .height(Length::Fill)
    .into()
}

fn stat<'a>(c: &'static Colors, label: &'a str, value: String) -> Element<'a, Message> {
    container(
        column![
            text(label).size(12).font(SEMIBOLD).color(c.muted),
            text(value).size(20).font(BOLD).color(c.text),
        ]
        .spacing(4),
    )
    .padding([14, 18])
    .width(Length::Fill)
    .style(style::card(c))
    .into()
}

fn invoice_row<'a>(
    c: &'static Colors,
    i: &'a Invoice,
    confirm_cancel: Option<i64>,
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
    if is_unpaid(i) {
        actions = actions.push(small_button(
            c,
            "Marquer payée",
            Message::MarkInvoicePaid(id),
        ));
    }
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

    let muted_if_void = if i.is_cancelled() { c.muted } else { c.text };
    row![
        text(i.number())
            .font(SEMIBOLD)
            .color(muted_if_void)
            .width(110),
        text(i.date.format("%d/%m/%Y").to_string())
            .color(muted_if_void)
            .width(100),
        text(i.patient_name())
            .color(muted_if_void)
            .width(Length::Fill),
        text(i.amount.to_string()).color(muted_if_void).width(110),
        container(status).width(100),
        container(actions).width(300),
    ]
    .spacing(12)
    .padding([6, 0])
    .align_y(Alignment::Center)
    .into()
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
    use crate::model::Patient;
    use crate::model::invoice::{InvoiceKind, Issuer, PatientSnapshot, PaymentMethod, Snapshot};

    fn invoice(id: i64, cents: i64, date: NaiveDate) -> Invoice {
        Invoice {
            id: Some(id),
            practitioner_id: 1,
            cabinet_id: None,
            kind: InvoiceKind::Invoice,
            year: date.year(),
            sequence: id,
            date: date.and_hms_opt(10, 0, 0).unwrap(),
            patient_id: 1,
            consultation_id: None,
            amount: Amount(cents),
            payment_method: PaymentMethod::Card,
            paid_on: None,
            cancels: None,
            cancelled_by: None,
            cancelled_by_kind: None,
            snapshot: Snapshot {
                issuer: Issuer::default(),
                patient: PatientSnapshot::from(&Patient::new("Martin", "Léa", date)),
                label: "Consultation".into(),
                service_date: date,
                rate: None,
                original_number: None,
                replaces: None,
            },
        }
    }

    #[test]
    fn total_du_mois() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 27).unwrap();
        let annulee = Invoice {
            cancelled_by: Some(2),
            cancelled_by_kind: Some(InvoiceKind::CreditNote),
            ..invoice(1, 6000, today)
        };
        let avoir = Invoice {
            kind: InvoiceKind::CreditNote,
            cancels: Some(1),
            ..invoice(2, -6000, today)
        };
        let remplacee = Invoice {
            cancelled_by: Some(4),
            cancelled_by_kind: Some(InvoiceKind::Invoice),
            ..invoice(3, 5000, today)
        };
        let remplacante = Invoice {
            cancels: Some(3),
            ..invoice(4, 5500, today)
        };
        let ancienne = invoice(5, 4000, NaiveDate::from_ymd_opt(2026, 10, 1).unwrap());
        let total = month_total(&[annulee, avoir, remplacee, remplacante, ancienne], today);
        assert_eq!(total, Amount(5500));
    }
}

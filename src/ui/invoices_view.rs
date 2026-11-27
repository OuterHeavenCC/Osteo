//! La page « Factures » : toutes les factures et avoirs, avec les actions
//! de suivi (règlement, annulation, PDF).

use std::collections::HashMap;

use chrono::{Local, NaiveDate};
use iced::widget::{
    Column, Row, button, checkbox, column, container, row, scrollable, space, text,
};
use iced::{Alignment, Element, Length};

use super::style;
use crate::app::Message;
use crate::model::invoice_email::EmailStatus;
use crate::model::{Amount, Invoice};
use crate::theme::{BOLD, Colors, SEMIBOLD};

pub use crate::invoicing::Filter;
use crate::invoicing::{PeriodKind, Selection, is_unpaid, total};
use crate::ui::calendar::{self, Calendar};

pub fn view<'a>(
    c: &'static Colors,
    invoices: &'a [Invoice],
    selection: &Selection,
    calendar: &Calendar,
    statuses: &HashMap<i64, EmailStatus>,
    confirm_cancel: Option<i64>,
) -> Element<'a, Message> {
    let today = Local::now().date_naive();
    let filter = selection.filter;
    let shown: Vec<&Invoice> = selection.apply(invoices);
    let period_total = total(&shown);
    // « À encaisser » : toutes périodes confondues.
    let unpaid: Vec<&Invoice> = invoices.iter().filter(|i| is_unpaid(i)).collect();
    let unpaid_total: Amount = unpaid.iter().map(|i| i.amount).sum();

    let stats = row![
        stat(
            c,
            "Total de la période",
            format!("{period_total} · {} pièce(s)", shown.len())
        ),
        stat(
            c,
            "À encaisser (toutes périodes)",
            format!("{unpaid_total} · {} facture(s)", unpaid.len())
        ),
    ]
    .spacing(16);

    let period = period_bar(c, selection, calendar, today);

    let filters = row![
        Row::with_children(
            [(Filter::All, "Toutes"), (Filter::Unpaid, "À encaisser")].map(|(f, label)| {
                button(text(label).size(13))
                    .padding([8, 12])
                    .style(style::choice(c, filter == f))
                    .on_press(Message::InvoiceFilter(f))
                    .into()
            })
        )
        .spacing(6),
        checkbox(selection.cashed_only)
            .label("Uniquement les encaissements")
            .on_toggle(Message::CashedOnly)
            .size(16)
            .text_size(13),
        space::horizontal(),
        button(text("Exporter en CSV").size(13))
            .padding([8, 12])
            .style(style::secondary_button(c))
            .on_press(Message::ExportCsv { anonymized: false }),
        button(text("Exporter en CSV anonymisé").size(13))
            .padding([8, 12])
            .style(style::secondary_button(c))
            .on_press(Message::ExportCsv { anonymized: true }),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let list: Element<'a, Message> = if shown.is_empty() {
        text(if invoices.is_empty() {
            "Aucune facture pour l'instant. On facture depuis une consultation."
        } else if filter == Filter::Unpaid {
            "Tout est encaissé sur cette période."
        } else {
            "Aucune facture sur cette période."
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
            space().width(440),
        ]
        .spacing(12);
        let rows = shown.into_iter().map(|i| {
            let status =
                i.id.and_then(|id| statuses.get(&id))
                    .cloned()
                    .unwrap_or_default();
            invoice_row(c, i, status, confirm_cancel)
        });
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
                period,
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

/// Mois / Année / Personnalisée, puis ‹ titre › ou le calendrier.
fn period_bar<'a>(
    c: &'static Colors,
    selection: &Selection,
    cal: &Calendar,
    today: NaiveDate,
) -> Element<'a, Message> {
    let p = selection.period;
    let kinds = Row::with_children(PeriodKind::ALL.map(|kind| {
        // « Personnalisée » est aussi actif pendant le choix des dates.
        let active = p.kind == kind || (kind == PeriodKind::Custom && cal.open);
        button(text(kind.label()).size(13))
            .padding([8, 12])
            .style(style::choice(c, active))
            .on_press(Message::InvoicePeriodKind(kind))
            .into()
    }))
    .spacing(6);
    let small = |label: &'a str, message: Message| {
        button(text(label).size(13))
            .padding([8, 12])
            .style(style::secondary_button(c))
            .on_press(message)
    };
    let mut bar = row![kinds].spacing(16).align_y(Alignment::Center);
    bar = if p.kind == PeriodKind::Custom {
        let arrow = if cal.open { "▴" } else { "▾" };
        bar.push(small_owned(
            c,
            format!("{} {arrow}", p.title(today)),
            Message::Calendar(calendar::CalendarMessage::Toggle),
        ))
    } else {
        bar.push(
            row![
                small("‹", Message::InvoicePeriodShift(-1)),
                text(p.title(today)).font(SEMIBOLD).color(c.text),
                small("›", Message::InvoicePeriodShift(1)),
                small("Aujourd'hui", Message::InvoicePeriodToday),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
    };
    let mut col = column![bar].spacing(12);
    if cal.open {
        let current = (p.kind == PeriodKind::Custom).then(|| p.bounds());
        col = col.push(calendar::view(c, cal, current).map(Message::Calendar));
    }
    col.into()
}

fn small_owned<'a>(c: &'static Colors, label: String, message: Message) -> Element<'a, Message> {
    button(text(label).size(13))
        .padding([8, 12])
        .style(style::secondary_button(c))
        .on_press(message)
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
    email: EmailStatus,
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
    // Envoi par e-mail : toujours cliquable, pour (r)envoyer.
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
        container(actions).width(440),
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

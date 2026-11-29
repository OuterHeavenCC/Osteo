//! La page « Factures » : toutes les factures et avoirs, avec les actions
//! de suivi (règlement, annulation, PDF), paginées par 20, 50 ou 100.

use std::collections::HashMap;

use chrono::{Local, NaiveDate};
use iced::widget::{
    Column, Row, button, checkbox, column, container, pick_list, row, scrollable, space, text,
};
use iced::{Alignment, Element, Length};

use super::invoice_row::{self, ActionsPlacement, ThirdColumn};
use super::layout::{Content, Layout, WidthClass};
use super::style;
use crate::app::Message;
use crate::model::invoice_email::EmailStatus;
use crate::model::{Amount, Invoice};
use crate::theme::{BOLD, Colors, SEMIBOLD};

pub use crate::invoicing::Filter;
use crate::invoicing::{Pager, PagerTarget, PeriodKind, Selection, is_unpaid, total};
use crate::ui::calendar::{self, Calendar};

/// Un choix de « Factures de » : le praticien connecté (`id: None`) ou un
/// praticien retiré.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerChoice {
    pub id: Option<i64>,
    pub label: String,
}

impl std::fmt::Display for OwnerChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// Les choix « Factures de » : vide si l'on n'a rien d'autre que ses
/// propres factures à afficher.
pub fn owner_choices(retired: &[(i64, String)]) -> Vec<OwnerChoice> {
    if retired.is_empty() {
        return Vec::new();
    }
    std::iter::once(OwnerChoice {
        id: None,
        label: "Mes factures".into(),
    })
    .chain(retired.iter().map(|(id, name)| OwnerChoice {
        id: Some(*id),
        label: format!("{name} (accès retiré)"),
    }))
    .collect()
}

// Chaque argument est un morceau d'état distinct de l'application ; les
// regrouper dans une structure n'apporterait rien ici.
#[allow(clippy::too_many_arguments)]
pub fn view<'a>(
    c: &'static Colors,
    invoices: &'a [Invoice],
    selection: &Selection,
    calendar: &Calendar,
    statuses: &HashMap<i64, EmailStatus>,
    confirm_cancel: Option<i64>,
    confirm_paid: Option<i64>,
    pager: &Pager,
    owners: Vec<OwnerChoice>,
    owner: Option<i64>,
    layout: Layout,
) -> Element<'a, Message> {
    let today = Local::now().date_naive();
    // Les boutons restent au bout de la ligne, sauf en fenêtre étroite où
    // la ligne n'a plus la place : ils passent alors dessous.
    let placement = if layout.width == WidthClass::Narrow {
        ActionsPlacement::Below
    } else {
        ActionsPlacement::Inline
    };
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
        let n = shown.len();
        let rows = pager.slice(&shown).iter().map(|i| {
            // Les factures d'un praticien retiré ne s'envoient pas.
            let status = owner.is_none().then(|| {
                i.id.and_then(|id| statuses.get(&id))
                    .cloned()
                    .unwrap_or_default()
            });
            invoice_row::view(
                c,
                i,
                status,
                confirm_cancel,
                confirm_paid,
                ThirdColumn::Patient,
                placement,
            )
        });
        column![
            invoice_row::header(c, ThirdColumn::Patient, placement),
            super::hline(c),
            Column::with_children(rows).spacing(2),
            super::pager::view(c, pager, n, PagerTarget::Invoices),
        ]
        .spacing(8)
        .into()
    };

    scrollable(
        container(
            column![
                title_bar(c, owners, owner),
                period,
                stats,
                filters,
                container(list)
                    .padding([18, 22])
                    .width(Length::Fill)
                    .style(style::card(c)),
            ]
            .spacing(20)
            .max_width(layout.content_max_width(Content::ListPage)),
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

/// Le titre, et le choix « Factures de » s'il y a lieu (administrateur, avec
/// des praticiens retirés).
fn title_bar<'a>(
    c: &'static Colors,
    owners: Vec<OwnerChoice>,
    owner: Option<i64>,
) -> Element<'a, Message> {
    let title = text("Factures").size(22).font(BOLD).color(c.text);
    if owners.is_empty() {
        return title.into();
    }
    let current = owners.iter().find(|o| o.id == owner).cloned();
    row![
        title,
        space::horizontal(),
        text("Factures de").font(SEMIBOLD).color(c.text),
        pick_list(owners, current, |o: OwnerChoice| Message::InvoiceOwner(
            o.id
        ))
        .padding([8, 12])
        .style(style::dropdown(c))
        .menu_style(style::dropdown_menu(c)),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

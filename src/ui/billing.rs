//! Le panneau « Facturation » affiché sous la consultation ouverte.

use iced::widget::{Row, button, checkbox, column, container, row, space, text, text_input};
use iced::{Alignment, Element, Length};

use super::style;
use crate::model::Invoice;
use crate::model::invoice::PaymentMethod;
use crate::model::{Amount, Settings};
use crate::theme::{BOLD, Colors, SEMIBOLD};

#[derive(Debug, Clone)]
pub enum BillingMessage {
    /// Ouvre le brouillon de facture.
    Start,
    AmountChanged(String),
    MethodPicked(PaymentMethod),
    PaidToggled(bool),
    Issue,
    Abort,
    OpenPdf(i64),
    GoToSettings,
}

/// La facture en préparation (pas encore émise).
pub struct InvoiceDraft {
    pub amount: String,
    pub method: PaymentMethod,
    /// Réglée tout de suite (cas le plus courant au cabinet).
    pub paid: bool,
    pub error: Option<String>,
}

impl InvoiceDraft {
    pub fn new(settings: &Settings) -> Self {
        Self {
            amount: settings.default_amount.to_input(),
            method: PaymentMethod::Card,
            paid: true,
            error: None,
        }
    }

    pub fn update(&mut self, message: BillingMessage) {
        match message {
            BillingMessage::AmountChanged(amount) => self.amount = amount,
            BillingMessage::MethodPicked(method) => self.method = method,
            BillingMessage::PaidToggled(paid) => self.paid = paid,
            _ => {}
        }
    }

    pub fn amount(&self) -> Result<Amount, String> {
        Amount::parse(&self.amount)
            .filter(|a| a.cents() > 0)
            .ok_or_else(|| "Montant invalide (exemple : 60 ou 55,50).".to_string())
    }
}

/// Ce que le panneau doit montrer.
pub enum Billing<'a> {
    /// La consultation a déjà une facture en vigueur.
    Invoiced(&'a Invoice),
    /// Une facture est en préparation.
    Draft(&'a InvoiceDraft),
    /// Il manque des paramètres obligatoires pour facturer.
    MissingSettings(Vec<&'static str>),
    /// Rien encore : on propose de facturer.
    Ready,
}

pub fn view<'a>(c: &'static Colors, billing: Billing<'a>) -> Element<'a, BillingMessage> {
    let content: Element<'a, BillingMessage> = match billing {
        Billing::Invoiced(invoice) => row![
            column![
                text(format!("Facture n° {}", invoice.number())).font(SEMIBOLD).color(c.text),
                text(format!(
                    "{} · {} · {}",
                    invoice.amount,
                    invoice.payment_method.label(),
                    invoice.status_label()
                ))
                .size(13)
                .color(c.muted),
            ]
            .spacing(2),
            space::horizontal(),
            button(text("Ouvrir le PDF").font(SEMIBOLD))
                .padding([8, 14])
                .style(style::secondary_button(c))
                .on_press_maybe(invoice.id.map(BillingMessage::OpenPdf)),
        ]
        .align_y(Alignment::Center)
        .into(),

        Billing::MissingSettings(missing) => row![
            text(format!("Pour facturer, complétez les paramètres : {}.", missing.join(", ")))
                .color(c.muted)
                .width(Length::Fill),
            button(text("Ouvrir les paramètres").font(SEMIBOLD))
                .padding([8, 14])
                .style(style::secondary_button(c))
                .on_press(BillingMessage::GoToSettings),
        ]
        .spacing(16)
        .align_y(Alignment::Center)
        .into(),

        Billing::Ready => row![
            text("Pas encore facturée.").color(c.muted),
            space::horizontal(),
            button(text("Facturer…").font(SEMIBOLD))
                .padding([10, 18])
                .style(style::primary_button(c))
                .on_press(BillingMessage::Start),
        ]
        .align_y(Alignment::Center)
        .into(),

        Billing::Draft(draft) => draft_view(c, draft),
    };

    container(column![text("Facturation").size(16).font(BOLD).color(c.text), content].spacing(14))
        .padding([18, 22])
        .width(Length::Fill)
        .style(style::card(c))
        .into()
}

fn draft_view<'a>(c: &'static Colors, draft: &'a InvoiceDraft) -> Element<'a, BillingMessage> {
    let methods = Row::with_children(PaymentMethod::ALL.into_iter().map(|method| {
        button(text(method.label()).size(13))
            .padding([8, 12])
            .style(style::choice(c, draft.method == method))
            .on_press(BillingMessage::MethodPicked(method))
            .into()
    }))
    .spacing(6);

    let mut col = column![
        row![
            column![
                text("Montant (€)").size(13).font(SEMIBOLD).color(c.text),
                text_input("60", &draft.amount)
                    .on_input(BillingMessage::AmountChanged)
                    .padding([10, 12])
                    .width(120)
                    .style(style::input(c)),
            ]
            .spacing(6),
            column![text("Moyen de paiement").size(13).font(SEMIBOLD).color(c.text), methods].spacing(6),
        ]
        .spacing(24),
        checkbox(draft.paid)
            .label("Réglée aujourd'hui")
            .on_toggle(BillingMessage::PaidToggled),
    ]
    .spacing(16);

    if let Some(error) = &draft.error {
        col = col.push(text(error.as_str()).color(c.danger));
    }

    col.push(
        row![
            text("La consultation sera clôturée. Une facture émise ne peut plus être modifiée, seulement annulée par un avoir.")
                .size(12)
                .color(c.muted)
                .width(Length::Fill),
            button(text("Annuler").font(SEMIBOLD))
                .padding([10, 16])
                .style(style::secondary_button(c))
                .on_press(BillingMessage::Abort),
            button(text("Émettre la facture").font(SEMIBOLD))
                .padding([10, 18])
                .style(style::primary_button(c))
                .on_press(BillingMessage::Issue),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .into()
}

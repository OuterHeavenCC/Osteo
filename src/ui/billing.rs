//! Le panneau « Facturation » affiché sous la consultation ouverte.

use iced::widget::{Row, button, checkbox, column, container, row, space, text, text_input};
use iced::{Alignment, Element, Length};

use super::style;
use crate::model::Amount;
use crate::model::Invoice;
use crate::model::invoice::PaymentMethod;
use crate::model::practitioner::{Profile, Rate};
use crate::theme::{BOLD, Colors, SEMIBOLD};

#[derive(Debug, Clone)]
pub enum BillingMessage {
    /// Ouvre le brouillon de facture.
    Start,
    /// Applique un tarif prédéfini (position dans la liste des tarifs).
    RatePicked(usize),
    LabelChanged(String),
    AmountChanged(String),
    MethodPicked(PaymentMethod),
    PaidToggled(bool),
    Issue,
    Abort,
    OpenPdf(i64),
    /// Ouvre la page où compléter ce qui manque (profil ou cabinet).
    GoToSettings,
}

/// La facture en préparation (pas encore émise).
pub struct InvoiceDraft {
    /// Le tarif choisi : son nom est gardé dans la facture (statistiques).
    pub rate: Option<String>,
    /// Désignation imprimée, pré-remplie par le tarif mais modifiable.
    pub label: String,
    pub amount: String,
    pub method: PaymentMethod,
    /// Réglée tout de suite (cas le plus courant au cabinet).
    pub paid: bool,
    pub error: Option<String>,
}

impl InvoiceDraft {
    pub fn new(profile: &Profile) -> Self {
        let mut draft = Self {
            rate: None,
            label: String::new(),
            amount: String::new(),
            method: PaymentMethod::Card,
            paid: true,
            error: None,
        };
        draft.apply(&profile.default_rate());
        draft
    }

    /// Remplit le brouillon avec un tarif prédéfini.
    fn apply(&mut self, rate: &Rate) {
        self.rate = Some(rate.name.clone());
        self.label = rate.label.clone();
        self.amount = rate.amount.to_input();
    }

    pub fn update(&mut self, message: BillingMessage, rates: &[Rate]) {
        match message {
            BillingMessage::RatePicked(index) => {
                if let Some(rate) = rates.get(index) {
                    self.apply(rate);
                }
            }
            BillingMessage::LabelChanged(label) => self.label = label,
            BillingMessage::AmountChanged(amount) => self.amount = amount,
            BillingMessage::MethodPicked(method) => self.method = method,
            BillingMessage::PaidToggled(paid) => self.paid = paid,
            _ => {}
        }
    }

    pub fn label(&self) -> Result<String, String> {
        let label = self.label.trim();
        if label.is_empty() {
            Err("La désignation de l'acte est obligatoire.".into())
        } else {
            Ok(label.to_string())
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
    /// Une facture est en préparation (avec les tarifs proposés).
    Draft(&'a InvoiceDraft, &'a [Rate]),
    /// Il manque des paramètres obligatoires pour facturer.
    MissingSettings(Vec<&'static str>),
    /// Rien encore : on propose de facturer.
    Ready,
}

pub fn view<'a>(c: &'static Colors, billing: Billing<'a>) -> Element<'a, BillingMessage> {
    let content: Element<'a, BillingMessage> = match billing {
        Billing::Invoiced(invoice) => row![
            column![
                text(format!("Facture n° {}", invoice.number()))
                    .font(SEMIBOLD)
                    .color(c.text),
                // Le moyen de paiement n'a de sens qu'une fois la facture réglée.
                text(if invoice.paid_on.is_some() {
                    format!(
                        "{} · {} · {}",
                        invoice.amount,
                        invoice.payment_method.label(),
                        invoice.status_label()
                    )
                } else {
                    format!("{} · {}", invoice.amount, invoice.status_label())
                })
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
            text(format!(
                "Pour facturer, complétez les paramètres : {}.",
                missing.join(", ")
            ))
            .color(c.muted)
            .width(Length::Fill),
            button(text("Compléter").font(SEMIBOLD))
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

        Billing::Draft(draft, rates) => draft_view(c, draft, rates),
    };

    container(
        column![
            text("Facturation").size(16).font(BOLD).color(c.text),
            content
        ]
        .spacing(14),
    )
    .padding([18, 22])
    .width(Length::Fill)
    .style(style::card(c))
    .into()
}

fn draft_view<'a>(
    c: &'static Colors,
    draft: &'a InvoiceDraft,
    rates: &'a [Rate],
) -> Element<'a, BillingMessage> {
    // Un bouton par tarif ; `.wrap()` passe à la ligne s'il y en a beaucoup.
    let presets = Row::with_children(rates.iter().enumerate().map(|(index, rate)| {
        button(text(format!("{} · {}", rate.name, rate.amount)).size(13))
            .padding([8, 12])
            .style(style::choice(
                c,
                draft.rate.as_deref() == Some(rate.name.as_str()),
            ))
            .on_press(BillingMessage::RatePicked(index))
            .into()
    }))
    .spacing(6)
    .wrap()
    .vertical_spacing(6);

    let methods = Row::with_children(PaymentMethod::ALL.into_iter().map(|method| {
        button(text(method.label()).size(13))
            .padding([8, 12])
            .style(style::choice(c, draft.method == method))
            .on_press(BillingMessage::MethodPicked(method))
            .into()
    }))
    .spacing(6);

    let mut col = column![
        column![text("Tarif").size(13).font(SEMIBOLD).color(c.text), presets].spacing(6),
        row![
            column![
                text("Désignation sur la facture")
                    .size(13)
                    .font(SEMIBOLD)
                    .color(c.text),
                text_input("Consultation d'ostéopathie", &draft.label)
                    .on_input(BillingMessage::LabelChanged)
                    .padding([10, 12])
                    .style(style::input(c)),
            ]
            .spacing(6)
            .width(Length::Fill),
            column![
                text("Montant (€)").size(13).font(SEMIBOLD).color(c.text),
                text_input("60", &draft.amount)
                    .on_input(BillingMessage::AmountChanged)
                    .padding([10, 12])
                    .width(120)
                    .style(style::input(c)),
            ]
            .spacing(6),
        ]
        .spacing(16),
        checkbox(draft.paid)
            .label("Réglée aujourd'hui")
            .on_toggle(BillingMessage::PaidToggled),
    ]
    .spacing(16);

    // Non réglée : le moyen de paiement sera choisi à l'encaissement.
    if draft.paid {
        col = col.push(
            column![
                text("Moyen de paiement")
                    .size(13)
                    .font(SEMIBOLD)
                    .color(c.text),
                methods
            ]
            .spacing(6),
        );
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Profile {
        Profile {
            rates: vec![
                Rate::standard(),
                Rate {
                    name: "Enfant".into(),
                    label: "Consultation enfant".into(),
                    amount: Amount(5000),
                },
            ],
            default_rate: 0,
            ..Profile::default()
        }
    }

    #[test]
    fn le_tarif_par_defaut_est_pre_rempli() {
        let draft = InvoiceDraft::new(&settings());
        assert_eq!(draft.rate.as_deref(), Some("Consultation"));
        assert_eq!(draft.amount().unwrap(), Amount(6000));
    }

    #[test]
    fn choisir_un_tarif_remplit_montant_et_designation() {
        let s = settings();
        let mut draft = InvoiceDraft::new(&s);
        draft.update(BillingMessage::RatePicked(1), &s.rates);
        assert_eq!(draft.amount().unwrap(), Amount(5000));
        assert_eq!(draft.label().unwrap(), "Consultation enfant");

        // Un ajustement à la main reste possible.
        draft.update(BillingMessage::AmountChanged("45".into()), &s.rates);
        assert_eq!(draft.amount().unwrap(), Amount(4500));
    }

    #[test]
    fn designation_obligatoire() {
        let s = settings();
        let mut draft = InvoiceDraft::new(&s);
        draft.update(BillingMessage::LabelChanged("  ".into()), &s.rates);
        assert!(draft.label().is_err());
    }
}

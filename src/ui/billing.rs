//! La carte « Facturation » affichée sous la consultation ouverte.
//!
//! La facturation se décide à la clôture : « Clôturer la consultation »
//! ouvre un formulaire (`ClosingForm`) qui propose « Facturée » (le brouillon
//! de facture) ou « Non facturée » (avec un motif obligatoire). Le même
//! formulaire sert ensuite pour une consultation clôturée sans facture.

use iced::widget::{
    Column, Row, button, checkbox, column, container, row, space, text, text_editor, text_input,
};
use iced::{Alignment, Element, Length};

use super::style;
use crate::model::Amount;
use crate::model::Invoice;
use crate::model::invoice::PaymentMethod;
use crate::model::practitioner::{Profile, Rate};
use crate::theme::{BOLD, Colors, SEMIBOLD};
use crate::ui::vim::{mode_indicator, vim_editor};
use crate::vim::{VimKey, VimTarget, VimView};

#[derive(Debug, Clone)]
pub enum BillingMessage {
    /// Ouvre le formulaire pour une consultation déjà clôturée sans facture.
    Decide,
    /// « Facturée » ou « Non facturée ».
    Choice(Choice),
    /// Édition du motif de non-facturation.
    ReasonEdit(text_editor::Action),
    /// Une touche pour le mode Vim (traitée par l'application).
    ReasonVim(VimKey),
    /// Applique un tarif prédéfini (position dans la liste des tarifs).
    RatePicked(usize),
    LabelChanged(String),
    AmountChanged(String),
    MethodPicked(PaymentMethod),
    PaidToggled(bool),
    /// Valide le choix en cours (émet la facture, ou enregistre le motif).
    Confirm,
    Abort,
    OpenPdf(i64),
    /// Ouvre la page où compléter ce qui manque (profil ou cabinet).
    GoToSettings,
}

/// Pourquoi le formulaire est ouvert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosingMode {
    /// « Clôturer la consultation » : la validation clôture aussi.
    Closing,
    /// Consultation déjà clôturée, sans facture en vigueur.
    Decide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Billed,
    NotBilled,
}

/// Le formulaire de clôture (ou de décision après coup).
///
/// Les deux saisies vivent côte à côte : passer de « Facturée » à « Non
/// facturée » et revenir ne perd rien.
pub struct ClosingForm {
    pub mode: ClosingMode,
    pub choice: Choice,
    pub draft: InvoiceDraft,
    /// Motif de non-facturation (texte multi-ligne).
    pub reason: text_editor::Content,
    /// Erreur de validation ou d'émission à afficher.
    pub error: Option<String>,
}

impl ClosingForm {
    /// `reason` : motif déjà enregistré (pour le corriger), ou "".
    pub fn new(mode: ClosingMode, profile: &Profile, reason: &str) -> Self {
        Self {
            mode,
            choice: Choice::Billed,
            draft: InvoiceDraft::new(profile),
            reason: text_editor::Content::with_text(reason),
            error: None,
        }
    }

    pub fn update(&mut self, message: BillingMessage, rates: &[Rate]) {
        match message {
            BillingMessage::Choice(choice) => {
                self.choice = choice;
                self.error = None;
            }
            BillingMessage::ReasonEdit(action) => self.reason.perform(action),
            other => self.draft.update(other, rates),
        }
    }

    /// Le motif, sans espaces de début et de fin ; obligatoire.
    pub fn reason(&self) -> Result<String, String> {
        let reason = self.reason.text();
        let reason = reason.trim();
        if reason.is_empty() {
            Err("Le motif de non-facturation est obligatoire.".into())
        } else {
            Ok(reason.to_string())
        }
    }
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
}

impl InvoiceDraft {
    pub fn new(profile: &Profile) -> Self {
        let mut draft = Self {
            rate: None,
            label: String::new(),
            amount: String::new(),
            method: PaymentMethod::Card,
            paid: true,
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

/// Ce que la carte doit montrer.
pub enum Billing<'a> {
    /// La consultation a une facture en vigueur.
    Invoiced(&'a Invoice),
    /// Clôturée volontairement sans facture, avec son motif.
    NotBilled(&'a str),
    /// Clôturée, ni facture en vigueur ni motif : à décider.
    Undecided,
    /// Le formulaire est ouvert. `missing` : paramètres manquants pour
    /// facturer (vide si tout est prêt).
    Form {
        form: &'a ClosingForm,
        rates: &'a [Rate],
        missing: Vec<&'static str>,
    },
}

pub fn view<'a>(
    c: &'static Colors,
    billing: Billing<'a>,
    vim: &VimView,
) -> Element<'a, BillingMessage> {
    let title = match &billing {
        Billing::Form { form, .. } if form.mode == ClosingMode::Closing => {
            "Clôture de la consultation"
        }
        _ => "Facturation",
    };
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

        Billing::NotBilled(reason) => row![
            column![
                text("Non facturée").font(SEMIBOLD).color(c.text),
                text(reason).size(13).color(c.muted),
            ]
            .spacing(4)
            .width(Length::Fill),
            button(text("Facturer…").font(SEMIBOLD))
                .padding([8, 14])
                .style(style::secondary_button(c))
                .on_press(BillingMessage::Decide),
        ]
        .spacing(16)
        .align_y(Alignment::Center)
        .into(),

        Billing::Undecided => row![
            text("Pas de facture.").color(c.muted),
            space::horizontal(),
            button(text("Facturer ou marquer non facturée…").font(SEMIBOLD))
                .padding([10, 18])
                .style(style::primary_button(c))
                .on_press(BillingMessage::Decide),
        ]
        .align_y(Alignment::Center)
        .into(),

        Billing::Form {
            form,
            rates,
            missing,
        } => form_view(c, form, rates, missing, vim),
    };

    container(column![text(title).size(16).font(BOLD).color(c.text), content].spacing(14))
        .padding([18, 22])
        .width(Length::Fill)
        .style(style::card(c))
        .into()
}

fn form_view<'a>(
    c: &'static Colors,
    form: &'a ClosingForm,
    rates: &'a [Rate],
    missing: Vec<&'static str>,
    vim: &VimView,
) -> Element<'a, BillingMessage> {
    let choices = Row::with_children([Choice::Billed, Choice::NotBilled].map(|choice| {
        let label = match choice {
            Choice::Billed => "Facturée",
            Choice::NotBilled => "Non facturée",
        };
        button(text(label).font(SEMIBOLD))
            .padding([8, 14])
            .style(style::choice(c, form.choice == choice))
            .on_press(BillingMessage::Choice(choice))
            .into()
    }))
    .spacing(6);

    // Facturer est impossible tant qu'il manque des paramètres.
    let blocked = form.choice == Choice::Billed && !missing.is_empty();
    let body: Element<'a, BillingMessage> = match form.choice {
        Choice::Billed if blocked => row![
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
        Choice::Billed => draft_view(c, &form.draft, rates),
        Choice::NotBilled => column![
            row![
                text("Motif de non-facturation *")
                    .size(13)
                    .font(SEMIBOLD)
                    .color(c.text),
                space::horizontal(),
                mode_indicator(c, vim, VimTarget::NotBilledReason),
            ]
            .align_y(Alignment::Center),
            vim_editor(
                c,
                &form.reason,
                vim,
                VimTarget::NotBilledReason,
                None,
                BillingMessage::ReasonEdit,
                BillingMessage::ReasonVim,
            )
            .placeholder("Séance offerte, contrôle à 15 jours…")
            .min_height(72)
            .padding(10),
        ]
        .spacing(6)
        .into(),
    };

    let (help, confirm) = match (form.choice, form.mode) {
        (Choice::Billed, ClosingMode::Closing) => (
            "La consultation sera clôturée. Une facture émise ne peut plus être modifiée, seulement annulée par un avoir.",
            "Émettre et clôturer",
        ),
        (Choice::Billed, ClosingMode::Decide) => (
            "Une facture émise ne peut plus être modifiée, seulement annulée par un avoir.",
            "Émettre la facture",
        ),
        (Choice::NotBilled, ClosingMode::Closing) => (
            "La consultation sera clôturée sans facture.",
            "Clôturer sans facturer",
        ),
        (Choice::NotBilled, ClosingMode::Decide) => {
            ("Aucune facture ne sera émise.", "Enregistrer")
        }
    };

    let mut col = Column::new().spacing(16).push(choices).push(body);
    if let Some(error) = &form.error {
        col = col.push(text(error.as_str()).color(c.danger));
    }
    col.push(
        row![
            text(help).size(12).color(c.muted).width(Length::Fill),
            button(text("Annuler").font(SEMIBOLD))
                .padding([10, 16])
                .style(style::secondary_button(c))
                .on_press(BillingMessage::Abort),
            button(text(confirm).font(SEMIBOLD))
                .padding([10, 18])
                .style(style::primary_button(c))
                .on_press_maybe((!blocked).then_some(BillingMessage::Confirm)),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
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
    col.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::widget::text_editor::{Action, Edit};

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

    #[test]
    fn le_formulaire_s_ouvre_sur_facturee() {
        let form = ClosingForm::new(ClosingMode::Closing, &settings(), "");
        assert_eq!(form.choice, Choice::Billed);
        assert!(form.reason().is_err(), "motif vide");
    }

    #[test]
    fn le_motif_est_obligatoire_et_nettoye() {
        let s = settings();
        let mut form = ClosingForm::new(ClosingMode::Closing, &s, "   ");
        assert_eq!(
            form.reason().unwrap_err(),
            "Le motif de non-facturation est obligatoire."
        );
        form.update(
            BillingMessage::ReasonEdit(Action::Edit(Edit::Paste(std::sync::Arc::new(
                " Séance offerte ".into(),
            )))),
            &s.rates,
        );
        assert_eq!(form.reason().unwrap(), "Séance offerte");
    }
}

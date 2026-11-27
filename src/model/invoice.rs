//! Factures (notes d'honoraires) et avoirs.
//!
//! Règles légales appliquées :
//! - **numérotation** unique, chronologique et continue, par année :
//!   « 2026-0001 », « 2026-0002 »… sans trou ;
//! - une facture émise est **immuable** : on n'en modifie jamais le contenu.
//!   Pour corriger une erreur, on l'annule par un **avoir** (une facture de
//!   montant négatif qui la référence), puis on en émet une nouvelle ;
//! - chaque facture garde une **copie figée** (`Snapshot`) du praticien et du
//!   patient au moment de l'émission : si le patient déménage, ses anciennes
//!   factures ne changent pas.

use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

use super::money::Amount;
use super::settings::Settings;
use super::Patient;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaymentMethod {
    Card,
    Cash,
    Check,
    Transfer,
}

impl PaymentMethod {
    pub const ALL: [PaymentMethod; 4] = [
        PaymentMethod::Card,
        PaymentMethod::Check,
        PaymentMethod::Cash,
        PaymentMethod::Transfer,
    ];

    pub fn code(self) -> &'static str {
        match self {
            PaymentMethod::Card => "card",
            PaymentMethod::Cash => "cash",
            PaymentMethod::Check => "check",
            PaymentMethod::Transfer => "transfer",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.code() == code)
    }

    pub fn label(self) -> &'static str {
        match self {
            PaymentMethod::Card => "Carte bancaire",
            PaymentMethod::Cash => "Espèces",
            PaymentMethod::Check => "Chèque",
            PaymentMethod::Transfer => "Virement",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvoiceKind {
    Invoice,
    /// Avoir : annule une facture.
    CreditNote,
}

impl InvoiceKind {
    pub fn code(self) -> &'static str {
        match self {
            InvoiceKind::Invoice => "invoice",
            InvoiceKind::CreditNote => "credit_note",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "invoice" => Some(InvoiceKind::Invoice),
            "credit_note" => Some(InvoiceKind::CreditNote),
            _ => None,
        }
    }
}

/// Le patient tel qu'il apparaît sur la facture, figé à l'émission.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatientSnapshot {
    pub family_name: String,
    pub birth_name: String,
    pub first_name: String,
    pub address_street: String,
    pub address_complement: String,
    pub address_zipcode: String,
    pub address_city: String,
    pub email: String,
}

impl From<&Patient> for PatientSnapshot {
    fn from(p: &Patient) -> Self {
        Self {
            family_name: p.family_name.clone(),
            birth_name: p.birth_name.clone(),
            first_name: p.first_name.clone(),
            address_street: p.address_street.clone(),
            address_complement: p.address_complement.clone(),
            address_zipcode: p.address_zipcode.clone(),
            address_city: p.address_city.clone(),
            email: p.email.clone(),
        }
    }
}

/// Tout ce qui est imprimé sur la facture, en dehors du numéro et du montant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub issuer: Settings,
    pub patient: PatientSnapshot,
    /// Désignation de l'acte (« Consultation d'ostéopathie »).
    pub label: String,
    /// Date de la séance facturée.
    pub service_date: NaiveDate,
    /// Nom du tarif utilisé (« Enfant »…), pour les statistiques.
    /// Absent des factures émises avant l'arrivée des tarifs : `None`.
    #[serde(default)]
    pub rate: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Invoice {
    pub id: Option<i64>,
    pub kind: InvoiceKind,
    pub year: i32,
    /// Rang dans l'année : 12 pour « 2026-0012 ».
    pub sequence: i64,
    pub date: NaiveDateTime,
    pub patient_id: i64,
    pub consultation_id: Option<i64>,
    pub amount: Amount,
    pub payment_method: PaymentMethod,
    /// Date d'encaissement ; `None` tant que la facture n'est pas réglée.
    pub paid_on: Option<NaiveDate>,
    /// Pour un avoir : la facture qu'il annule.
    pub cancels: Option<i64>,
    /// Pour une facture : l'avoir qui l'a annulée.
    pub cancelled_by: Option<i64>,
    pub snapshot: Snapshot,
}

impl Invoice {
    /// Le numéro affiché : « 2026-0012 ».
    pub fn number(&self) -> String {
        format_number(self.year, self.sequence)
    }

    pub fn patient_name(&self) -> String {
        format!("{} {}", self.snapshot.patient.family_name, self.snapshot.patient.first_name)
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled_by.is_some()
    }

    pub fn is_credit_note(&self) -> bool {
        self.kind == InvoiceKind::CreditNote
    }

    pub fn status_label(&self) -> &'static str {
        match (self.kind, self.cancelled_by, self.paid_on) {
            (InvoiceKind::CreditNote, _, _) => "Avoir",
            (_, Some(_), _) => "Annulée",
            (_, None, Some(_)) => "Payée",
            (_, None, None) => "Impayée",
        }
    }
}

pub fn format_number(year: i32, sequence: i64) -> String {
    format!("{year}-{sequence:04}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numero() {
        assert_eq!(format_number(2026, 12), "2026-0012");
        assert_eq!(format_number(2026, 12345), "2026-12345");
    }
}

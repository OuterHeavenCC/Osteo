//! Génération des factures en PDF avec Typst.
//!
//! Le modèle (`assets/invoice.typ`) et les polices sont **inclus dans
//! l'exécutable** à la compilation (`include_str!`, `include_bytes!`) :
//! l'application n'a besoin d'aucun fichier à côté d'elle pour fonctionner.

use std::path::{Path, PathBuf};

use serde::Serialize;
use typst::foundations::{Dict, IntoValue};
use typst_as_lib::TypstEngine;

use crate::model::Invoice;
use crate::model::invoice::{InvoiceKind, PatientSnapshot};
use crate::model::settings::Settings;

static TEMPLATE: &str = include_str!("../assets/invoice.typ");
static FONTS: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../assets/fonts/Inter-Bold.ttf"),
];

/// Les données envoyées au modèle Typst, déjà mises en forme.
#[derive(Serialize)]
struct InvoiceDoc {
    title: &'static str,
    number: String,
    date: String,
    /// Pour un avoir : numéro de la facture annulée.
    cancels: Option<String>,
    issuer: IssuerDoc,
    patient: PatientDoc,
    label: String,
    service_date: String,
    amount: String,
    payment: String,
    footer: String,
}

#[derive(Serialize)]
struct IssuerDoc {
    name: String,
    title: String,
    office_name: String,
    address_lines: Vec<String>,
    city: String,
    phone: String,
    email: String,
    professional_id_label: String,
    professional_id: String,
    siret: String,
}

#[derive(Serialize)]
struct PatientDoc {
    name: String,
    address_lines: Vec<String>,
}

/// Les lignes d'adresse non vides : rue, complément, « CP Ville ».
fn address_lines(street: &str, complement: &str, zipcode: &str, city: &str) -> Vec<String> {
    [street.to_string(), complement.to_string(), format!("{zipcode} {city}")]
        .into_iter()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect()
}

impl From<&Settings> for IssuerDoc {
    fn from(s: &Settings) -> Self {
        Self {
            name: s.practitioner_name(),
            title: s.practitioner_title.clone(),
            office_name: s.office_name.clone(),
            address_lines: address_lines(&s.address_street, &s.address_complement, &s.address_zipcode, &s.address_city),
            city: s.address_city.clone(),
            phone: s.phone.clone(),
            email: s.email.clone(),
            professional_id_label: s.professional_id_label.clone(),
            professional_id: s.professional_id.clone(),
            siret: s.siret.clone(),
        }
    }
}

impl From<&PatientSnapshot> for PatientDoc {
    fn from(p: &PatientSnapshot) -> Self {
        let mut name = format!("{} {}", p.first_name, p.family_name);
        if !p.birth_name.is_empty() {
            name.push_str(&format!(" (nom de naissance : {})", p.birth_name));
        }
        Self {
            name,
            address_lines: address_lines(&p.address_street, &p.address_complement, &p.address_zipcode, &p.address_city),
        }
    }
}

fn document(invoice: &Invoice, cancels: Option<String>) -> InvoiceDoc {
    let s = &invoice.snapshot;
    let payment = match (invoice.kind, invoice.paid_on) {
        (InvoiceKind::CreditNote, _) => String::new(),
        (_, Some(date)) => format!(
            "Réglée par {} le {}.",
            invoice.payment_method.label().to_lowercase(),
            date.format("%d/%m/%Y")
        ),
        (_, None) => format!("À régler ({}).", invoice.payment_method.label().to_lowercase()),
    };
    InvoiceDoc {
        title: match invoice.kind {
            InvoiceKind::Invoice => "Note d'honoraires",
            InvoiceKind::CreditNote => "Avoir",
        },
        number: invoice.number(),
        date: invoice.date.format("%d/%m/%Y").to_string(),
        cancels,
        issuer: IssuerDoc::from(&s.issuer),
        patient: PatientDoc::from(&s.patient),
        label: s.label.clone(),
        service_date: s.service_date.format("%d/%m/%Y").to_string(),
        amount: invoice.amount.to_string(),
        payment,
        footer: s.issuer.invoice_footer.clone(),
    }
}

/// Produit le PDF d'une facture (ou d'un avoir) en mémoire.
///
/// `cancels` : pour un avoir, le numéro de la facture qu'il annule.
pub fn render(invoice: &Invoice, cancels: Option<String>) -> Result<Vec<u8>, String> {
    let json = serde_json::to_string(&document(invoice, cancels)).map_err(|e| e.to_string())?;
    let mut inputs = Dict::new();
    inputs.insert("data".into(), json.into_value());

    let engine = TypstEngine::builder().main_file(TEMPLATE).fonts(FONTS).build();
    let doc = engine
        .compile_with_input(inputs)
        .output
        .map_err(|e| format!("mise en page impossible : {e:?}"))?;
    typst_pdf::pdf(&doc, &Default::default()).map_err(|e| format!("export PDF impossible : {e:?}"))
}

/// Dossier où sont rangées les factures : ~/Documents/Osteo/Factures.
pub fn default_dir() -> PathBuf {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Osteo")
        .join("Factures")
}

/// Génère le PDF, l'écrit dans `<base>/<année>/` et renvoie son chemin.
pub fn export(invoice: &Invoice, cancels: Option<String>, base: &Path) -> Result<PathBuf, String> {
    let bytes = render(invoice, cancels)?;
    let dir = base.join(invoice.year.to_string());
    std::fs::create_dir_all(&dir).map_err(|e| format!("création du dossier {dir:?} : {e}"))?;

    let prefix = if invoice.is_credit_note() { "Avoir" } else { "Facture" };
    let file_name = sanitize(&format!("{prefix} {} {}.pdf", invoice.number(), invoice.patient_name()));
    let path = dir.join(file_name);
    std::fs::write(&path, bytes).map_err(|e| format!("écriture de {path:?} : {e}"))?;
    Ok(path)
}

/// Retire les caractères interdits dans un nom de fichier.
fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Amount;
    use crate::model::invoice::{PaymentMethod, Snapshot};
    use chrono::NaiveDate;

    fn sample_invoice() -> Invoice {
        let issuer = Settings {
            practitioner_family_name: "Dupont".into(),
            practitioner_first_name: "Camille".into(),
            professional_id: "123456789".into(),
            siret: "123 456 789 00012".into(),
            address_street: "12 rue des Lilas".into(),
            address_zipcode: "69003".into(),
            address_city: "Lyon".into(),
            ..Default::default()
        };
        Invoice {
            id: Some(1),
            kind: InvoiceKind::Invoice,
            year: 2026,
            sequence: 42,
            date: NaiveDate::from_ymd_opt(2026, 11, 27).unwrap().and_hms_opt(18, 0, 0).unwrap(),
            patient_id: 1,
            consultation_id: Some(1),
            amount: Amount(6000),
            payment_method: PaymentMethod::Card,
            paid_on: NaiveDate::from_ymd_opt(2026, 11, 27),
            cancels: None,
            cancelled_by: None,
            snapshot: Snapshot {
                issuer,
                patient: PatientSnapshot {
                    family_name: "Martin".into(),
                    birth_name: String::new(),
                    // Des caractères Typst spéciaux pour vérifier qu'ils restent du texte.
                    first_name: "Léa *#[x]".into(),
                    address_street: "3 place Bellecour".into(),
                    address_complement: String::new(),
                    address_zipcode: "69002".into(),
                    address_city: "Lyon".into(),
                    email: String::new(),
                },
                label: "Consultation d'ostéopathie".into(),
                service_date: NaiveDate::from_ymd_opt(2026, 11, 27).unwrap(),
                rate: None,
            },
        }
    }

    #[test]
    fn genere_un_pdf() {
        let pdf = render(&sample_invoice(), None).unwrap();
        assert!(pdf.starts_with(b"%PDF"), "le résultat doit être un PDF");
    }

    #[test]
    fn genere_un_avoir() {
        let mut avoir = sample_invoice();
        avoir.kind = InvoiceKind::CreditNote;
        avoir.amount = Amount(-6000);
        assert!(render(&avoir, Some("2026-0041".into())).unwrap().starts_with(b"%PDF"));
    }

    /// Écrit une facture d'exemple pour vérifier la mise en page après une
    /// retouche de `assets/invoice.typ` :
    /// `OSTEO_PDF=/tmp/facture.pdf cargo test apercu_facture -- --ignored`
    #[test]
    #[ignore]
    fn apercu_facture() {
        let path = std::env::var("OSTEO_PDF").unwrap_or_else(|_| "facture-exemple.pdf".into());
        std::fs::write(&path, render(&sample_invoice(), None).unwrap()).unwrap();
        println!("Aperçu écrit dans {path}");
    }

    #[test]
    fn nom_de_fichier_sans_caracteres_interdits() {
        assert_eq!(sanitize("Facture 2026/0001 A:B.pdf"), "Facture 2026_0001 A_B.pdf");
    }
}

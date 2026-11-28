//! Génération des factures en PDF avec Typst.
//!
//! Le modèle (`assets/invoice.typ`) et les polices sont **inclus dans
//! l'exécutable** à la compilation (`include_str!`, `include_bytes!`) :
//! l'application n'a besoin d'aucun fichier à côté d'elle pour fonctionner.

use std::path::{Path, PathBuf};

use chrono::Local;
use serde::Serialize;
use typst::foundations::{Bytes, Dict, IntoValue};
use typst_as_lib::TypstEngine;

use crate::model::Invoice;
use crate::model::image::StoredImage;
use crate::model::invoice::{InvoiceKind, Issuer, PatientSnapshot, PaymentMethod, Snapshot};
use crate::model::practitioner::Rate;

static TEMPLATE: &str = include_str!("../assets/invoice.typ");
static FONTS: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../assets/fonts/Inter-Bold.ttf"),
];

/// Le tampon et la signature à apposer (chargés depuis la base par l'appelant).
#[derive(Debug, Clone, Default)]
pub struct Visuals {
    pub stamp: Option<StoredImage>,
    pub signature: Option<StoredImage>,
}

/// Les données envoyées au modèle Typst, déjà mises en forme.
#[derive(Serialize)]
struct InvoiceDoc {
    title: &'static str,
    number: String,
    date: String,
    /// Pour un avoir : numéro de la facture annulée.
    cancels: Option<String>,
    /// Facture importée : « remplace la facture … » d'origine.
    replaces: Option<String>,
    issuer: IssuerDoc,
    patient: PatientDoc,
    label: String,
    service_date: String,
    amount: String,
    payment: String,
    footer: String,
    /// Format du tampon et de la signature (« png »…), ou `None` si absents.
    stamp: Option<&'static str>,
    signature: Option<&'static str>,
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
    siret_label: String,
    siret: String,
}

#[derive(Serialize)]
struct PatientDoc {
    name: String,
    address_lines: Vec<String>,
}

/// Les lignes d'adresse non vides : rue, complément, « CP Ville ».
fn address_lines(street: &str, complement: &str, zipcode: &str, city: &str) -> Vec<String> {
    [
        street.to_string(),
        complement.to_string(),
        format!("{zipcode} {city}"),
    ]
    .into_iter()
    .map(|line| line.trim().to_string())
    .filter(|line| !line.is_empty())
    .collect()
}

impl From<&Issuer> for IssuerDoc {
    fn from(s: &Issuer) -> Self {
        Self {
            name: s.practitioner_name(),
            title: s.practitioner_title.clone(),
            // L'en-tête d'une facture importée remplace le nom du cabinet.
            office_name: if s.header.trim().is_empty() {
                s.office_name.clone()
            } else {
                s.header.clone()
            },
            address_lines: address_lines(
                &s.address_street,
                &s.address_complement,
                &s.address_zipcode,
                &s.address_city,
            ),
            city: if s.location.trim().is_empty() {
                s.address_city.clone()
            } else {
                s.location.clone()
            },
            phone: s.phone.clone(),
            email: s.email.clone(),
            professional_id_label: s.professional_id_label.clone(),
            professional_id: s.professional_id.clone(),
            siret_label: if s.siret_label.trim().is_empty() {
                "SIRET".into()
            } else {
                s.siret_label.clone()
            },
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
            address_lines: address_lines(
                &p.address_street,
                &p.address_complement,
                &p.address_zipcode,
                &p.address_city,
            ),
        }
    }
}

fn document(invoice: &Invoice, cancels: Option<String>, visuals: &Visuals) -> InvoiceDoc {
    let s = &invoice.snapshot;
    let payment = match (invoice.kind, invoice.paid_on) {
        (InvoiceKind::CreditNote, _) => String::new(),
        (_, Some(date)) => format!(
            "Réglée par {} le {}.",
            invoice.payment_method.label().to_lowercase(),
            date.format("%d/%m/%Y")
        ),
        // Pas encore réglée : on ne sait pas encore comment le patient paiera.
        (_, None) => "À régler.".to_string(),
    };
    InvoiceDoc {
        title: match invoice.kind {
            InvoiceKind::Invoice => "Note d'honoraires",
            InvoiceKind::CreditNote => "Avoir",
        },
        number: invoice.number(),
        date: invoice.date.format("%d/%m/%Y").to_string(),
        cancels,
        replaces: s.replaces.clone(),
        issuer: IssuerDoc::from(&s.issuer),
        patient: PatientDoc::from(&s.patient),
        label: s.label.clone(),
        service_date: s.service_date.format("%d/%m/%Y").to_string(),
        amount: invoice.amount.to_string(),
        payment,
        footer: s.issuer.invoice_footer.clone(),
        stamp: visuals.stamp.as_ref().map(|i| i.format.code()),
        signature: visuals.signature.as_ref().map(|i| i.format.code()),
    }
}

/// Produit le PDF d'une facture (ou d'un avoir) en mémoire.
///
/// `cancels` : pour un avoir, le numéro de la facture qu'il annule.
/// `visuals` : tampon et signature **de la facture** (ceux de sa copie figée).
pub fn render(
    invoice: &Invoice,
    cancels: Option<String>,
    visuals: &Visuals,
) -> Result<Vec<u8>, String> {
    let json =
        serde_json::to_string(&document(invoice, cancels, visuals)).map_err(|e| e.to_string())?;
    let mut inputs = Dict::new();
    inputs.insert("data".into(), json.into_value());
    // Les images passent en octets bruts, à côté du JSON.
    if let Some(stamp) = &visuals.stamp {
        inputs.insert("stamp".into(), Bytes::new(stamp.data.clone()).into_value());
    }
    if let Some(signature) = &visuals.signature {
        inputs.insert(
            "signature".into(),
            Bytes::new(signature.data.clone()).into_value(),
        );
    }
    compile(TEMPLATE, inputs)
}

/// Compile un modèle Typst et l'exporte en PDF.
fn compile(template: &str, inputs: Dict) -> Result<Vec<u8>, String> {
    let engine = TypstEngine::builder()
        .main_file(template)
        .fonts(FONTS)
        .build();
    let doc = engine
        .compile_with_input(inputs)
        .output
        .map_err(|e| format!("mise en page impossible : {e:?}"))?;
    typst_pdf::pdf(&doc, &Default::default()).map_err(|e| format!("export PDF impossible : {e:?}"))
}

/// Vérifie qu'une image importée peut vraiment être placée dans un PDF
/// (fichier abîmé, PDF protégé par mot de passe…), avant de l'accepter.
pub fn check_image(image: &StoredImage) -> Result<(), String> {
    let mut inputs = Dict::new();
    inputs.insert("img".into(), Bytes::new(image.data.clone()).into_value());
    inputs.insert("format".into(), image.format.code().into_value());
    compile(
        "#image(sys.inputs.img, format: sys.inputs.format, width: 3cm)",
        inputs,
    )
    .map(|_| ())
    .map_err(|_| "le fichier ne peut pas être lu comme image (abîmé ou protégé ?)".to_string())
}

/// Une facture d'exemple avec l'émetteur et le tarif donnés, pour l'aperçu.
fn sample(issuer: Issuer, rate: Rate) -> Invoice {
    let now = Local::now().naive_local();
    Invoice {
        id: None,
        practitioner_id: 0,
        cabinet_id: None,
        kind: InvoiceKind::Invoice,
        year: 2026,
        sequence: 1,
        date: now,
        patient_id: 0,
        consultation_id: None,
        amount: rate.amount,
        payment_method: PaymentMethod::Card,
        paid_on: Some(now.date()),
        cancels: None,
        cancelled_by: None,
        cancelled_by_kind: None,
        snapshot: Snapshot {
            issuer,
            patient: PatientSnapshot {
                family_name: "Exemple".into(),
                birth_name: String::new(),
                first_name: "Patient".into(),
                address_street: "1 rue de l'Exemple".into(),
                address_complement: String::new(),
                address_zipcode: "00000".into(),
                address_city: "Ville".into(),
                email: String::new(),
            },
            label: rate.label,
            service_date: now.date(),
            rate: Some(rate.name),
            original_number: None,
            replaces: None,
        },
    }
}

/// Génère une facture d'exemple pour cet émetteur (dans le dossier
/// temporaire du système) et renvoie son chemin. Rien n'est enregistré.
pub fn preview(issuer: &Issuer, rate: &Rate, visuals: &Visuals) -> Result<PathBuf, String> {
    let bytes = render(&sample(issuer.clone(), rate.clone()), None, visuals)?;
    let path = std::env::temp_dir().join("osteo-apercu-facture.pdf");
    std::fs::write(&path, bytes).map_err(|e| format!("écriture de {path:?} : {e}"))?;
    Ok(path)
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
pub fn export(
    invoice: &Invoice,
    cancels: Option<String>,
    visuals: &Visuals,
    base: &Path,
) -> Result<PathBuf, String> {
    let bytes = render(invoice, cancels, visuals)?;
    let dir = base.join(invoice.year.to_string());
    std::fs::create_dir_all(&dir).map_err(|e| format!("création du dossier {dir:?} : {e}"))?;

    let prefix = if invoice.is_credit_note() {
        "Avoir"
    } else {
        "Facture"
    };
    let file_name = sanitize(&format!(
        "{prefix} {} {}.pdf",
        invoice.number(),
        invoice.patient_name()
    ));
    let path = dir.join(file_name);
    std::fs::write(&path, bytes).map_err(|e| format!("écriture de {path:?} : {e}"))?;
    Ok(path)
}

/// Retire les caractères interdits dans un nom de fichier.
fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Amount;
    use crate::model::image::{ImageFormat, TINY_PNG};

    fn sample_invoice() -> Invoice {
        let issuer = Issuer {
            practitioner_family_name: "Dupont".into(),
            practitioner_first_name: "Camille".into(),
            professional_id: "123456789".into(),
            siret: "123 456 789 00012".into(),
            address_street: "12 rue des Lilas".into(),
            address_zipcode: "69003".into(),
            address_city: "Lyon".into(),
            ..Default::default()
        };
        let mut invoice = sample(issuer, Rate::standard());
        invoice.sequence = 42;
        // Des caractères Typst spéciaux pour vérifier qu'ils restent du texte.
        invoice.snapshot.patient.first_name = "Léa *#[x]".into();
        invoice
    }

    fn png() -> StoredImage {
        StoredImage {
            format: ImageFormat::Png,
            data: TINY_PNG.to_vec(),
        }
    }

    #[test]
    fn genere_un_pdf() {
        let pdf = render(&sample_invoice(), None, &Visuals::default()).unwrap();
        assert!(pdf.starts_with(b"%PDF"), "le résultat doit être un PDF");
    }

    #[test]
    fn une_facture_impayee_ne_montre_pas_de_moyen_de_paiement() {
        let mut invoice = sample_invoice();
        invoice.payment_method = PaymentMethod::Check;
        invoice.paid_on = None;
        assert_eq!(
            document(&invoice, None, &Visuals::default()).payment,
            "À régler."
        );
    }

    #[test]
    fn genere_un_avoir() {
        let mut avoir = sample_invoice();
        avoir.kind = InvoiceKind::CreditNote;
        avoir.amount = Amount(-6000);
        assert!(
            render(&avoir, Some("2026-0041".into()), &Visuals::default())
                .unwrap()
                .starts_with(b"%PDF")
        );
    }

    /// Écrit une facture d'exemple pour vérifier la mise en page après une
    /// retouche de `assets/invoice.typ` :
    /// `OSTEO_PDF=/tmp/facture.pdf cargo test apercu_facture -- --ignored`
    /// Facultatif : `OSTEO_STAMP=tampon.png OSTEO_SIGNATURE=signature.pdf`.
    #[test]
    #[ignore]
    fn apercu_facture() {
        let load = |var: &str| {
            let path = std::env::var(var).ok()?;
            Some(StoredImage::from_file_bytes(std::fs::read(path).unwrap()).unwrap())
        };
        let visuals = Visuals {
            stamp: load("OSTEO_STAMP"),
            signature: load("OSTEO_SIGNATURE"),
        };
        let path = std::env::var("OSTEO_PDF").unwrap_or_else(|_| "facture-exemple.pdf".into());
        std::fs::write(&path, render(&sample_invoice(), None, &visuals).unwrap()).unwrap();
        println!("Aperçu écrit dans {path}");
    }

    #[test]
    fn tampon_et_signature_png() {
        let visuals = Visuals {
            stamp: Some(png()),
            signature: Some(png()),
        };
        assert!(
            render(&sample_invoice(), None, &visuals)
                .unwrap()
                .starts_with(b"%PDF")
        );
        // Un seul des deux suffit aussi.
        let only_stamp = Visuals {
            stamp: Some(png()),
            signature: None,
        };
        assert!(render(&sample_invoice(), None, &only_stamp).is_ok());
    }

    #[test]
    fn tampon_au_format_pdf() {
        // Un vrai PDF (une facture, justement) utilisé comme image de tampon.
        let pdf = render(&sample_invoice(), None, &Visuals::default()).unwrap();
        let stamp = StoredImage {
            format: ImageFormat::Pdf,
            data: pdf,
        };
        check_image(&stamp).unwrap();
        let visuals = Visuals {
            stamp: Some(stamp),
            signature: None,
        };
        assert!(render(&sample_invoice(), None, &visuals).is_ok());
    }

    #[test]
    fn image_abimee_refusee() {
        // Bonne signature PNG, mais contenu illisible.
        let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
        data.extend_from_slice(b"pas vraiment une image");
        assert!(
            check_image(&StoredImage {
                format: ImageFormat::Png,
                data
            })
            .is_err()
        );
        assert!(check_image(&png()).is_ok());
    }

    #[test]
    fn nom_de_fichier_sans_caracteres_interdits() {
        assert_eq!(
            sanitize("Facture 2026/0001 A:B.pdf"),
            "Facture 2026_0001 A_B.pdf"
        );
    }

    #[test]
    fn facture_importee() {
        let mut invoice = sample_invoice();
        invoice.sequence = -12;
        let s = &mut invoice.snapshot;
        s.original_number = Some("F10234".into());
        s.replaces = Some("F10230".into());
        s.issuer.header = "Cabinet d'ostéopathie Bellecour".into();
        s.issuer.siret_label = "Siret".into();
        s.issuer.location = "Villeurbanne".into();
        let doc = serde_json::to_value(document(&invoice, None, &Visuals::default())).unwrap();
        assert_eq!(doc["number"], "F10234");
        assert_eq!(doc["replaces"], "F10230");
        assert_eq!(
            doc["issuer"]["office_name"],
            "Cabinet d'ostéopathie Bellecour"
        );
        assert_eq!(doc["issuer"]["siret_label"], "Siret");
        assert_eq!(doc["issuer"]["city"], "Villeurbanne");
        let pdf = render(&invoice, None, &Visuals::default()).unwrap();
        assert!(pdf.starts_with(b"%PDF"));

        // Une facture Osteo garde ses valeurs habituelles.
        let doc =
            serde_json::to_value(document(&sample_invoice(), None, &Visuals::default())).unwrap();
        assert_eq!(doc["issuer"]["siret_label"], "SIRET");
        assert_eq!(doc["issuer"]["city"], "Lyon");
        assert!(doc["replaces"].is_null());
    }
}

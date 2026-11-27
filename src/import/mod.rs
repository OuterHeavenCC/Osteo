//! Import d'une base de données venant d'un autre logiciel.
//!
//! Le principe : on **lit** la base source (sans jamais la modifier) et on en
//! tire un `ImportPlan`, c'est-à-dire toutes les données déjà converties au
//! format d'Osteo, plus la liste des avertissements. Le praticien voit un
//! résumé ; s'il confirme, `Db::apply_import` écrit le plan d'un seul coup,
//! dans une transaction (tout ou rien).
//!
//! Ce module ne dépend pas de l'interface : il se teste seul. Il y a un
//! fichier par logiciel source (`libreosteo.rs` pour commencer).

pub mod html;
pub mod libreosteo;
#[cfg(test)]
pub mod test_base;

use std::fmt;
use std::path::PathBuf;

use chrono::{NaiveDate, NaiveDateTime, TimeZone, Timelike, Utc};

use crate::model::Patient;
use crate::model::cabinet::Cabinet;
use crate::model::consultation::Consultation;
use crate::model::document::{DocumentFields, DocumentFile};
use crate::model::invoice::{InvoiceKind, PaymentMethod, Snapshot, format_number};
use crate::model::money::Amount;
use crate::model::practitioner::{InvoiceResume, Practitioner};

/// Les logiciels d'où l'on sait importer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    LibreOsteo,
}

impl Source {
    pub const ALL: [Source; 1] = [Source::LibreOsteo];

    pub fn label(self) -> &'static str {
        match self {
            Source::LibreOsteo => "LibreOsteo",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Source::LibreOsteo => {
                "Choisissez le dossier « data » de LibreOsteo (il contient db.sqlite3)."
            }
        }
    }
}

// ───────────────────────── Avertissements ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningKind {
    AmountRounded,
    UnknownPaymentMode,
    UnreadableNumber,
    MissingDocumentFile,
    DocumentRejected,
    OrphanRow,
    OptionalColumnMissing,
}

impl WarningKind {
    pub fn label(self) -> &'static str {
        match self {
            WarningKind::AmountRounded => "Montant arrondi",
            WarningKind::UnknownPaymentMode => "Mode de règlement inconnu",
            WarningKind::UnreadableNumber => "Numéro de facture sans compteur",
            WarningKind::MissingDocumentFile => "Fichier de document introuvable",
            WarningKind::DocumentRejected => "Document refusé",
            WarningKind::OrphanRow => "Donnée ignorée",
            WarningKind::OptionalColumnMissing => "Information absente de la base",
        }
    }
}

/// Un cas particulier rencontré pendant la lecture, expliqué en français.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub kind: WarningKind,
    /// Ce qui est concerné (« Facture F10012 », « Patient Martin Léa »…).
    pub subject: String,
    pub detail: String,
}

impl Warning {
    pub fn new(kind: WarningKind, subject: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            kind,
            subject: subject.into(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} — {} : {}",
            self.kind.label(),
            self.subject,
            self.detail
        )
    }
}

// ───────────────────────── Le plan d'import ─────────────────────────
//
// Les références entre lignes (patient d'une consultation…) sont les
// identifiants **de la base source** ; `apply_import` les traduit en
// identifiants Osteo au fur et à mesure des insertions.

#[derive(Debug, Clone)]
pub struct PlannedPractitioner {
    pub source_id: i64,
    pub practitioner: Practitioner,
}

#[derive(Debug, Clone)]
pub struct PlannedCabinet {
    pub source_id: i64,
    pub cabinet: Cabinet,
}

#[derive(Debug, Clone)]
pub struct PlannedMembership {
    pub practitioner: i64,
    pub cabinet: i64,
    pub siret: String,
}

#[derive(Debug, Clone)]
pub struct PlannedDoctor {
    pub source_id: i64,
    pub family_name: String,
    pub first_name: String,
    pub phone: String,
    pub city: String,
}

#[derive(Debug, Clone)]
pub struct PlannedPatient {
    pub source_id: i64,
    pub patient: Patient,
    pub doctor: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct PlannedConsultation {
    pub source_id: i64,
    pub patient: i64,
    pub practitioner: Option<i64>,
    pub cabinet: Option<i64>,
    pub consultation: Consultation,
}

#[derive(Debug, Clone)]
pub struct PlannedInvoice {
    pub source_id: i64,
    pub practitioner: i64,
    pub cabinet: Option<i64>,
    pub patient: i64,
    pub consultation: Option<i64>,
    pub kind: InvoiceKind,
    pub date: NaiveDateTime,
    pub amount: Amount,
    pub payment_method: PaymentMethod,
    pub paid_on: Option<NaiveDate>,
    /// La facture (de la base source) que celle-ci annule.
    pub cancels: Option<i64>,
    pub snapshot: Snapshot,
}

#[derive(Debug, Clone)]
pub struct PlannedDocument {
    pub patient: i64,
    pub fields: DocumentFields,
    pub file: DocumentFile,
    pub added_by: Option<i64>,
}

/// Tout ce qui sera écrit dans Osteo, déjà converti.
#[derive(Debug, Clone, Default)]
pub struct ImportPlan {
    pub practitioners: Vec<PlannedPractitioner>,
    pub cabinets: Vec<PlannedCabinet>,
    pub memberships: Vec<PlannedMembership>,
    pub doctors: Vec<PlannedDoctor>,
    pub patients: Vec<PlannedPatient>,
    pub consultations: Vec<PlannedConsultation>,
    /// Une facture est toujours placée avant celle qui l'annule.
    pub invoices: Vec<PlannedInvoice>,
    pub documents: Vec<PlannedDocument>,
    /// Où reprend la numérotation (`None` : aucune facture numérotée).
    pub resume: Option<InvoiceResume>,
    /// La dernière facture numérotée de la base source : numéro et date.
    pub last_number: Option<(String, NaiveDate)>,
    pub warnings: Vec<Warning>,
}

/// Ce que montre l'écran de résumé, avant toute écriture.
#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    pub counts: Vec<(&'static str, usize)>,
    /// Total facturé (factures moins avoirs).
    pub total: Amount,
    pub first_invoice: Option<NaiveDate>,
    pub last_number: Option<(String, NaiveDate)>,
    /// Numéro de la prochaine facture Osteo, si la reprise s'applique.
    pub next_number: Option<String>,
    /// Les praticiens de la base source (identifiant, nom), pour l'association.
    pub practitioners: Vec<(i64, String)>,
    pub warnings: Vec<Warning>,
}

impl ImportPlan {
    pub fn counts(&self) -> Vec<(&'static str, usize)> {
        let credit_notes = self
            .invoices
            .iter()
            .filter(|i| i.kind == InvoiceKind::CreditNote)
            .count();
        vec![
            ("Praticiens", self.practitioners.len()),
            ("Cabinets", self.cabinets.len()),
            ("Médecins traitants", self.doctors.len()),
            ("Patients", self.patients.len()),
            ("Consultations", self.consultations.len()),
            ("Factures", self.invoices.len() - credit_notes),
            ("Avoirs", credit_notes),
            ("Documents", self.documents.len()),
        ]
    }

    pub fn analysis(&self) -> Analysis {
        Analysis {
            counts: self.counts(),
            total: self.invoices.iter().map(|i| i.amount).sum(),
            first_invoice: self.invoices.iter().map(|i| i.date.date()).min(),
            last_number: self.last_number.clone(),
            next_number: self.resume.map(|r| format_number(r.year, r.next)),
            practitioners: self
                .practitioners
                .iter()
                .map(|p| (p.source_id, p.practitioner.full_name()))
                .collect(),
            warnings: self.warnings.clone(),
        }
    }
}

/// Choix faits par le praticien sur l'écran de résumé.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportOptions {
    /// Le praticien de la base source qui correspond au praticien connecté :
    /// on ne le crée pas, ses données sont rattachées au praticien connecté.
    pub link_current_to: Option<i64>,
}

/// Le compte rendu, une fois l'import terminé.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub counts: Vec<(&'static str, usize)>,
    pub warnings: Vec<Warning>,
    /// Copie de sécurité faite juste avant l'import.
    pub backup: Option<PathBuf>,
}

impl Report {
    /// Le compte rendu en texte, pour l'enregistrer dans un fichier.
    pub fn to_text(&self) -> String {
        let mut out = String::from("Compte rendu d'import\n=====================\n\n");
        for (label, n) in &self.counts {
            out.push_str(&format!("{label} : {n}\n"));
        }
        if let Some(path) = &self.backup {
            out.push_str(&format!("\nSauvegarde de sécurité : {}\n", path.display()));
        }
        if self.warnings.is_empty() {
            out.push_str("\nAucun avertissement.\n");
        } else {
            out.push_str(&format!("\nAvertissements ({}) :\n", self.warnings.len()));
            for w in &self.warnings {
                out.push_str(&format!("- {w}\n"));
            }
        }
        out
    }
}

// ───────────────────────── Conversions ─────────────────────────

/// Un montant écrit en texte (« 55.0 », « 54.999999 », « 1e2 ») en centimes,
/// **sans passer par un nombre à virgule flottante**. Renvoie aussi `true` si
/// le montant a dû être arrondi (plus de deux décimales non nulles).
///
/// L'arrondi se fait au centime le plus proche, la moitié s'arrondissant en
/// s'éloignant de zéro (0,005 → 0,01 ; −0,005 → −0,01).
pub fn parse_cents(text: &str) -> Option<(i64, bool)> {
    let text = text.trim();
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    // Mantisse et exposant (« 1.5e2 » → « 1.5 » et 2).
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i32>().ok()?),
        None => (unsigned, 0),
    };
    let (int_part, frac_part) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if int_part.is_empty() && frac_part.is_empty() {
        return None;
    }
    if !int_part
        .chars()
        .chain(frac_part.chars())
        .all(|c| c.is_ascii_digit())
    {
        return None;
    }
    // Tous les chiffres à la suite, et la position de la virgule.
    let digits: Vec<u8> = int_part
        .bytes()
        .chain(frac_part.bytes())
        .map(|b| b - b'0')
        .collect();
    let point = int_part.len() as i32 + exponent;
    // Chiffre à la position `k` (0 = premier chiffre de `digits`), 0 en dehors.
    let digit = |k: i32| -> u8 {
        if k < 0 || k as usize >= digits.len() {
            0
        } else {
            digits[k as usize]
        }
    };
    // Partie en centimes : les chiffres jusqu'à la 2ᵉ décimale.
    let last = point + 2; // position (exclue) du chiffre des millièmes
    if last > 18 {
        return None; // montant absurde : on refuse plutôt que de déborder
    }
    let mut cents: i64 = 0;
    for k in 0..last {
        cents = cents * 10 + digit(k) as i64;
    }
    let rest_nonzero = (last.max(0) as usize..digits.len()).any(|k| digits[k] != 0);
    if digit(last) >= 5 {
        cents += 1;
    }
    Some((if negative { -cents } else { cents }, rest_nonzero))
}

/// Le compteur d'un numéro de facture : ses chiffres finaux
/// (« F10234 » → 10234). `None` s'il n'y en a pas.
pub fn parse_counter(number: &str) -> Option<i64> {
    let number = number.trim();
    let digits: String = number
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if digits.is_empty() || digits.len() > 15 {
        return None;
    }
    digits.parse().ok()
}

/// Une date-heure enregistrée en UTC (« 2026-12-31 22:30:00 »,
/// « …22:30:00.123456 », « …22:30:00+00:00 ») convertie dans le fuseau `zone`.
pub fn utc_to<Z: TimeZone>(text: &str, zone: &Z) -> Option<NaiveDateTime> {
    let text = text.trim();
    let text = text
        .strip_suffix("+00:00")
        .or_else(|| text.strip_suffix('Z'))
        .unwrap_or(text);
    let naive = [
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M",
    ]
    .iter()
    .find_map(|f| NaiveDateTime::parse_from_str(text, f).ok())
    .or_else(|| {
        // Une simple date : minuit.
        NaiveDate::parse_from_str(text, "%Y-%m-%d")
            .ok()?
            .and_hms_opt(0, 0, 0)
    })?;
    let local = Utc
        .from_utc_datetime(&naive)
        .with_timezone(zone)
        .naive_local();
    // À la seconde près, comme partout dans Osteo.
    local.with_nanosecond(0)
}

/// `utc_to` dans le fuseau de l'ordinateur.
pub fn utc_to_local(text: &str) -> Option<NaiveDateTime> {
    utc_to(text, &chrono::Local)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    #[test]
    fn montants_en_centimes() {
        assert_eq!(parse_cents("55.0"), Some((5500, false)));
        assert_eq!(parse_cents("55"), Some((5500, false)));
        assert_eq!(parse_cents("55.5"), Some((5550, false)));
        assert_eq!(parse_cents("54.999999"), Some((5500, true)));
        assert_eq!(parse_cents("54.994"), Some((5499, true)));
        assert_eq!(parse_cents("-55.0"), Some((-5500, false)));
        assert_eq!(parse_cents("1e2"), Some((10000, false)));
        assert_eq!(parse_cents("1.5E1"), Some((1500, false)));
        assert_eq!(parse_cents("0.005"), Some((1, true)));
        assert_eq!(parse_cents("-0.005"), Some((-1, true)));
        assert_eq!(parse_cents(".5"), Some((50, false)));
        assert_eq!(parse_cents(""), None);
        assert_eq!(parse_cents("abc"), None);
        assert_eq!(parse_cents("1e40"), None);
    }

    #[test]
    fn compteurs() {
        assert_eq!(parse_counter("F10234"), Some(10234));
        assert_eq!(parse_counter("10000"), Some(10000));
        assert_eq!(parse_counter("AB-0042"), Some(42));
        assert_eq!(parse_counter("ABC"), None);
        assert_eq!(parse_counter(""), None);
    }

    #[test]
    fn dates_utc() {
        let paris_hiver = FixedOffset::east_opt(3600).unwrap();
        let at = |y, m, d, h, min| {
            NaiveDate::from_ymd_opt(y, m, d)
                .unwrap()
                .and_hms_opt(h, min, 0)
                .unwrap()
        };
        // Le 31 décembre à 22 h 30 UTC, c'est 23 h 30 à Paris : même année.
        assert_eq!(
            utc_to("2026-12-31 22:30:00", &paris_hiver),
            Some(at(2026, 12, 31, 23, 30))
        );
        // À 23 h 30 UTC, on est déjà le 1er janvier à Paris.
        assert_eq!(
            utc_to("2026-12-31 23:30:00.123456", &paris_hiver),
            Some(at(2027, 1, 1, 0, 30))
        );
        assert_eq!(
            utc_to("2026-03-01 09:00:00+00:00", &paris_hiver),
            Some(at(2026, 3, 1, 10, 0))
        );
        assert_eq!(
            utc_to("2026-03-01T09:00:00Z", &paris_hiver),
            Some(at(2026, 3, 1, 10, 0))
        );
        assert_eq!(utc_to("n'importe quoi", &paris_hiver), None);
    }

    #[test]
    fn compte_rendu_en_texte() {
        let report = Report {
            counts: vec![("Patients", 3)],
            warnings: vec![Warning::new(
                WarningKind::AmountRounded,
                "Facture F1",
                "54,999999 arrondi à 55,00 €",
            )],
            backup: Some(PathBuf::from("/tmp/avant-import.osteo")),
        };
        let text = report.to_text();
        assert!(text.contains("Patients : 3"));
        assert!(text.contains("Montant arrondi — Facture F1 : 54,999999 arrondi à 55,00 €"));
        assert!(text.contains("/tmp/avant-import.osteo"));
    }
}

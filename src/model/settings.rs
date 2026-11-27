//! Les paramètres du cabinet et du praticien.
//!
//! Pour l'instant un seul praticien par installation ; le multi-praticien
//! (avec un tampon et une signature chacun) viendra plus tard.

use serde::{Deserialize, Serialize};

use super::money::Amount;

/// `Serialize`/`Deserialize` (serde) : la structure sait se convertir en
/// JSON et inversement. On s'en sert pour la stocker en base et pour figer
/// une copie dans chaque facture.
///
/// `#[serde(default)]` : un champ absent du JSON (ajouté dans une version
/// plus récente du logiciel) prend sa valeur par défaut au lieu d'échouer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub practitioner_family_name: String,
    pub practitioner_first_name: String,
    /// « Ostéopathe D.O. »
    pub practitioner_title: String,
    /// Libellé de l'identifiant professionnel (« N° ADELI », « N° RPPS »).
    pub professional_id_label: String,
    pub professional_id: String,
    pub siret: String,

    pub office_name: String,
    pub address_street: String,
    pub address_complement: String,
    pub address_zipcode: String,
    pub address_city: String,
    pub phone: String,
    pub email: String,

    /// Tarif proposé par défaut à la facturation.
    pub default_amount: Amount,
    /// Désignation de l'acte sur la facture.
    pub default_label: String,
    /// Mentions en bas de facture.
    pub invoice_footer: String,
    /// Numéro à partir duquel reprendre la numérotation de l'année en cours
    /// (utile si l'on arrive d'un autre logiciel en cours d'année).
    pub invoice_start_number: i64,

    /// Dossier des sauvegardes automatiques ; vide = dossier par défaut.
    pub backup_dir: String,
    /// Nombre de sauvegardes automatiques à conserver.
    pub backup_keep: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            practitioner_family_name: String::new(),
            practitioner_first_name: String::new(),
            practitioner_title: "Ostéopathe D.O.".into(),
            professional_id_label: "N° ADELI".into(),
            professional_id: String::new(),
            siret: String::new(),
            office_name: String::new(),
            address_street: String::new(),
            address_complement: String::new(),
            address_zipcode: String::new(),
            address_city: String::new(),
            phone: String::new(),
            email: String::new(),
            default_amount: Amount(6000),
            default_label: "Consultation d'ostéopathie".into(),
            invoice_footer: "TVA non applicable, article 261-4-1° du CGI.".into(),
            invoice_start_number: 1,
            backup_dir: String::new(),
            backup_keep: 30,
        }
    }
}

impl Settings {
    pub fn practitioner_name(&self) -> String {
        format!("{} {}", self.practitioner_first_name, self.practitioner_family_name)
            .trim()
            .to_string()
    }

    /// Les informations obligatoires manquantes pour pouvoir facturer.
    pub fn missing_for_invoicing(&self) -> Vec<&'static str> {
        let checks = [
            (self.practitioner_family_name.as_str(), "nom du praticien"),
            (&self.professional_id, "identifiant professionnel (ADELI/RPPS)"),
            (&self.siret, "SIRET"),
            (&self.address_street, "adresse du cabinet"),
            (&self.address_city, "ville du cabinet"),
        ];
        checks
            .into_iter()
            .filter(|(value, _)| value.trim().is_empty())
            .map(|(_, label)| label)
            .collect()
    }
}

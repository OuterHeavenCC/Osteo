//! Les paramètres du cabinet et du praticien.
//!
//! Pour l'instant un seul praticien par installation ; le multi-praticien
//! (avec un tampon et une signature chacun) viendra plus tard.

use serde::{Deserialize, Serialize};

use super::money::Amount;

/// Un tarif prédéfini (« Enfant », « Partenariat Be Good Fitness »…).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rate {
    /// Nom court, affiché sur le bouton de choix à la facturation.
    pub name: String,
    /// Désignation de l'acte imprimée sur la facture.
    pub label: String,
    pub amount: Amount,
}

impl Rate {
    pub fn standard() -> Self {
        Self {
            name: "Consultation".into(),
            label: "Consultation d'ostéopathie".into(),
            amount: Amount(6000),
        }
    }
}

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

    /// Les tarifs proposés à la facturation (au moins un).
    ///
    /// `#[serde(default)]` sur le champ lui-même : s'il est absent du JSON
    /// (paramètres enregistrés avant l'arrivée des tarifs), on obtient une
    /// liste *vide*, que `normalize` complète avec l'ancien tarif unique.
    #[serde(default)]
    pub rates: Vec<Rate>,
    /// Position dans `rates` du tarif proposé par défaut.
    pub default_rate: usize,

    /// Ancien tarif unique (avant les tarifs multiples) : lu pour la reprise
    /// des anciens paramètres, jamais réécrit (`skip_serializing`).
    #[serde(rename = "default_amount", skip_serializing)]
    pub legacy_amount: Option<Amount>,
    #[serde(rename = "default_label", skip_serializing)]
    pub legacy_label: Option<String>,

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
            rates: vec![Rate::standard()],
            default_rate: 0,
            legacy_amount: None,
            legacy_label: None,
            invoice_footer: "TVA non applicable, article 261-4-1° du CGI.".into(),
            invoice_start_number: 1,
            backup_dir: String::new(),
            backup_keep: 30,
        }
    }
}

impl Settings {
    /// Remet les paramètres d'aplomb après lecture : reprise de l'ancien tarif
    /// unique, et tarif par défaut toujours valide.
    pub fn normalize(mut self) -> Self {
        // `take()` vide l'Option et renvoie son contenu : l'ancien champ ne
        // sert qu'une fois.
        let (legacy_amount, legacy_label) = (self.legacy_amount.take(), self.legacy_label.take());
        if self.rates.is_empty() {
            let standard = Rate::standard();
            self.rates.push(Rate {
                amount: legacy_amount.unwrap_or(standard.amount),
                label: legacy_label.unwrap_or(standard.label),
                name: standard.name,
            });
        }
        if self.default_rate >= self.rates.len() {
            self.default_rate = 0;
        }
        self
    }

    /// Le tarif proposé par défaut.
    pub fn default_rate(&self) -> Rate {
        self.rates.get(self.default_rate).cloned().unwrap_or_else(Rate::standard)
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reprise_de_l_ancien_tarif_unique() {
        // Paramètres tels qu'enregistrés avant l'arrivée des tarifs multiples.
        let json = r#"{"siret":"123","default_amount":5500,"default_label":"Séance"}"#;
        let s: Settings = serde_json::from_str::<Settings>(json).unwrap().normalize();
        assert_eq!(s.rates.len(), 1);
        assert_eq!(s.rates[0].amount, Amount(5500));
        assert_eq!(s.rates[0].label, "Séance");
        assert_eq!(s.siret, "123");

        // Une fois réenregistrés, les anciens champs disparaissent.
        let rewritten = serde_json::to_string(&s).unwrap();
        assert!(!rewritten.contains("default_amount"));
        let again: Settings = serde_json::from_str::<Settings>(&rewritten).unwrap().normalize();
        assert_eq!(again, s);
    }

    #[test]
    fn tarif_par_defaut_hors_limites() {
        let s = Settings { default_rate: 7, ..Settings::default() }.normalize();
        assert_eq!(s.default_rate, 0);
    }
}

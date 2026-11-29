//! Les cabinets (lieux d'exercice).

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

/// Un cabinet. Les champs sont stockés en JSON (voir `db/cabinets.rs`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cabinet {
    /// Pas dans le JSON : c'est la clé de la ligne en base.
    #[serde(skip)]
    pub id: Option<i64>,
    pub name: String,
    pub address_street: String,
    pub address_complement: String,
    pub address_zipcode: String,
    pub address_city: String,
    pub phone: String,
    pub email: String,
    /// Pas dans le JSON non plus : date de suppression (colonne
    /// `deleted_at`). Un cabinet supprimé n'est plus proposé, mais les
    /// consultations et factures qui y ont été faites le gardent.
    #[serde(skip)]
    pub deleted_at: Option<NaiveDateTime>,
}

impl Cabinet {
    /// Le cabinet est-il encore proposé (connexion, changement de cabinet) ?
    pub fn is_active(&self) -> bool {
        self.deleted_at.is_none()
    }

    /// Le nom affiché : le nom donné, sinon la ville, sinon « Cabinet ».
    pub fn display_name(&self) -> String {
        [self.name.trim(), self.address_city.trim()]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or("Cabinet")
            .to_string()
    }
}

/// Le lien « tel praticien exerce dans tel cabinet ».
///
/// Le SIRET est porté ici : en France, chaque établissement (lieu
/// d'exercice) d'un professionnel a son propre numéro SIRET.
#[derive(Debug, Clone, PartialEq)]
pub struct Membership {
    pub practitioner_id: i64,
    pub cabinet_id: i64,
    pub siret: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nom_affiche() {
        let mut c = Cabinet::default();
        assert_eq!(c.display_name(), "Cabinet");
        c.address_city = "Lyon".into();
        assert_eq!(c.display_name(), "Lyon");
        c.name = "Cabinet Bellecour".into();
        assert_eq!(c.display_name(), "Cabinet Bellecour");
    }
}

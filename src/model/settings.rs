//! Les paramètres **globaux** de l'installation (communs à tous les
//! praticiens). Les réglages propres à un praticien sont dans son profil
//! (`model/practitioner.rs`), ceux d'un lieu dans son cabinet.

use serde::{Deserialize, Serialize};

/// `#[serde(default)]` : un champ absent du JSON prend sa valeur par défaut ;
/// un champ inconnu (par exemple ceux des anciennes versions, quand ces
/// paramètres contenaient aussi le praticien et le cabinet) est ignoré.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Dossier des sauvegardes automatiques ; vide = dossier par défaut.
    pub backup_dir: String,
    /// Nombre de sauvegardes automatiques à conserver.
    pub backup_keep: i64,
    /// Dernier praticien connecté, présélectionné à l'écran de connexion.
    pub last_practitioner: Option<i64>,
    /// Date de l'import d'une base d'un autre logiciel : les séances
    /// antérieures relèvent de l'ancien logiciel et ne sont pas signalées
    /// « à facturer ».
    pub imported_at: Option<chrono::NaiveDateTime>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            backup_dir: String::new(),
            backup_keep: 30,
            last_practitioner: None,
            imported_at: None,
        }
    }
}

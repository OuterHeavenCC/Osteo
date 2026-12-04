//! Accès à la base de données SQLite.
//!
//! Toute la base tient dans un seul fichier (par défaut
//! `~/.local/share/osteo/osteo.db`). On peut en choisir un autre avec la
//! variable d'environnement `OSTEO_DB`, pratique pour tester sans toucher
//! aux vraies données : `OSTEO_DB=/tmp/essai.db cargo run`.
//!
//! Les requêtes sont rangées par thème (`patients.rs`, plus tard
//! `consultations.rs`, `factures.rs`…), chacune ajoutant des méthodes à `Db`.

mod backup;
mod cabinets;
mod consultations;
mod documents;
mod images;
mod import;
mod invoice_emails;
mod invoices;
mod migrations;
mod patients;
mod practitioners;
mod questionnaires;
mod settings;
mod templates;

use std::path::PathBuf;

use rusqlite::Connection;

pub use rusqlite::Error;
pub type Result<T> = std::result::Result<T, Error>;

/// Une action refusée par une règle métier (et non par une panne) : la base
/// n'a pas été modifiée. Elle voyage dans l'erreur rusqlite
/// (`Error::ToSqlConversionFailure`, la seule variante qui porte une erreur
/// quelconque sans feature supplémentaire), pour garder un seul `Result` ;
/// `refusal(&erreur)` la retrouve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Il ne resterait aucun administrateur actif.
    LastAdmin,
    /// Il ne resterait aucun cabinet actif.
    LastCabinet,
    /// Un administrateur ne peut pas se retirer lui-même.
    SelfRetirement,
    /// On ne supprime pas le cabinet dans lequel on travaille.
    CabinetInUse,
    /// Un modèle de consultation doit avoir un nom.
    TemplateNameEmpty,
    /// Le praticien a déjà un modèle de ce nom.
    TemplateNameTaken,
}

impl Refusal {
    /// Le message affiché à l'utilisateur.
    pub fn message(self) -> &'static str {
        match self {
            Refusal::LastAdmin => "Il faut au moins un administrateur.",
            Refusal::LastCabinet => "Il faut au moins un cabinet.",
            Refusal::SelfRetirement => "Vous ne pouvez pas vous retirer vous-même.",
            Refusal::CabinetInUse => "Changez d'abord de cabinet : vous travaillez dans celui-ci.",
            Refusal::TemplateNameEmpty => "Donnez un nom au modèle.",
            Refusal::TemplateNameTaken => "Vous avez déjà un modèle de ce nom.",
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Refusal {}

/// `Refusal` → erreur rusqlite, pour l'opérateur `?`.
impl From<Refusal> for Error {
    fn from(refusal: Refusal) -> Self {
        Error::ToSqlConversionFailure(Box::new(refusal))
    }
}

/// Le refus métier contenu dans cette erreur, s'il y en a un.
pub fn refusal(error: &Error) -> Option<Refusal> {
    match error {
        Error::ToSqlConversionFailure(inner) => inner.downcast_ref::<Refusal>().copied(),
        _ => None,
    }
}

/// Le texte à afficher pour une erreur : le message du refus s'il y en a un,
/// sinon l'erreur technique précédée de `context` (« Retrait impossible »…).
pub fn describe(error: &Error, context: &str) -> String {
    match refusal(error) {
        Some(refusal) => refusal.message().to_string(),
        None => format!("{context} : {error}"),
    }
}

pub use backup::{BackupInfo, inspect_backup};
pub use cabinets::{CabinetRemoval, CabinetSummary};
pub use consultations::ConsultationCount;
pub use invoices::{NewInvoice, Numbering};
pub use patients::DeletionSummary;
pub use practitioners::RetirementSummary;

pub struct Db {
    conn: Connection,
}

impl Db {
    /// Ouvre (ou crée) la base à son emplacement habituel.
    pub fn open_default() -> Result<Self> {
        let path = default_path();
        if let Some(dir) = path.parent() {
            // Si le dossier ne peut pas être créé, l'ouverture échouera
            // juste après avec un message clair : on ignore l'erreur ici.
            let _ = std::fs::create_dir_all(dir);
        }
        Self::from_connection(Connection::open(&path)?)
    }

    /// Base temporaire en mémoire, pour les tests.
    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    /// Accès direct à la connexion, réservé aux tests (pour simuler des
    /// situations particulières).
    #[cfg(test)]
    pub fn conn_for_tests(&self) -> &Connection {
        &self.conn
    }

    fn from_connection(conn: Connection) -> Result<Self> {
        // Les clés étrangères ne sont pas vérifiées par défaut dans SQLite.
        conn.pragma_update(None, "foreign_keys", true)?;
        let mut db = Self { conn };
        migrations::run(&mut db.conn)?;
        Ok(db)
    }
}

pub fn default_path() -> PathBuf {
    if let Some(path) = std::env::var_os("OSTEO_DB") {
        return PathBuf::from(path);
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("osteo")
        .join("osteo.db")
}

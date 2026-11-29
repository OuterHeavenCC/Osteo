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
mod settings;

use std::path::PathBuf;

use rusqlite::Connection;

pub use rusqlite::Error;
pub type Result<T> = std::result::Result<T, Error>;

pub use backup::{BackupInfo, inspect_backup};
pub use invoices::{NewInvoice, Numbering};
pub use patients::DeletionSummary;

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

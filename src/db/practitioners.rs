//! Requêtes sur les praticiens et leurs mots de passe.

use chrono::Local;
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{Db, Result};
use crate::auth;
use crate::model::Practitioner;
use crate::model::practitioner::Profile;

fn from_row(row: &Row) -> rusqlite::Result<Practitioner> {
    let profile: String = row.get("profile")?;
    let hash: Option<String> = row.get("password_hash")?;
    Ok(Practitioner {
        id: Some(row.get("id")?),
        first_name: row.get("first_name")?,
        family_name: row.get("family_name")?,
        has_password: hash.is_some(),
        // Profil illisible (base modifiée à la main) : on repart des défauts.
        profile: serde_json::from_str::<Profile>(&profile)
            .unwrap_or_default()
            .normalize(),
    })
}

fn profile_json(p: &Practitioner) -> String {
    serde_json::to_string(&p.profile).expect("Profile se sérialise toujours")
}

/// Crée un praticien **sans mot de passe** (repris d'un autre logiciel) :
/// il le choisira à sa première connexion.
pub(super) fn insert_without_password(conn: &Connection, p: &Practitioner) -> Result<i64> {
    conn.execute(
        "INSERT INTO practitioners (first_name, family_name, password_hash, profile, created_at)
         VALUES (?1, ?2, NULL, ?3, ?4)",
        params![
            p.first_name,
            p.family_name,
            profile_json(p),
            Local::now().naive_local()
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Met à jour le nom et le profil (aussi utilisable dans une transaction).
pub(super) fn update(conn: &Connection, p: &Practitioner) -> Result<()> {
    let id = p.id.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
    conn.execute(
        "UPDATE practitioners SET first_name = ?1, family_name = ?2, profile = ?3 WHERE id = ?4",
        params![p.first_name, p.family_name, profile_json(p), id],
    )?;
    Ok(())
}

impl Db {
    /// Tous les praticiens, triés par nom.
    pub fn practitioners(&self) -> Result<Vec<Practitioner>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, first_name, family_name, password_hash, profile FROM practitioners
             ORDER BY family_name COLLATE NOCASE, first_name COLLATE NOCASE",
        )?;
        stmt.query_map([], from_row)?.collect()
    }

    pub fn practitioner(&self, id: i64) -> Result<Practitioner> {
        self.conn.query_row(
            "SELECT id, first_name, family_name, password_hash, profile FROM practitioners WHERE id = ?1",
            [id],
            from_row,
        )
    }

    /// Crée un praticien avec son mot de passe ; renvoie son identifiant.
    pub fn insert_practitioner(&self, p: &Practitioner, password: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO practitioners (first_name, family_name, password_hash, profile, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                p.first_name,
                p.family_name,
                auth::hash(password),
                profile_json(p),
                Local::now().naive_local()
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Met à jour le nom et le profil (jamais le mot de passe).
    pub fn update_practitioner(&self, p: &Practitioner) -> Result<()> {
        update(&self.conn, p)
    }

    pub fn set_password(&self, id: i64, password: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE practitioners SET password_hash = ?1 WHERE id = ?2",
            params![auth::hash(password), id],
        )?;
        Ok(())
    }

    /// Le mot de passe est-il le bon ? (Faux s'il n'a pas encore été défini.)
    pub fn check_password(&self, id: i64, password: &str) -> Result<bool> {
        let hash: Option<String> = self
            .conn
            .query_row(
                "SELECT password_hash FROM practitioners WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        Ok(hash.is_some_and(|h| auth::verify(password, &h)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creation_connexion_et_profil() {
        let db = Db::open_in_memory().unwrap();
        let mut p = Practitioner::new("Camille", "Dupont");
        let id = db.insert_practitioner(&p, "mot de passe solide").unwrap();

        assert!(db.check_password(id, "mot de passe solide").unwrap());
        assert!(!db.check_password(id, "mauvais").unwrap());
        assert!(!db.check_password(999, "mot de passe solide").unwrap());

        p.id = Some(id);
        p.profile.theme = "gruvbox".into();
        db.update_practitioner(&p).unwrap();
        let read = db.practitioner(id).unwrap();
        assert_eq!(read.profile.theme, "gruvbox");
        assert!(read.has_password);

        db.set_password(id, "nouveau mot de passe").unwrap();
        assert!(db.check_password(id, "nouveau mot de passe").unwrap());
        assert!(!db.check_password(id, "mot de passe solide").unwrap());
    }

    #[test]
    fn le_mot_de_passe_n_est_jamais_stocke_en_clair() {
        let db = Db::open_in_memory().unwrap();
        let id = db
            .insert_practitioner(&Practitioner::new("A", "B"), "secret123")
            .unwrap();
        let stored: String = db
            .conn
            .query_row(
                "SELECT password_hash FROM practitioners WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!stored.contains("secret123"));
    }
}

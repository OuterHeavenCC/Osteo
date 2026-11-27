//! Requêtes sur les cabinets et sur « qui exerce où » (avec le SIRET).

use rusqlite::{Connection, Row, params};

use super::{Db, Result};
use crate::model::Cabinet;
use crate::model::cabinet::Membership;

fn from_row(row: &Row) -> rusqlite::Result<Cabinet> {
    let data: String = row.get("data")?;
    let mut cabinet: Cabinet = serde_json::from_str(&data).unwrap_or_default();
    cabinet.id = Some(row.get("id")?);
    Ok(cabinet)
}

fn json(cabinet: &Cabinet) -> String {
    serde_json::to_string(cabinet).expect("Cabinet se sérialise toujours")
}

/// Insère un cabinet (aussi utilisable dans une transaction).
pub(super) fn insert(conn: &Connection, cabinet: &Cabinet) -> Result<i64> {
    conn.execute("INSERT INTO cabinets (data) VALUES (?1)", [json(cabinet)])?;
    Ok(conn.last_insert_rowid())
}

/// Rattache un praticien à un cabinet, sauf s'il l'est déjà (son SIRET
/// existant n'est alors pas remplacé).
pub(super) fn add_membership(
    conn: &Connection,
    practitioner_id: i64,
    cabinet_id: i64,
    siret: &str,
) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO memberships (practitioner_id, cabinet_id, siret) VALUES (?1, ?2, ?3)",
        params![practitioner_id, cabinet_id, siret.trim()],
    )?;
    Ok(())
}

impl Db {
    pub fn cabinets(&self) -> Result<Vec<Cabinet>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, data FROM cabinets ORDER BY id")?;
        stmt.query_map([], from_row)?.collect()
    }

    pub fn insert_cabinet(&self, cabinet: &Cabinet) -> Result<i64> {
        insert(&self.conn, cabinet)
    }

    pub fn update_cabinet(&self, cabinet: &Cabinet) -> Result<()> {
        let id = cabinet.id.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        self.conn.execute(
            "UPDATE cabinets SET data = ?1 WHERE id = ?2",
            params![json(cabinet), id],
        )?;
        Ok(())
    }

    /// Les cabinets où exerce un praticien (avec son SIRET pour chacun).
    pub fn memberships_of(&self, practitioner_id: i64) -> Result<Vec<Membership>> {
        let mut stmt = self.conn.prepare(
            "SELECT practitioner_id, cabinet_id, siret FROM memberships
             WHERE practitioner_id = ?1 ORDER BY cabinet_id",
        )?;
        stmt.query_map([practitioner_id], |r| {
            Ok(Membership {
                practitioner_id: r.get(0)?,
                cabinet_id: r.get(1)?,
                siret: r.get(2)?,
            })
        })?
        .collect()
    }

    /// Le praticien exerce dans ce cabinet, avec ce SIRET (crée ou met à jour).
    pub fn set_membership(&self, practitioner_id: i64, cabinet_id: i64, siret: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO memberships (practitioner_id, cabinet_id, siret) VALUES (?1, ?2, ?3)
             ON CONFLICT (practitioner_id, cabinet_id) DO UPDATE SET siret = excluded.siret",
            params![practitioner_id, cabinet_id, siret.trim()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Practitioner;

    #[test]
    fn cabinets_et_rattachements() {
        let db = Db::open_in_memory().unwrap();
        let pid = db
            .insert_practitioner(&Practitioner::new("A", "B"), "motdepasse")
            .unwrap();
        let mut c = Cabinet {
            name: "Bellecour".into(),
            address_city: "Lyon".into(),
            ..Cabinet::default()
        };
        let cid = db.insert_cabinet(&c).unwrap();
        c.id = Some(cid);
        c.phone = "04 00 00 00 00".into();
        db.update_cabinet(&c).unwrap();
        assert_eq!(db.cabinets().unwrap(), vec![c]);

        db.set_membership(pid, cid, " 123 ").unwrap();
        db.set_membership(pid, cid, "456").unwrap(); // mise à jour, pas de doublon
        let m = db.memberships_of(pid).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].siret, "456");
    }
}

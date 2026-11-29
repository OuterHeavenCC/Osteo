//! Requêtes sur les cabinets et sur « qui exerce où » (avec le SIRET).

use chrono::{NaiveDateTime, Timelike};
use rusqlite::{Connection, Row, TransactionBehavior, params};

use super::{Db, Refusal, Result};
use crate::model::Cabinet;
use crate::model::cabinet::Membership;

fn from_row(row: &Row) -> rusqlite::Result<Cabinet> {
    let data: String = row.get("data")?;
    let mut cabinet: Cabinet = serde_json::from_str(&data).unwrap_or_default();
    cabinet.id = Some(row.get("id")?);
    cabinet.deleted_at = row.get("deleted_at")?;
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

/// Ce qu'est devenu un cabinet supprimé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CabinetRemoval {
    /// Il n'avait jamais servi : effacé (avec les SIRET qui s'y rattachaient).
    Erased,
    /// Des consultations ou des factures y renvoient : gardé, marqué supprimé.
    Archived,
}

/// Ce que la confirmation de suppression d'un cabinet affiche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CabinetSummary {
    pub name: String,
    pub consultations: usize,
    pub invoices: usize,
    /// Les praticiens actifs dont c'est le cabinet par défaut.
    pub default_for: Vec<String>,
}

impl CabinetSummary {
    /// Le cabinet a-t-il servi (il sera alors gardé, et non effacé) ?
    pub fn used(&self) -> bool {
        self.consultations > 0 || self.invoices > 0
    }
}

/// Nombre de consultations et de factures (avoirs compris) faites dans ce cabinet.
fn usage(conn: &Connection, id: i64) -> Result<(usize, usize)> {
    let consultations: i64 = conn.query_row(
        "SELECT COUNT(*) FROM consultations WHERE cabinet_id = ?1",
        [id],
        |r| r.get(0),
    )?;
    let invoices: i64 = conn.query_row(
        "SELECT COUNT(*) FROM invoices WHERE cabinet_id = ?1",
        [id],
        |r| r.get(0),
    )?;
    Ok((consultations as usize, invoices as usize))
}

impl Db {
    /// Tous les cabinets, **supprimés compris** : une consultation en cours
    /// ou une facture peut renvoyer à un cabinet supprimé depuis. Les écrans
    /// qui ne proposent que les actifs filtrent avec `Cabinet::is_active`.
    pub fn cabinets(&self) -> Result<Vec<Cabinet>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, data, deleted_at FROM cabinets ORDER BY id")?;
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

    /// Supprime un cabinet. S'il n'a jamais servi, il est effacé ; sinon il
    /// est seulement marqué supprimé, car son historique le garde. Refusé
    /// (`Refusal::LastCabinet`) s'il ne resterait aucun cabinet actif.
    pub fn delete_cabinet(&mut self, id: i64, now: NaiveDateTime) -> Result<CabinetRemoval> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let others: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM cabinets WHERE deleted_at IS NULL AND id <> ?1)",
            [id],
            |r| r.get(0),
        )?;
        if !others {
            return Err(Refusal::LastCabinet.into());
        }
        let (consultations, invoices) = usage(&tx, id)?;
        let removal = if consultations == 0 && invoices == 0 {
            // Les SIRET partent avec (`ON DELETE CASCADE`).
            tx.execute("DELETE FROM cabinets WHERE id = ?1", [id])?;
            CabinetRemoval::Erased
        } else {
            tx.execute(
                "UPDATE cabinets SET deleted_at = ?1 WHERE id = ?2",
                params![now.with_nanosecond(0).unwrap_or(now), id],
            )?;
            CabinetRemoval::Archived
        };
        tx.commit()?;
        Ok(removal)
    }

    /// Rétablit un cabinet supprimé (marqué) : il est de nouveau proposé,
    /// avec les SIRET de chacun.
    pub fn restore_cabinet(&self, id: i64) -> Result<()> {
        self.conn
            .execute("UPDATE cabinets SET deleted_at = NULL WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Ce que la suppression d'un cabinet toucherait.
    pub fn cabinet_summary(&self, id: i64) -> Result<CabinetSummary> {
        let cabinet = self.conn.query_row(
            "SELECT id, data, deleted_at FROM cabinets WHERE id = ?1",
            [id],
            from_row,
        )?;
        let (consultations, invoices) = usage(&self.conn, id)?;
        let default_for = self
            .practitioners()?
            .into_iter()
            .filter(|p| p.is_active() && p.profile.default_cabinet == Some(id))
            .map(|p| p.full_name())
            .collect();
        Ok(CabinetSummary {
            name: cabinet.display_name(),
            consultations,
            invoices,
            default_for,
        })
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

    fn at() -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 29)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap()
    }

    fn named(name: &str) -> Cabinet {
        Cabinet {
            name: name.into(),
            ..Cabinet::default()
        }
    }

    #[test]
    fn suppression_d_un_cabinet() {
        let mut db = Db::open_in_memory().unwrap();
        let pid = db
            .insert_practitioner(&Practitioner::new("A", "B"), "motdepasse")
            .unwrap();
        let used = db.insert_cabinet(&named("Bellecour")).unwrap();
        let unused = db.insert_cabinet(&named("Croix-Rousse")).unwrap();
        let other = db.insert_cabinet(&named("Part-Dieu")).unwrap();
        db.set_membership(pid, unused, "1").unwrap();
        db.set_membership(pid, used, "2").unwrap();
        let mut p = db.practitioner(pid).unwrap();
        p.profile.default_cabinet = Some(used);
        db.update_practitioner(&p).unwrap();
        db.conn
            .execute_batch(&format!(
                "INSERT INTO patients (id, family_name, first_name, birth_date, created_at)
                     VALUES (1, 'Martin', 'Léa', '1992-03-12', '2026-01-01');
                 INSERT INTO consultations (patient_id, date, kind, status, practitioner_id, cabinet_id)
                     VALUES (1, '2026-11-27 10:00:00', 'normal', 'closed', {pid}, {used});"
            ))
            .unwrap();

        let s = db.cabinet_summary(used).unwrap();
        assert_eq!((s.consultations, s.invoices), (1, 0));
        assert!(s.used());
        assert_eq!(s.default_for, vec!["A B".to_string()]);
        assert!(!db.cabinet_summary(unused).unwrap().used());

        // Jamais utilisé : effacé, SIRET compris.
        assert_eq!(
            db.delete_cabinet(unused, at()).unwrap(),
            CabinetRemoval::Erased
        );
        assert!(db.cabinets().unwrap().iter().all(|c| c.id != Some(unused)));
        assert_eq!(db.memberships_of(pid).unwrap().len(), 1);

        // Utilisé : gardé, marqué ; la consultation garde son cabinet.
        assert_eq!(
            db.delete_cabinet(used, at()).unwrap(),
            CabinetRemoval::Archived
        );
        let kept = db.cabinets().unwrap();
        let archived = kept.iter().find(|c| c.id == Some(used)).unwrap();
        assert_eq!(archived.deleted_at, Some(at()));
        assert!(!archived.is_active());
        let cabinet_of: i64 = db
            .conn
            .query_row("SELECT cabinet_id FROM consultations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cabinet_of, used);

        // Le dernier cabinet actif ne se supprime pas.
        let refus = db.delete_cabinet(other, at()).unwrap_err();
        assert_eq!(crate::db::refusal(&refus), Some(Refusal::LastCabinet));

        // Rétablissement : de nouveau actif, SIRET retrouvé.
        db.restore_cabinet(used).unwrap();
        assert!(db.cabinets().unwrap().iter().all(Cabinet::is_active));
        assert_eq!(db.memberships_of(pid).unwrap()[0].siret, "2");
    }
}

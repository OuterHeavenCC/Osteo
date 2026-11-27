//! Requêtes sur l'historique des envois de factures par e-mail.

use std::collections::HashMap;

use rusqlite::{Row, params};

use super::{Db, Result};
use crate::model::invoice_email::{EmailStatus, InvoiceEmail};

fn from_row(row: &Row) -> rusqlite::Result<InvoiceEmail> {
    Ok(InvoiceEmail {
        id: row.get("id")?,
        invoice_id: row.get("invoice_id")?,
        practitioner_id: row.get("practitioner_id")?,
        sent_at: row.get("sent_at")?,
        recipient: row.get("recipient")?,
        ok: row.get("ok")?,
        error: row.get("error")?,
    })
}

impl Db {
    /// Enregistre une tentative d'envoi (réussie ou non).
    pub fn insert_invoice_email(&self, e: &InvoiceEmail) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO invoice_emails (invoice_id, practitioner_id, sent_at, recipient, ok, error)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![e.invoice_id, e.practitioner_id, e.sent_at, e.recipient.trim(), e.ok, e.error],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Les envois d'une facture, du plus récent au plus ancien.
    pub fn invoice_email_history(&self, invoice_id: i64) -> Result<Vec<InvoiceEmail>> {
        let mut stmt = self.conn.prepare(
            "SELECT * FROM invoice_emails WHERE invoice_id = ?1 ORDER BY sent_at DESC, id DESC",
        )?;
        stmt.query_map([invoice_id], from_row)?.collect()
    }

    /// L'état d'envoi de chaque facture d'un praticien (absente = jamais envoyée).
    pub fn email_statuses(&self, practitioner_id: i64) -> Result<HashMap<i64, EmailStatus>> {
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM invoice_emails WHERE practitioner_id = ?1")?;
        let all: Vec<InvoiceEmail> = stmt
            .query_map([practitioner_id], from_row)?
            .collect::<Result<_>>()?;
        let mut by_invoice: HashMap<i64, Vec<&InvoiceEmail>> = HashMap::new();
        for e in &all {
            by_invoice.entry(e.invoice_id).or_default().push(e);
        }
        Ok(by_invoice
            .into_iter()
            .map(|(id, list)| (id, EmailStatus::from_history(list)))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(h: u32) -> chrono::NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 11, 27)
            .unwrap()
            .and_hms_opt(h, 0, 0)
            .unwrap()
    }

    fn base() -> Db {
        let db = Db::open_in_memory().unwrap();
        db.conn
            .execute_batch(
                "INSERT INTO practitioners (id, family_name, profile, created_at) VALUES (1, 'A', '{}', ''), (2, 'B', '{}', '');
                 INSERT INTO patients (id, family_name, birth_date, created_at) VALUES (1, 'P', '2000-01-01', '');
                 INSERT INTO invoices (id, kind, practitioner_id, year, sequence, date, patient_id, amount_cents, payment_method, snapshot)
                 VALUES (1, 'invoice', 1, 2026, 1, '', 1, 5500, 'card', '{}'),
                        (2, 'invoice', 1, 2026, 2, '', 1, 5500, 'card', '{}'),
                        (3, 'invoice', 2, 2026, 1, '', 1, 5500, 'card', '{}');",
            )
            .unwrap();
        db
    }

    fn attempt(db: &Db, invoice_id: i64, practitioner_id: i64, h: u32, ok: bool) {
        db.insert_invoice_email(&InvoiceEmail {
            id: 0,
            invoice_id,
            practitioner_id,
            sent_at: at(h),
            recipient: "lea@example.fr".into(),
            ok,
            error: if ok {
                String::new()
            } else {
                "Serveur injoignable".into()
            },
        })
        .unwrap();
    }

    #[test]
    fn historique_et_etats() {
        let db = base();
        assert!(db.email_statuses(1).unwrap().is_empty(), "jamais envoyée");
        attempt(&db, 1, 1, 9, true);
        attempt(&db, 1, 1, 10, false);
        assert_eq!(
            db.email_statuses(1).unwrap()[&1],
            EmailStatus::Failed("Serveur injoignable".into())
        );
        attempt(&db, 1, 1, 11, true);
        assert_eq!(db.email_statuses(1).unwrap()[&1], EmailStatus::Sent(at(11)));
        attempt(&db, 2, 1, 12, false);
        assert!(matches!(
            db.email_statuses(1).unwrap()[&2],
            EmailStatus::Failed(_)
        ));
        // Chaque praticien ne voit que ses envois.
        attempt(&db, 3, 2, 9, true);
        assert!(!db.email_statuses(1).unwrap().contains_key(&3));
        assert_eq!(db.email_statuses(2).unwrap().len(), 1);
        // Historique : le plus récent d'abord.
        let h = db.invoice_email_history(1).unwrap();
        assert_eq!(
            h.iter().map(|e| e.sent_at).collect::<Vec<_>>(),
            [at(11), at(10), at(9)]
        );
    }
}

//! Requêtes sur la table `documents` (documents du dossier patient).

use chrono::Local;
use rusqlite::{Connection, Row, params};

use super::{Db, Result};
use crate::model::document::{Document, DocumentFields, DocumentFile, ImageFormat};

/// Colonnes lues pour la liste : tout sauf le contenu, dont on ne prend que
/// la taille (`length(data)`), pour ne pas charger des Mo inutilement.
const COLUMNS: &str =
    "id, patient_id, name, document_date, description, format, length(data), added_by, added_at";

fn from_row(row: &Row) -> rusqlite::Result<Document> {
    let format: String = row.get(5)?;
    let size: i64 = row.get(6)?;
    Ok(Document {
        id: row.get(0)?,
        patient_id: row.get(1)?,
        name: row.get(2)?,
        date: row.get(3)?,
        description: row.get(4)?,
        // La contrainte CHECK de la table garantit un code connu.
        format: ImageFormat::from_code(&format).unwrap_or(ImageFormat::Pdf),
        size: size as usize,
        added_by: row.get(7)?,
        added_at: row.get(8)?,
    })
}

pub(super) fn insert(
    conn: &Connection,
    patient_id: i64,
    fields: &DocumentFields,
    file: &DocumentFile,
    added_by: Option<i64>,
) -> Result<i64> {
    conn.execute(
        "INSERT INTO documents
            (patient_id, name, document_date, description, format, data, added_by, added_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            patient_id,
            fields.name.trim(),
            fields.date,
            fields.description,
            file.format.code(),
            file.data,
            added_by,
            Local::now().naive_local(),
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

impl Db {
    /// Ajoute un document au dossier d'un patient et renvoie son numéro.
    pub fn insert_document(
        &self,
        patient_id: i64,
        fields: &DocumentFields,
        file: &DocumentFile,
        added_by: Option<i64>,
    ) -> Result<i64> {
        insert(&self.conn, patient_id, fields, file, added_by)
    }

    /// Les documents d'un patient, du plus récent au plus ancien (à date
    /// égale, le dernier ajouté d'abord).
    pub fn documents(&self, patient_id: i64) -> Result<Vec<Document>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM documents WHERE patient_id = ?1
             ORDER BY document_date DESC, id DESC"
        ))?;
        // `collect` sur des `Result` : on obtient `Ok(Vec)` ou la première erreur.
        stmt.query_map([patient_id], from_row)?.collect()
    }

    /// Le contenu d'un document, lu au moment de l'ouvrir.
    pub fn document_data(&self, id: i64) -> Result<DocumentFile> {
        self.conn.query_row(
            "SELECT format, data FROM documents WHERE id = ?1",
            [id],
            |row| {
                let format: String = row.get(0)?;
                Ok(DocumentFile {
                    format: ImageFormat::from_code(&format).unwrap_or(ImageFormat::Pdf),
                    data: row.get(1)?,
                })
            },
        )
    }

    /// Modifie le nom, la date et la description ; jamais le fichier.
    pub fn update_document(&self, id: i64, fields: &DocumentFields) -> Result<()> {
        self.conn.execute(
            "UPDATE documents SET name = ?2, document_date = ?3, description = ?4 WHERE id = ?1",
            params![id, fields.name.trim(), fields.date, fields.description],
        )?;
        Ok(())
    }

    pub fn delete_document(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM documents WHERE id = ?1", [id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Patient;
    use crate::model::image::TINY_PNG;
    use chrono::NaiveDate;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn fields(name: &str, date: NaiveDate) -> DocumentFields {
        DocumentFields {
            name: name.to_string(),
            date,
            description: String::new(),
        }
    }

    fn pdf() -> DocumentFile {
        DocumentFile {
            format: ImageFormat::Pdf,
            data: b"%PDF-1.7 contenu".to_vec(),
        }
    }

    fn patient(db: &Db, name: &str) -> i64 {
        db.insert_patient(&Patient::new(name, "Alex", date(1980, 1, 1)))
            .unwrap()
    }

    #[test]
    fn liste_triee_par_date_puis_ajout() {
        let db = Db::open_in_memory().unwrap();
        let p = patient(&db, "Martin");
        let old = db
            .insert_document(p, &fields("Ancien", date(2026, 2, 1)), &pdf(), None)
            .unwrap();
        let recent = db
            .insert_document(p, &fields("Récent", date(2026, 6, 15)), &pdf(), None)
            .unwrap();
        let first = db
            .insert_document(p, &fields("Même jour 1", date(2026, 4, 1)), &pdf(), None)
            .unwrap();
        let second = db
            .insert_document(p, &fields("Même jour 2", date(2026, 4, 1)), &pdf(), None)
            .unwrap();

        let ids: Vec<i64> = db.documents(p).unwrap().iter().map(|d| d.id).collect();
        assert_eq!(ids, [recent, second, first, old]);

        // Un autre patient n'en voit aucun.
        let other = patient(&db, "Durand");
        assert!(db.documents(other).unwrap().is_empty());
    }

    #[test]
    fn contenu_relu_a_l_identique() {
        let db = Db::open_in_memory().unwrap();
        let p = patient(&db, "Martin");
        let file = DocumentFile {
            format: ImageFormat::Png,
            data: TINY_PNG.to_vec(),
        };
        let mut f = fields("  Photo  ", date(2026, 3, 12));
        f.description = "Posture debout".into();
        let id = db.insert_document(p, &f, &file, None).unwrap();

        let d = &db.documents(p).unwrap()[0];
        assert_eq!(d.name, "Photo", "le nom est enregistré sans espaces autour");
        assert_eq!(d.description, "Posture debout");
        assert_eq!(d.format, ImageFormat::Png);
        assert_eq!(d.size, TINY_PNG.len());
        assert_eq!(d.added_by, None);
        assert_eq!(db.document_data(id).unwrap(), file);
    }

    #[test]
    fn auteur_enregistre() {
        let db = Db::open_in_memory().unwrap();
        let p = patient(&db, "Martin");
        db.conn
            .execute("INSERT INTO practitioners (id, family_name, profile, created_at) VALUES (9, 'Dupont', '{}', '')", [])
            .unwrap();
        db.insert_document(p, &fields("Radio", date(2026, 3, 12)), &pdf(), Some(9))
            .unwrap();
        assert_eq!(db.documents(p).unwrap()[0].added_by, Some(9));
    }

    #[test]
    fn modifier_sans_toucher_au_fichier_puis_supprimer() {
        let db = Db::open_in_memory().unwrap();
        let p = patient(&db, "Martin");
        let a = db
            .insert_document(p, &fields("Radio", date(2026, 3, 12)), &pdf(), None)
            .unwrap();
        let b = db
            .insert_document(p, &fields("Écho", date(2026, 3, 1)), &pdf(), None)
            .unwrap();

        let changed = DocumentFields {
            name: "Radio lombaire".into(),
            date: date(2026, 1, 5),
            description: "L4-L5".into(),
        };
        db.update_document(a, &changed).unwrap();
        let docs = db.documents(p).unwrap();
        let d = docs.iter().find(|d| d.id == a).unwrap();
        assert_eq!(
            (d.name.as_str(), d.date, d.description.as_str()),
            ("Radio lombaire", date(2026, 1, 5), "L4-L5")
        );
        assert_eq!(d.format, ImageFormat::Pdf);
        assert_eq!(db.document_data(a).unwrap(), pdf());

        db.delete_document(b).unwrap();
        let ids: Vec<i64> = db.documents(p).unwrap().iter().map(|d| d.id).collect();
        assert_eq!(ids, [a]);
    }
}

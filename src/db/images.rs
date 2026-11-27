//! Requêtes sur la table `images` (tampon, signature).

use chrono::Local;
use rusqlite::params;

use super::{Db, Result};
use crate::model::image::{ImageFormat, StoredImage};

impl Db {
    /// Enregistre une image et renvoie son numéro définitif.
    pub fn insert_image(&self, image: &StoredImage) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO images (format, data, created_at) VALUES (?1, ?2, ?3)",
            params![image.format.code(), image.data, Local::now().naive_local()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn image(&self, id: i64) -> Result<StoredImage> {
        self.conn.query_row(
            "SELECT format, data FROM images WHERE id = ?1",
            [id],
            |row| {
                let format: String = row.get(0)?;
                Ok(StoredImage {
                    // La contrainte CHECK de la table garantit un code connu.
                    format: ImageFormat::from_code(&format).unwrap_or(ImageFormat::Png),
                    data: row.get(1)?,
                })
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::image::TINY_PNG;

    #[test]
    fn enregistrer_relire_et_ne_jamais_modifier() {
        let db = Db::open_in_memory().unwrap();
        let image = StoredImage {
            format: ImageFormat::Png,
            data: TINY_PNG.to_vec(),
        };
        let id = db.insert_image(&image).unwrap();
        assert_eq!(db.image(id).unwrap(), image);

        // Comme les factures, une image enregistrée est immuable.
        assert!(
            db.conn
                .execute("UPDATE images SET data = x'00' WHERE id = ?1", [id])
                .is_err()
        );
        assert!(
            db.conn
                .execute("DELETE FROM images WHERE id = ?1", [id])
                .is_err()
        );
    }
}

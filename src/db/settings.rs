//! Lecture et écriture des paramètres (une seule ligne, en JSON).

use rusqlite::{OptionalExtension, params};

use super::{Db, Result};
use crate::model::Settings;

impl Db {
    /// Les paramètres enregistrés, ou les valeurs par défaut au premier lancement.
    pub fn settings(&self) -> Result<Settings> {
        let json: Option<String> = self
            .conn
            .query_row("SELECT data FROM settings WHERE id = 1", [], |row| row.get(0))
            // `optional()` transforme « aucune ligne » en `None` au lieu d'une erreur.
            .optional()?;

        Ok(match json {
            // JSON illisible (base modifiée à la main) : on repart des défauts
            // plutôt que d'empêcher l'application de démarrer.
            Some(json) => serde_json::from_str::<Settings>(&json).unwrap_or_default().normalize(),
            None => Settings::default(),
        })
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let json = serde_json::to_string(settings).expect("Settings se sérialise toujours");
        // « UPSERT » : insère la ligne, ou la remplace si elle existe déjà.
        self.conn.execute(
            "INSERT INTO settings (id, data) VALUES (1, ?1)
             ON CONFLICT (id) DO UPDATE SET data = excluded.data",
            params![json],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Amount;

    #[test]
    fn defauts_puis_enregistrement() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.settings().unwrap(), Settings::default());

        // `..Default::default()` : les autres champs prennent leur valeur par défaut.
        let s = Settings {
            siret: "123 456 789 00012".into(),
            default_rate: 1,
            rates: vec![
                crate::model::settings::Rate::standard(),
                crate::model::settings::Rate { name: "Enfant".into(), label: "Consultation enfant".into(), amount: Amount(5000) },
            ],
            ..Default::default()
        };
        db.save_settings(&s).unwrap();
        db.save_settings(&s).unwrap(); // deux fois : pas de doublon
        assert_eq!(db.settings().unwrap(), s);
    }
}

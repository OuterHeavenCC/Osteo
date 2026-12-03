//! Requêtes sur la table `questionnaire_results` : un résultat par
//! questionnaire et par consultation.

use std::collections::HashMap;

use chrono::NaiveDateTime;
use rusqlite::{Row, params};

use super::{Db, Result};
use crate::model::questionnaire::catalogue::rank;
use crate::model::questionnaire::{Level, Mode, PreviousResult, QuestionnaireResult};

const DATE_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

/// Lit une liste d'entiers enregistrée en JSON (`[44]`) ; vide si illisible.
fn numbers(json: &str) -> Vec<i32> {
    serde_json::from_str(json).unwrap_or_default()
}

fn from_row(row: &Row) -> rusqlite::Result<QuestionnaireResult> {
    let mode: String = row.get("mode")?;
    let answers: Option<String> = row.get("answers")?;
    let scores: String = row.get("scores")?;
    let level: String = row.get("level")?;
    let recorded_at: String = row.get("recorded_at")?;
    Ok(QuestionnaireResult {
        id: Some(row.get("id")?),
        consultation_id: row.get("consultation_id")?,
        questionnaire: row.get("questionnaire")?,
        mode: Mode::from_code(&mode),
        answers: answers.as_deref().map(numbers),
        scores: numbers(&scores),
        level: Level::from_code(&level),
        summary: row.get("summary")?,
        label: row.get("label")?,
        recorded_at: NaiveDateTime::parse_from_str(&recorded_at, DATE_FORMAT).unwrap_or_default(),
    })
}

impl Db {
    /// Enregistre un résultat ; s'il y en avait déjà un pour ce
    /// questionnaire dans cette consultation, il est remplacé (« Refaire »).
    pub fn save_questionnaire_result(&self, r: &QuestionnaireResult) -> Result<i64> {
        let answers = r
            .answers
            .as_ref()
            .map(|a| serde_json::to_string(a).expect("une liste d'entiers se sérialise"));
        let scores = serde_json::to_string(&r.scores).expect("une liste d'entiers se sérialise");
        // « ON CONFLICT … DO UPDATE » (upsert) : insère, ou met à jour la
        // ligne existante si la contrainte UNIQUE est violée.
        self.conn.query_row(
            "INSERT INTO questionnaire_results (consultation_id, questionnaire, mode, answers,
                 scores, level, summary, label, recorded_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (consultation_id, questionnaire) DO UPDATE SET
                 mode = excluded.mode, answers = excluded.answers, scores = excluded.scores,
                 level = excluded.level, summary = excluded.summary, label = excluded.label,
                 recorded_at = excluded.recorded_at
             RETURNING id",
            params![
                r.consultation_id,
                r.questionnaire,
                r.mode.code(),
                answers,
                scores,
                r.level.code(),
                r.summary,
                r.label,
                r.recorded_at.format(DATE_FORMAT).to_string(),
            ],
            |row| row.get(0),
        )
    }

    /// Les résultats d'une consultation, dans l'ordre du catalogue.
    pub fn questionnaire_results_of(
        &self,
        consultation_id: i64,
    ) -> Result<Vec<QuestionnaireResult>> {
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM questionnaire_results WHERE consultation_id = ?1")?;
        let mut results = stmt
            .query_map([consultation_id], from_row)?
            .collect::<Result<Vec<_>>>()?;
        results.sort_by_key(|r| rank(&r.questionnaire));
        Ok(results)
    }

    /// Pour chaque questionnaire, la passation la plus récente du patient
    /// lors d'une consultation **antérieure** à `consultation_id` (par date,
    /// puis par numéro à date égale).
    pub fn previous_questionnaire_results(
        &self,
        patient_id: i64,
        consultation_id: i64,
    ) -> Result<HashMap<String, PreviousResult>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.*, c.date AS consultation_date
             FROM questionnaire_results r
             JOIN consultations c ON c.id = r.consultation_id
             JOIN consultations current ON current.id = ?2
             WHERE c.patient_id = ?1
               AND (c.date < current.date OR (c.date = current.date AND c.id < current.id))
             ORDER BY c.date, c.id",
        )?;
        let rows = stmt.query_map(params![patient_id, consultation_id], |row| {
            let date: NaiveDateTime = row.get("consultation_date")?;
            Ok(PreviousResult {
                date: date.date(),
                result: from_row(row)?,
            })
        })?;
        // Du plus ancien au plus récent : chaque passation remplace la
        // précédente, il reste la dernière.
        let mut latest = HashMap::new();
        for previous in rows {
            let previous = previous?;
            latest.insert(previous.result.questionnaire.clone(), previous);
        }
        Ok(latest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::consultation::Consultation;
    use crate::model::questionnaire::{by_code, scoring};
    use crate::model::{Patient, questionnaire};
    use chrono::NaiveDate;

    fn base() -> (Db, i64) {
        let db = Db::open_in_memory().unwrap();
        let p = Patient::new(
            "Martin",
            "Léa",
            NaiveDate::from_ymd_opt(1992, 3, 12).unwrap(),
        );
        let id = db.insert_patient(&p).unwrap();
        (db, id)
    }

    fn consultation(db: &Db, patient_id: i64, day: u32) -> i64 {
        let mut c = Consultation::new(patient_id);
        c.date = NaiveDate::from_ymd_opt(2026, 11, day)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap();
        db.insert_consultation(&c).unwrap()
    }

    fn result(consultation_id: i64, code: &str, scores: Vec<i32>) -> QuestionnaireResult {
        let q = by_code(code).unwrap();
        QuestionnaireResult::new(
            consultation_id,
            q,
            questionnaire::Mode::Score,
            None,
            scoring::outcome(q, scores),
            NaiveDate::from_ymd_opt(2026, 11, 1)
                .unwrap()
                .and_hms_opt(10, 5, 0)
                .unwrap(),
        )
    }

    #[test]
    fn enregistrer_puis_refaire() {
        let (db, patient) = base();
        let c = consultation(&db, patient, 2);
        let first = db
            .save_questionnaire_result(&result(c, "tsk", vec![44]))
            .unwrap();
        db.save_questionnaire_result(&result(c, "startback", vec![5, 3]))
            .unwrap();
        // Refaire le TSK : la même ligne est mise à jour.
        let mut again = result(c, "tsk", vec![38]);
        again.mode = Mode::Patient;
        again.answers = Some(vec![3; 17]);
        assert_eq!(db.save_questionnaire_result(&again).unwrap(), first);

        let stored = db.questionnaire_results_of(c).unwrap();
        let codes: Vec<&str> = stored.iter().map(|r| r.questionnaire.as_str()).collect();
        assert_eq!(codes, ["startback", "tsk"], "ordre du catalogue");
        again.id = Some(first);
        assert_eq!(stored[1], again);
        assert_eq!(stored[0].scores, [5, 3]);
        assert_eq!(stored[0].answers, None);
    }

    #[test]
    fn passation_precedente() {
        let (db, patient) = base();
        let other = db
            .insert_patient(&Patient::new(
                "Durand",
                "Paul",
                NaiveDate::from_ymd_opt(1980, 1, 1).unwrap(),
            ))
            .unwrap();
        let old = consultation(&db, patient, 2);
        let middle = consultation(&db, patient, 10);
        let current = consultation(&db, patient, 20);
        let later = consultation(&db, patient, 25);
        let elsewhere = consultation(&db, other, 15);
        db.save_questionnaire_result(&result(old, "tsk", vec![50]))
            .unwrap();
        db.save_questionnaire_result(&result(middle, "tsk", vec![44]))
            .unwrap();
        db.save_questionnaire_result(&result(current, "tsk", vec![40]))
            .unwrap();
        db.save_questionnaire_result(&result(later, "tsk", vec![30]))
            .unwrap();
        db.save_questionnaire_result(&result(elsewhere, "dn4", vec![6]))
            .unwrap();

        let previous = db.previous_questionnaire_results(patient, current).unwrap();
        assert_eq!(
            previous.len(),
            1,
            "ni l'autre patient, ni la séance courante"
        );
        let tsk = &previous["tsk"];
        assert_eq!(tsk.result.scores, [44], "la plus récente avant la séance");
        assert_eq!(tsk.date, NaiveDate::from_ymd_opt(2026, 11, 10).unwrap());
        assert!(
            db.previous_questionnaire_results(patient, old)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn supprimer_la_consultation_emporte_ses_resultats() {
        let (db, patient) = base();
        let c = consultation(&db, patient, 2);
        db.save_questionnaire_result(&result(c, "dn4", vec![5]))
            .unwrap();
        db.delete_consultation(c).unwrap();
        assert!(db.questionnaire_results_of(c).unwrap().is_empty());
    }
}

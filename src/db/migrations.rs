//! Évolutions successives du schéma de la base.
//!
//! SQLite garde un numéro de version dans `PRAGMA user_version`. Au
//! démarrage, on applique dans l'ordre toutes les migrations dont le numéro
//! est supérieur à cette version, puis on la met à jour.
//!
//! Règle d'or : **ne jamais modifier une migration déjà livrée**. Pour
//! changer le schéma, on ajoute une nouvelle entrée à la fin de la liste.

use rusqlite::Connection;

use super::Result;

pub(super) const MIGRATIONS: &[&str] = &[
    // 1 — Patients et médecins traitants.
    "
    CREATE TABLE doctors (
        id          INTEGER PRIMARY KEY,
        family_name TEXT NOT NULL,
        first_name  TEXT NOT NULL DEFAULT '',
        phone       TEXT NOT NULL DEFAULT '',
        city        TEXT NOT NULL DEFAULT ''
    );

    CREATE TABLE patients (
        id                 INTEGER PRIMARY KEY,
        family_name        TEXT NOT NULL,
        birth_name         TEXT NOT NULL DEFAULT '',
        first_name         TEXT NOT NULL DEFAULT '',
        birth_date         TEXT NOT NULL,             -- AAAA-MM-JJ
        sex                TEXT CHECK (sex IN ('F', 'M')),
        laterality         TEXT CHECK (laterality IN ('L', 'R')),

        mobile_phone       TEXT NOT NULL DEFAULT '',
        phone              TEXT NOT NULL DEFAULT '',
        email              TEXT NOT NULL DEFAULT '',
        address_street     TEXT NOT NULL DEFAULT '',
        address_complement TEXT NOT NULL DEFAULT '',
        address_zipcode    TEXT NOT NULL DEFAULT '',
        address_city       TEXT NOT NULL DEFAULT '',

        job                TEXT NOT NULL DEFAULT '',
        hobbies            TEXT NOT NULL DEFAULT '',
        smoker             INTEGER NOT NULL DEFAULT 0,
        doctor_id          INTEGER REFERENCES doctors(id) ON DELETE SET NULL,
        important_info     TEXT NOT NULL DEFAULT '',

        current_treatment  TEXT NOT NULL DEFAULT '',
        surgical_history   TEXT NOT NULL DEFAULT '',
        medical_history    TEXT NOT NULL DEFAULT '',
        family_history     TEXT NOT NULL DEFAULT '',
        trauma_history     TEXT NOT NULL DEFAULT '',
        medical_reports    TEXT NOT NULL DEFAULT '',

        consent_date       TEXT,
        created_at         TEXT NOT NULL,
        updated_at         TEXT
    );

    CREATE INDEX patients_by_name ON patients (family_name COLLATE NOCASE, first_name COLLATE NOCASE);
    ",
    // 2 — Consultations (champs repris de l'« Examination » de LibreOsteo).
    "
    CREATE TABLE consultations (
        id            INTEGER PRIMARY KEY,
        patient_id    INTEGER NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
        date          TEXT NOT NULL,                 -- AAAA-MM-JJ HH:MM:SS
        kind          TEXT NOT NULL CHECK (kind IN ('normal', 'continuation', 'return', 'emergency')),
        status        TEXT NOT NULL CHECK (status IN ('in_progress', 'closed')),
        reason        TEXT NOT NULL DEFAULT '',
        anamnesis     TEXT NOT NULL DEFAULT '',
        general_state TEXT NOT NULL DEFAULT '',
        orl           TEXT NOT NULL DEFAULT '',
        visceral      TEXT NOT NULL DEFAULT '',
        cardio_pulmo  TEXT NOT NULL DEFAULT '',
        uro_gyneco    TEXT NOT NULL DEFAULT '',
        periphery     TEXT NOT NULL DEFAULT '',
        examination   TEXT NOT NULL DEFAULT '',
        diagnosis     TEXT NOT NULL DEFAULT '',
        treatment     TEXT NOT NULL DEFAULT '',
        conclusion    TEXT NOT NULL DEFAULT '',
        updated_at    TEXT
    );

    CREATE INDEX consultations_by_patient ON consultations (patient_id, date DESC);
    ",
    // 3 — Paramètres du cabinet et facturation.
    "
    -- Une seule ligne (id = 1), les paramètres en JSON.
    CREATE TABLE settings (
        id   INTEGER PRIMARY KEY CHECK (id = 1),
        data TEXT NOT NULL
    );

    CREATE TABLE invoices (
        id              INTEGER PRIMARY KEY,
        kind            TEXT NOT NULL CHECK (kind IN ('invoice', 'credit_note')),
        year            INTEGER NOT NULL,
        sequence        INTEGER NOT NULL,
        date            TEXT NOT NULL,
        patient_id      INTEGER NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
        consultation_id INTEGER REFERENCES consultations(id) ON DELETE RESTRICT,
        amount_cents    INTEGER NOT NULL,
        payment_method  TEXT NOT NULL CHECK (payment_method IN ('card', 'cash', 'check', 'transfer')),
        paid_on         TEXT,
        cancels         INTEGER UNIQUE REFERENCES invoices(id),
        snapshot        TEXT NOT NULL,                -- JSON figé à l'émission
        UNIQUE (year, sequence)
    );

    CREATE INDEX invoices_by_patient ON invoices (patient_id);
    CREATE INDEX invoices_by_consultation ON invoices (consultation_id);

    -- Une facture émise est immuable : seuls le règlement (date et moyen de
    -- paiement) peuvent encore changer. Et on ne supprime jamais une facture.
    CREATE TRIGGER invoices_immutable
    BEFORE UPDATE OF kind, year, sequence, date, patient_id, consultation_id,
                     amount_cents, cancels, snapshot ON invoices
    BEGIN
        SELECT RAISE(ABORT, 'une facture émise ne peut pas être modifiée');
    END;

    CREATE TRIGGER invoices_never_deleted
    BEFORE DELETE ON invoices
    BEGIN
        SELECT RAISE(ABORT, 'une facture émise ne peut pas être supprimée');
    END;
    ",
];

/// Version du schéma que cette version du logiciel sait lire.
pub fn current_version() -> i64 {
    MIGRATIONS.len() as i64
}

pub fn run(conn: &mut Connection) -> Result<()> {
    // SQLite ne connaît que des entiers signés : on lit un `i64`, puis on le
    // convertit en `usize` (le type des indices de tableau en Rust).
    let current: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;

    // `skip(current)` saute les migrations déjà appliquées.
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        // Une transaction par migration : soit tout passe, soit rien.
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", index as i64 + 1)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_idempotentes() {
        let mut conn = Connection::open_in_memory().unwrap();
        run(&mut conn).unwrap();
        // Une seconde exécution ne doit rien refaire (ni échouer).
        run(&mut conn).unwrap();
        let version: i64 = conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version as usize, MIGRATIONS.len());
    }
}

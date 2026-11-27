//! Requêtes sur la table `patients`.

use chrono::Local;
use rusqlite::{Connection, Row, named_params};

use super::{Db, Result};
use crate::model::patient::{Laterality, Patient, Sex};

/// Colonnes lues, dans l'ordre attendu par `from_row`.
const COLUMNS: &str = "id, family_name, birth_name, first_name, birth_date, sex, laterality,
    mobile_phone, phone, email, address_street, address_complement, address_zipcode,
    address_city, job, hobbies, smoker, important_info, current_treatment,
    surgical_history, medical_history, family_history, trauma_history, medical_reports,
    consent_date, created_at";

/// Transforme une ligne SQL en `Patient`.
fn from_row(row: &Row) -> rusqlite::Result<Patient> {
    // `row.get::<_, Option<String>>` lit une colonne qui peut être NULL.
    let sex: Option<String> = row.get("sex")?;
    let laterality: Option<String> = row.get("laterality")?;

    Ok(Patient {
        id: Some(row.get("id")?),
        family_name: row.get("family_name")?,
        birth_name: row.get("birth_name")?,
        first_name: row.get("first_name")?,
        birth_date: row.get("birth_date")?,
        sex: sex.as_deref().and_then(Sex::from_code),
        laterality: laterality.as_deref().and_then(Laterality::from_code),
        mobile_phone: row.get("mobile_phone")?,
        phone: row.get("phone")?,
        email: row.get("email")?,
        address_street: row.get("address_street")?,
        address_complement: row.get("address_complement")?,
        address_zipcode: row.get("address_zipcode")?,
        address_city: row.get("address_city")?,
        job: row.get("job")?,
        hobbies: row.get("hobbies")?,
        smoker: row.get("smoker")?,
        important_info: row.get("important_info")?,
        current_treatment: row.get("current_treatment")?,
        surgical_history: row.get("surgical_history")?,
        medical_history: row.get("medical_history")?,
        family_history: row.get("family_history")?,
        trauma_history: row.get("trauma_history")?,
        medical_reports: row.get("medical_reports")?,
        consent_date: row.get("consent_date")?,
        created_at: row.get("created_at")?,
    })
}

impl Db {
    /// Tous les patients, triés par nom puis prénom.
    pub fn patients(&self) -> Result<Vec<Patient>> {
        let sql = format!(
            "SELECT {COLUMNS} FROM patients
             ORDER BY family_name COLLATE NOCASE, first_name COLLATE NOCASE"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        // `query_map` renvoie un itérateur de `Result<Patient>` ;
        // `collect` le transforme en `Result<Vec<Patient>>` : la première
        // erreur rencontrée interrompt tout.
        stmt.query_map([], from_row)?.collect()
    }

    /// Enregistre un nouveau patient et renvoie son identifiant.
    pub fn insert_patient(&self, p: &Patient) -> Result<i64> {
        insert(&self.conn, p)
    }

    /// Met à jour un patient existant (identifié par `p.id`).
    pub fn update_patient(&self, p: &Patient) -> Result<()> {
        let id = p.id.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        self.conn.execute(
            "UPDATE patients SET
                family_name = :family_name, birth_name = :birth_name,
                first_name = :first_name, birth_date = :birth_date, sex = :sex,
                laterality = :laterality, mobile_phone = :mobile_phone, phone = :phone,
                email = :email, address_street = :address_street,
                address_complement = :address_complement, address_zipcode = :address_zipcode,
                address_city = :address_city, job = :job, hobbies = :hobbies,
                smoker = :smoker, important_info = :important_info,
                current_treatment = :current_treatment, surgical_history = :surgical_history,
                medical_history = :medical_history, family_history = :family_history,
                trauma_history = :trauma_history, medical_reports = :medical_reports,
                consent_date = :consent_date, updated_at = :updated_at
             WHERE id = :id",
            named_params! {
                ":id": id,
                ":family_name": p.family_name,
                ":birth_name": p.birth_name,
                ":first_name": p.first_name,
                ":birth_date": p.birth_date,
                ":sex": p.sex.map(Sex::code),
                ":laterality": p.laterality.map(Laterality::code),
                ":mobile_phone": p.mobile_phone,
                ":phone": p.phone,
                ":email": p.email,
                ":address_street": p.address_street,
                ":address_complement": p.address_complement,
                ":address_zipcode": p.address_zipcode,
                ":address_city": p.address_city,
                ":job": p.job,
                ":hobbies": p.hobbies,
                ":smoker": p.smoker,
                ":important_info": p.important_info,
                ":current_treatment": p.current_treatment,
                ":surgical_history": p.surgical_history,
                ":medical_history": p.medical_history,
                ":family_history": p.family_history,
                ":trauma_history": p.trauma_history,
                ":medical_reports": p.medical_reports,
                ":consent_date": p.consent_date,
                ":updated_at": Local::now().naive_local(),
            },
        )?;
        Ok(())
    }

    /// Ajoute les patients de démonstration (en une seule transaction).
    pub fn insert_demo_patients(&mut self) -> Result<()> {
        let tx = self.conn.transaction()?;
        for p in crate::model::patient::demo_patients() {
            insert(&tx, &p)?;
        }
        tx.commit()
    }
}

/// Insère un patient. Prend une `&Connection` plutôt que `&Db` pour
/// fonctionner aussi dans une transaction (une `Transaction` se comporte
/// comme une `Connection` grâce au trait `Deref`).
pub(super) fn insert(conn: &Connection, p: &Patient) -> Result<i64> {
    conn.execute(
        "INSERT INTO patients (family_name, birth_name, first_name, birth_date, sex,
            laterality, mobile_phone, phone, email, address_street, address_complement,
            address_zipcode, address_city, job, hobbies, smoker, important_info,
            current_treatment, surgical_history, medical_history, family_history,
            trauma_history, medical_reports, consent_date, created_at)
         VALUES (:family_name, :birth_name, :first_name, :birth_date, :sex,
            :laterality, :mobile_phone, :phone, :email, :address_street, :address_complement,
            :address_zipcode, :address_city, :job, :hobbies, :smoker, :important_info,
            :current_treatment, :surgical_history, :medical_history, :family_history,
            :trauma_history, :medical_reports, :consent_date, :created_at)",
        named_params! {
            ":family_name": p.family_name,
            ":birth_name": p.birth_name,
            ":first_name": p.first_name,
            ":birth_date": p.birth_date,
            ":sex": p.sex.map(Sex::code),
            ":laterality": p.laterality.map(Laterality::code),
            ":mobile_phone": p.mobile_phone,
            ":phone": p.phone,
            ":email": p.email,
            ":address_street": p.address_street,
            ":address_complement": p.address_complement,
            ":address_zipcode": p.address_zipcode,
            ":address_city": p.address_city,
            ":job": p.job,
            ":hobbies": p.hobbies,
            ":smoker": p.smoker,
            ":important_info": p.important_info,
            ":current_treatment": p.current_treatment,
            ":surgical_history": p.surgical_history,
            ":medical_history": p.medical_history,
            ":family_history": p.family_history,
            ":trauma_history": p.trauma_history,
            ":medical_reports": p.medical_reports,
            ":consent_date": p.consent_date,
            ":created_at": p.created_at,
        },
    )?;
    Ok(conn.last_insert_rowid())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn insertion_lecture_modification() {
        let db = Db::open_in_memory().unwrap();
        let mut p = Patient::new(
            "Martin",
            "Léa",
            NaiveDate::from_ymd_opt(1992, 3, 12).unwrap(),
        );
        p.sex = Some(Sex::Female);

        let id = db.insert_patient(&p).unwrap();
        let lus = db.patients().unwrap();
        assert_eq!(lus.len(), 1);
        assert_eq!(lus[0].id, Some(id));
        assert_eq!(lus[0].sex, Some(Sex::Female));

        let mut modifie = lus[0].clone();
        modifie.address_city = "Lyon".into();
        db.update_patient(&modifie).unwrap();
        assert_eq!(db.patients().unwrap()[0].address_city, "Lyon");
    }

    #[test]
    fn tri_par_nom_sans_casse() {
        let mut db = Db::open_in_memory().unwrap();
        db.insert_demo_patients().unwrap();
        let noms: Vec<String> = db
            .patients()
            .unwrap()
            .into_iter()
            .map(|p| p.family_name)
            .collect();
        let mut tries = noms.clone();
        tries.sort_by_key(|n| n.to_lowercase());
        assert_eq!(noms, tries);
    }
}

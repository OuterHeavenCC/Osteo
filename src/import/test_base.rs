//! Une base LibreOsteo fabriquée pour les tests.
//!
//! On ne dépend pas d'une vraie base (données de santé !) : chaque test crée
//! la sienne, avec les tables et colonnes que lit `libreosteo.rs` (voir
//! specs/002-libreosteo-import/contracts/libreosteo-source.md), dans un
//! dossier `data` temporaire, comme celui de LibreOsteo.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, ToSql, params};

/// Le schéma, repris des modèles Django de LibreOsteo (colonnes utiles).
const SCHEMA: &str = "
CREATE TABLE auth_user (
    id INTEGER PRIMARY KEY, username TEXT NOT NULL, first_name TEXT NOT NULL,
    last_name TEXT NOT NULL, password TEXT NOT NULL DEFAULT 'pbkdf2_sha256$x', is_active INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE libreosteoweb_therapeutsettings (
    id INTEGER PRIMARY KEY, user_id INTEGER, quality TEXT NOT NULL DEFAULT '',
    professional_id TEXT NOT NULL DEFAULT '', office_identifier TEXT, invoice_footer TEXT
);
CREATE TABLE libreosteoweb_officesettings (
    id INTEGER PRIMARY KEY, office_name TEXT NOT NULL, office_address_street TEXT NOT NULL DEFAULT '',
    office_address_complement TEXT NOT NULL DEFAULT '', office_address_zipcode TEXT NOT NULL DEFAULT '',
    office_address_city TEXT NOT NULL DEFAULT '', office_phone TEXT NOT NULL DEFAULT '',
    office_identifier TEXT NOT NULL DEFAULT '', office_identifier_label TEXT NOT NULL DEFAULT 'Siret',
    professional_id_label TEXT NOT NULL DEFAULT 'N° ADELI', amount REAL,
    currency TEXT NOT NULL DEFAULT 'EUR', invoice_content TEXT NOT NULL DEFAULT '',
    invoice_footer TEXT NOT NULL DEFAULT '', invoice_office_header TEXT NOT NULL DEFAULT '',
    invoice_start_sequence TEXT NOT NULL DEFAULT '', invoice_prefix_sequence TEXT
);
CREATE TABLE libreosteoweb_regulardoctor (
    id INTEGER PRIMARY KEY, family_name TEXT NOT NULL, first_name TEXT NOT NULL,
    phone TEXT, city TEXT NOT NULL DEFAULT ''
);
CREATE TABLE libreosteoweb_patient (
    id INTEGER PRIMARY KEY, family_name TEXT NOT NULL, original_name TEXT NOT NULL DEFAULT '',
    first_name TEXT NOT NULL DEFAULT '', birth_date TEXT NOT NULL, consent TEXT,
    address_street TEXT NOT NULL DEFAULT '', address_complement TEXT NOT NULL DEFAULT '',
    address_zipcode TEXT NOT NULL DEFAULT '', address_city TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '', phone TEXT NOT NULL DEFAULT '', mobile_phone TEXT NOT NULL DEFAULT '',
    job TEXT NOT NULL DEFAULT '', hobbies TEXT NOT NULL DEFAULT '', doctor_id INTEGER,
    smoker INTEGER NOT NULL DEFAULT 0, laterality TEXT, important_info TEXT NOT NULL DEFAULT '',
    current_treatment TEXT NOT NULL DEFAULT '', surgical_history TEXT NOT NULL DEFAULT '',
    medical_history TEXT NOT NULL DEFAULT '', family_history TEXT NOT NULL DEFAULT '',
    trauma_history TEXT NOT NULL DEFAULT '', medical_reports TEXT NOT NULL DEFAULT '',
    creation_date TEXT, sex TEXT
);
CREATE TABLE libreosteoweb_children (
    id INTEGER PRIMARY KEY, family_name TEXT NOT NULL DEFAULT '', first_name TEXT NOT NULL,
    birthday_date TEXT NOT NULL, parent_id INTEGER NOT NULL
);
CREATE TABLE libreosteoweb_examination (
    id INTEGER PRIMARY KEY, reason TEXT NOT NULL DEFAULT '', reason_description TEXT NOT NULL DEFAULT '',
    orl TEXT NOT NULL DEFAULT '', visceral TEXT NOT NULL DEFAULT '', pulmo TEXT NOT NULL DEFAULT '',
    uro_gyneco TEXT NOT NULL DEFAULT '', periphery TEXT NOT NULL DEFAULT '',
    general_state TEXT NOT NULL DEFAULT '', medical_examination TEXT NOT NULL DEFAULT '',
    diagnosis TEXT NOT NULL DEFAULT '', treatments TEXT NOT NULL DEFAULT '', conclusion TEXT NOT NULL DEFAULT '',
    date TEXT NOT NULL, status INTEGER NOT NULL, status_reason TEXT, type INTEGER NOT NULL,
    patient_id INTEGER NOT NULL, therapeut_id INTEGER, office_id INTEGER
);
CREATE TABLE libreosteoweb_examinationcomment (
    id INTEGER PRIMARY KEY, user_id INTEGER, comment TEXT NOT NULL, date TEXT, examination_id INTEGER NOT NULL
);
CREATE TABLE libreosteoweb_examination_invoices (
    id INTEGER PRIMARY KEY, examination_id INTEGER NOT NULL, invoice_id INTEGER NOT NULL
);
CREATE TABLE libreosteoweb_invoice (
    id INTEGER PRIMARY KEY, date TEXT NOT NULL, amount REAL NOT NULL, currency TEXT NOT NULL DEFAULT 'EUR',
    paiment_mode TEXT NOT NULL, header TEXT NOT NULL DEFAULT '', therapeut_name TEXT NOT NULL,
    therapeut_first_name TEXT NOT NULL, quality TEXT NOT NULL DEFAULT '', professional_id TEXT NOT NULL,
    professional_id_label TEXT NOT NULL DEFAULT 'N° ADELI', location TEXT NOT NULL DEFAULT '',
    number TEXT NOT NULL, patient_family_name TEXT NOT NULL, patient_original_name TEXT NOT NULL DEFAULT '',
    patient_first_name TEXT NOT NULL DEFAULT '', patient_address_street TEXT NOT NULL DEFAULT '',
    patient_address_complement TEXT NOT NULL DEFAULT '', patient_address_zipcode TEXT NOT NULL DEFAULT '',
    patient_address_city TEXT NOT NULL DEFAULT '', content_invoice TEXT NOT NULL DEFAULT '',
    footer TEXT NOT NULL DEFAULT '', office_identifier TEXT NOT NULL DEFAULT '',
    office_identifier_label TEXT NOT NULL DEFAULT 'Siret', office_address_street TEXT NOT NULL DEFAULT '',
    office_address_complement TEXT NOT NULL DEFAULT '', office_address_zipcode TEXT NOT NULL DEFAULT '',
    office_address_city TEXT NOT NULL DEFAULT '', office_phone TEXT NOT NULL DEFAULT '',
    status INTEGER NOT NULL DEFAULT 0, therapeut_id INTEGER NOT NULL DEFAULT 0, canceled_by_id INTEGER,
    replace TEXT, type TEXT NOT NULL DEFAULT 'invoice', officesettings_id INTEGER NOT NULL DEFAULT 1,
    check_sum BLOB NOT NULL DEFAULT x''
);
CREATE TABLE libreosteoweb_paiment (
    id INTEGER PRIMARY KEY, amount REAL NOT NULL, currency TEXT NOT NULL DEFAULT 'EUR',
    paiment_mode TEXT NOT NULL, date TEXT NOT NULL
);
CREATE TABLE libreosteoweb_paiment_invoice (
    id INTEGER PRIMARY KEY, paiment_id INTEGER NOT NULL, invoice_id INTEGER NOT NULL
);
CREATE TABLE libreosteoweb_document (
    id INTEGER PRIMARY KEY, document_file TEXT NOT NULL, title TEXT NOT NULL, notes TEXT,
    internal_date TEXT NOT NULL, document_date TEXT, user_id INTEGER, mime_type TEXT
);
CREATE TABLE libreosteoweb_patientdocument (
    id INTEGER PRIMARY KEY, patient_id INTEGER NOT NULL, document_id INTEGER NOT NULL,
    attachment_type INTEGER NOT NULL DEFAULT 0
);
";

/// Une facture à créer ; `Default` donne une facture réglée par chèque.
pub struct InvoiceRow<'a> {
    pub number: &'a str,
    /// En UTC, comme dans LibreOsteo.
    pub date: &'a str,
    /// Le montant tel qu'écrit dans la base (un nombre à virgule).
    pub amount: &'a str,
    pub paiment_mode: &'a str,
    pub status: i64,
    pub kind: &'a str,
    pub therapeut_id: i64,
    pub officesettings_id: i64,
    pub patient_family_name: &'a str,
    pub patient_first_name: &'a str,
    pub content_invoice: &'a str,
    pub canceled_by: Option<i64>,
    pub replace: Option<&'a str>,
}

impl Default for InvoiceRow<'_> {
    fn default() -> Self {
        Self {
            number: "10000",
            date: "2026-03-01 09:00:00",
            amount: "55.0",
            paiment_mode: "check",
            status: 2,
            kind: "invoice",
            therapeut_id: 1,
            officesettings_id: 1,
            patient_family_name: "Martin",
            patient_first_name: "Léa",
            content_invoice: "Consultation d'ostéopathie",
            canceled_by: None,
            replace: None,
        }
    }
}

pub struct TestBase {
    dir: PathBuf,
    pub conn: Connection,
}

impl TestBase {
    /// Une base vide (schéma seul) dans `<tmp>/osteo-libreosteo-…/data`.
    pub fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "osteo-libreosteo-{}-{name}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("data");
        std::fs::create_dir_all(dir.join("media/documents")).unwrap();
        let conn = Connection::open(dir.join("db.sqlite3")).unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        Self { dir, conn }
    }

    /// Le dossier `data` à donner à l'import.
    pub fn path(&self) -> &Path {
        &self.dir
    }

    pub fn exec(&self, sql: &str, params: &[&dyn ToSql]) {
        self.conn.execute(sql, params).unwrap();
    }

    fn insert(&self, sql: &str, params: &[&dyn ToSql]) -> i64 {
        self.conn.execute(sql, params).unwrap();
        self.conn.last_insert_rowid()
    }

    /// Un praticien (compte utilisateur) et ses réglages.
    pub fn user(&self, first: &str, last: &str) -> i64 {
        let id = self.insert(
            "INSERT INTO auth_user (username, first_name, last_name) VALUES (?1, ?2, ?3)",
            params![format!("{first}.{last}"), first, last],
        );
        self.insert(
            "INSERT INTO libreosteoweb_therapeutsettings (user_id, quality, professional_id)
             VALUES (?1, 'Ostéopathe D.O.', '123456789')",
            params![id],
        );
        id
    }

    pub fn office(&self, name: &str, city: &str, siret: &str) -> i64 {
        self.insert(
            "INSERT INTO libreosteoweb_officesettings (office_name, office_address_street,
                office_address_zipcode, office_address_city, office_phone, office_identifier, amount,
                invoice_footer, invoice_office_header)
             VALUES (?1, '1 place Bellecour', '69002', ?2, '04 00 00 00 00', ?3, 55.0,
                'TVA non applicable', ?1)",
            params![name, city, siret],
        )
    }

    pub fn doctor(&self, family: &str, first: &str) -> i64 {
        self.insert(
            "INSERT INTO libreosteoweb_regulardoctor (family_name, first_name, phone, city)
             VALUES (?1, ?2, '04 11 11 11 11', 'Lyon')",
            params![family, first],
        )
    }

    pub fn patient(&self, family: &str, first: &str, birth: &str) -> i64 {
        self.insert(
            "INSERT INTO libreosteoweb_patient (family_name, first_name, birth_date, address_city,
                medical_history, creation_date, sex, laterality, smoker)
             VALUES (?1, ?2, ?3, 'Lyon', 'Appendicectomie', '2020-01-15', 'F', 'R', 1)",
            params![family, first, birth],
        )
    }

    pub fn child(&self, parent: i64, first: &str, birthday: &str) -> i64 {
        self.insert(
            "INSERT INTO libreosteoweb_children (first_name, birthday_date, parent_id) VALUES (?1, ?2, ?3)",
            params![first, birthday, parent],
        )
    }

    /// Une consultation clôturée (statut 2), de type normal.
    pub fn examination(
        &self,
        patient: i64,
        therapeut: i64,
        office: i64,
        date: &str,
        reason: &str,
    ) -> i64 {
        self.insert(
            "INSERT INTO libreosteoweb_examination (reason, reason_description, diagnosis, treatments,
                conclusion, date, status, type, patient_id, therapeut_id, office_id)
             VALUES (?1, 'Depuis 3 jours', 'Dysfonction L4', 'HVLA', 'Revoir dans un mois', ?2, 2, 1, ?3, ?4, ?5)",
            params![reason, date, patient, therapeut, office],
        )
    }

    pub fn comment(&self, examination: i64, user: i64, text: &str, date: &str) -> i64 {
        self.insert(
            "INSERT INTO libreosteoweb_examinationcomment (user_id, comment, date, examination_id)
             VALUES (?1, ?2, ?3, ?4)",
            params![user, text, date, examination],
        )
    }

    pub fn invoice(&self, row: &InvoiceRow) -> i64 {
        self.insert(
            "INSERT INTO libreosteoweb_invoice (date, amount, paiment_mode, header, therapeut_name,
                therapeut_first_name, quality, professional_id, location, number, patient_family_name,
                patient_first_name, patient_address_city, content_invoice, footer, office_identifier,
                office_address_street, office_address_zipcode, office_address_city, office_phone,
                status, therapeut_id, canceled_by_id, replace, type, officesettings_id)
             VALUES (?1, CAST(?2 AS REAL), ?3, 'Cabinet Bellecour', 'Dupont', 'Camille', 'Ostéopathe D.O.',
                '123456789', 'Lyon', ?4, ?5, ?6, 'Lyon', ?7, 'TVA non applicable', '12345678900012',
                '1 place Bellecour', '69002', 'Lyon', '04 00 00 00 00', ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                row.date,
                row.amount,
                row.paiment_mode,
                row.number,
                row.patient_family_name,
                row.patient_first_name,
                row.content_invoice,
                row.status,
                row.therapeut_id,
                row.canceled_by,
                row.replace,
                row.kind,
                row.officesettings_id,
            ],
        )
    }

    pub fn link_invoice(&self, examination: i64, invoice: i64) {
        self.exec(
            "INSERT INTO libreosteoweb_examination_invoices (examination_id, invoice_id) VALUES (?1, ?2)",
            params![examination, invoice],
        );
    }

    pub fn paiment(&self, invoice: i64, mode: &str, date: &str) -> i64 {
        let id = self.insert(
            "INSERT INTO libreosteoweb_paiment (amount, paiment_mode, date) VALUES (55.0, ?1, ?2)",
            params![mode, date],
        );
        self.exec(
            "INSERT INTO libreosteoweb_paiment_invoice (paiment_id, invoice_id) VALUES (?1, ?2)",
            params![id, invoice],
        );
        id
    }

    /// Un document joint ; `contents = None` : le fichier n'existe pas.
    pub fn document(
        &self,
        patient: i64,
        user: i64,
        title: &str,
        file: &str,
        contents: Option<&[u8]>,
    ) -> i64 {
        if let Some(bytes) = contents {
            std::fs::write(self.dir.join("media").join(file), bytes).unwrap();
        }
        let id = self.insert(
            "INSERT INTO libreosteoweb_document (document_file, title, notes, internal_date, document_date, user_id)
             VALUES (?1, ?2, 'Notes du document', '2026-02-01 10:00:00', '2026-01-20', ?3)",
            params![file, title, user],
        );
        self.exec(
            "INSERT INTO libreosteoweb_patientdocument (patient_id, document_id) VALUES (?1, ?2)",
            params![patient, id],
        );
        id
    }
}

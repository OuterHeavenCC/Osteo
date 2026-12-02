//! Requêtes sur la table `consultation_templates` (modèles de consultation).
//!
//! Le contenu d'un modèle (mots-clés, textes, drapeaux) est rangé en JSON
//! dans la colonne `body` : il est toujours lu et écrit d'un bloc, et la
//! recherche par mot-clé se fait en mémoire (`model::template::suggestions`).

use chrono::{Local, NaiveDateTime};
use rusqlite::{Connection, Row, params};

use super::{Db, Refusal, Result, refusal};
use crate::model::template::{Template, TemplateBody};
use crate::model::template_examples::examples;
use crate::model::text::fold;

const DATE_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

fn now() -> String {
    Local::now().naive_local().format(DATE_FORMAT).to_string()
}

fn from_row(row: &Row) -> rusqlite::Result<Template> {
    let body: String = row.get("body")?;
    let updated_at: String = row.get("updated_at")?;
    Ok(Template {
        id: Some(row.get("id")?),
        practitioner_id: row.get("practitioner_id")?,
        name: row.get("name")?,
        active: row.get("active")?,
        is_example: row.get("is_example")?,
        // Un JSON illisible (base modifiée à la main) donne un modèle vide
        // plutôt qu'une erreur qui empêcherait d'ouvrir la page.
        body: serde_json::from_str::<TemplateBody>(&body).unwrap_or_default(),
        updated_at: NaiveDateTime::parse_from_str(&updated_at, DATE_FORMAT).unwrap_or_default(),
    })
}

/// Vérifie le nom d'un modèle et le renvoie sans espaces autour. Refusé s'il
/// est vide, ou si le praticien a déjà un autre modèle de ce nom (aux
/// majuscules et accents près : « Lombalgie » et « lombalgie » se
/// confondraient dans la liste).
fn checked_name(conn: &Connection, t: &Template) -> Result<String> {
    let name = t.name.trim();
    if name.is_empty() {
        return Err(Refusal::TemplateNameEmpty.into());
    }
    let folded = fold(name);
    let mut stmt =
        conn.prepare("SELECT id, name FROM consultation_templates WHERE practitioner_id = ?1")?;
    let others = stmt.query_map([t.practitioner_id], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
    })?;
    for other in others {
        let (id, other_name) = other?;
        if Some(id) != t.id && fold(&other_name) == folded {
            return Err(Refusal::TemplateNameTaken.into());
        }
    }
    Ok(name.to_string())
}

/// Le corps du modèle en JSON.
fn body_json(t: &Template) -> String {
    serde_json::to_string(&t.body).expect("TemplateBody se sérialise toujours")
}

/// Un modèle actif a été relu : il n'est plus « Exemple à relire ».
fn still_example(t: &Template) -> bool {
    t.is_example && !t.active
}

/// Insère un modèle (aussi utilisable dans une transaction).
fn insert(conn: &Connection, t: &Template) -> Result<i64> {
    let name = checked_name(conn, t)?;
    conn.execute(
        "INSERT INTO consultation_templates
             (practitioner_id, name, active, is_example, body, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            t.practitioner_id,
            name,
            t.active,
            still_example(t),
            body_json(t),
            now(),
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Un nom libre pour la copie de `name` : « Lombalgie (copie) », puis
/// « Lombalgie (copie 2) », « Lombalgie (copie 3) »…
fn copy_name(conn: &Connection, practitioner_id: i64, name: &str) -> Result<String> {
    let mut stmt =
        conn.prepare("SELECT name FROM consultation_templates WHERE practitioner_id = ?1")?;
    let taken: Vec<String> = stmt
        .query_map([practitioner_id], |r| r.get::<_, String>(0))?
        .map(|n| n.map(|n| fold(&n)))
        .collect::<Result<_>>()?;
    let candidate = |n: usize| match n {
        1 => format!("{name} (copie)"),
        n => format!("{name} (copie {n})"),
    };
    // `(1..)` : 1, 2, 3… sans fin ; `find` s'arrête au premier nom libre.
    Ok((1..)
        .map(candidate)
        .find(|c| !taken.contains(&fold(c)))
        .expect("il existe toujours un nom libre"))
}

impl Db {
    /// Les modèles d'un praticien, par ordre alphabétique.
    pub fn templates_of(&self, practitioner_id: i64) -> Result<Vec<Template>> {
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM consultation_templates WHERE practitioner_id = ?1")?;
        let mut templates = stmt
            .query_map([practitioner_id], from_row)?
            .collect::<Result<Vec<_>>>()?;
        // Tri en Rust : SQLite ne sait pas ignorer les accents (« Écharpe »
        // irait après « Zona »).
        templates.sort_by_key(|t| fold(&t.name));
        Ok(templates)
    }

    pub fn insert_template(&self, t: &Template) -> Result<i64> {
        insert(&self.conn, t)
    }

    /// Un modèle par son numéro.
    pub fn template(&self, id: i64) -> Result<Template> {
        self.conn.query_row(
            "SELECT * FROM consultation_templates WHERE id = ?1",
            [id],
            from_row,
        )
    }

    /// Enregistre les modifications d'un modèle. Les consultations auxquelles
    /// il a déjà été appliqué ne bougent pas : elles ont leur propre copie.
    pub fn update_template(&self, t: &Template) -> Result<()> {
        let id = t.id.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let name = checked_name(&self.conn, t)?;
        self.conn.execute(
            "UPDATE consultation_templates
             SET name = ?1, active = ?2, is_example = ?3, body = ?4, updated_at = ?5
             WHERE id = ?6",
            params![name, t.active, still_example(t), body_json(t), now(), id],
        )?;
        Ok(())
    }

    pub fn delete_template(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM consultation_templates WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Fournit les modèles d'exemple à un praticien qui ne les a jamais
    /// reçus, et renvoie le nombre de modèles créés. Le praticien retient
    /// les avoir reçus : un exemple supprimé n'est jamais recréé. Si l'un de
    /// ses modèles porte déjà le nom d'un exemple, l'exemple est nommé
    /// « <nom> (exemple) ».
    pub fn seed_example_templates(&mut self, practitioner_id: i64) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let seeded: bool = tx.query_row(
            "SELECT templates_seeded FROM practitioners WHERE id = ?1",
            [practitioner_id],
            |r| r.get(0),
        )?;
        if seeded {
            return Ok(0);
        }
        let mut count = 0;
        for example in examples() {
            let mut t = example.template(practitioner_id);
            match insert(&tx, &t) {
                Ok(_) => {}
                Err(e) if refusal(&e) == Some(Refusal::TemplateNameTaken) => {
                    t.name = format!("{} (exemple)", example.name);
                    insert(&tx, &t)?;
                }
                Err(e) => return Err(e),
            }
            count += 1;
        }
        tx.execute(
            "UPDATE practitioners SET templates_seeded = 1 WHERE id = ?1",
            [practitioner_id],
        )?;
        tx.commit()?;
        Ok(count)
    }

    /// Copie un modèle, en brouillon, sous le nom « <nom> (copie) ».
    pub fn duplicate_template(&self, id: i64) -> Result<i64> {
        let mut copy = self.template(id)?;
        copy.name = copy_name(&self.conn, copy.practitioner_id, &copy.name)?;
        copy.id = None;
        copy.active = false;
        insert(&self.conn, &copy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::refusal;
    use crate::model::template::{Level, RedFlag};

    /// Une base avec deux praticiens (1 et 2).
    pub(super) fn base() -> Db {
        let db = Db::open_in_memory().unwrap();
        db.conn
            .execute_batch(
                "INSERT INTO practitioners (id, family_name, profile, created_at)
                     VALUES (1, 'Dupont', '{}', ''), (2, 'Durand', '{}', '');",
            )
            .unwrap();
        db
    }

    pub(super) fn lombalgie(practitioner_id: i64) -> Template {
        let mut t = Template::new(practitioner_id, "Lombalgie");
        t.active = true;
        t.body.add_keyword("lumbago").unwrap();
        t.body
            .flags
            .push(RedFlag::new("Queue de cheval", Level::Urgent));
        t
    }

    #[test]
    fn insertion_et_lecture() {
        let db = base();
        let mut t = lombalgie(1);
        t.name = "  Lombalgie ".into();
        let id = db.insert_template(&t).unwrap();
        db.insert_template(&Template::new(1, "Écharpe")).unwrap();
        db.insert_template(&Template::new(1, "Cervicalgie"))
            .unwrap();

        let all = db.templates_of(1).unwrap();
        let names: Vec<&str> = all.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Cervicalgie", "Écharpe", "Lombalgie"]);
        let stored = &all[2];
        assert_eq!(stored.id, Some(id));
        assert_eq!(stored.name, "Lombalgie", "espaces retirés");
        assert!(stored.active);
        assert_eq!(stored.body, lombalgie(1).body);
    }

    #[test]
    fn chaque_praticien_ses_modeles() {
        let db = base();
        db.insert_template(&lombalgie(1)).unwrap();
        // Le même nom est permis chez un autre praticien.
        db.insert_template(&lombalgie(2)).unwrap();
        db.insert_template(&Template::new(2, "Dorsalgie")).unwrap();
        assert_eq!(db.templates_of(1).unwrap().len(), 1);
        assert_eq!(db.templates_of(2).unwrap().len(), 2);
    }

    #[test]
    fn modifier_un_modele() {
        let db = base();
        let id = db.insert_template(&lombalgie(1)).unwrap();
        let other = db.insert_template(&Template::new(1, "Dorsalgie")).unwrap();
        let mut t = db.template(id).unwrap();
        t.name = "Lombalgie commune".into();
        t.body.add_keyword("tour de rein").unwrap();
        db.update_template(&t).unwrap();
        let stored = db.template(id).unwrap();
        assert_eq!(stored.name, "Lombalgie commune");
        assert_eq!(stored.body.keywords, ["lumbago", "tour de rein"]);

        // Garder son propre nom est permis ; prendre celui d'un autre, non.
        db.update_template(&stored).unwrap();
        let mut dorsalgie = db.template(other).unwrap();
        dorsalgie.name = "lombalgie COMMUNE".into();
        let err = db.update_template(&dorsalgie).unwrap_err();
        assert_eq!(refusal(&err), Some(Refusal::TemplateNameTaken));
        dorsalgie.name = String::new();
        let err = db.update_template(&dorsalgie).unwrap_err();
        assert_eq!(refusal(&err), Some(Refusal::TemplateNameEmpty));
    }

    #[test]
    fn activer_un_exemple_retire_la_mention() {
        let db = base();
        let mut t = Template::new(1, "Cervicalgie");
        t.is_example = true;
        let id = db.insert_template(&t).unwrap();
        assert!(db.template(id).unwrap().is_example);
        let mut t = db.template(id).unwrap();
        t.active = true;
        db.update_template(&t).unwrap();
        let t = db.template(id).unwrap();
        assert!(t.active && !t.is_example);
        // Repasser en brouillon ne la fait pas revenir.
        let mut t = t;
        t.active = false;
        db.update_template(&t).unwrap();
        assert!(!db.template(id).unwrap().is_example);
    }

    #[test]
    fn dupliquer_en_brouillon() {
        let db = base();
        let id = db.insert_template(&lombalgie(1)).unwrap();
        let first = db.duplicate_template(id).unwrap();
        let second = db.duplicate_template(id).unwrap();
        let (a, b) = (db.template(first).unwrap(), db.template(second).unwrap());
        assert_eq!(a.name, "Lombalgie (copie)");
        assert_eq!(b.name, "Lombalgie (copie 2)");
        assert!(!a.active, "une copie est un brouillon");
        assert_eq!(a.body, lombalgie(1).body);
    }

    #[test]
    fn supprimer_ne_touche_pas_les_consultations() {
        use crate::model::Patient;
        use crate::model::consultation::{Consultation, TextField};
        use crate::model::template::apply;
        use chrono::NaiveDate;

        let db = base();
        let mut t = lombalgie(1);
        t.body.set_text(TextField::Anamnesis, "Début : …".into());
        let id = db.insert_template(&t).unwrap();
        let t = db.template(id).unwrap();

        let patient = db
            .insert_patient(&Patient::new(
                "Martin",
                "Léa",
                NaiveDate::from_ymd_opt(1992, 3, 12).unwrap(),
            ))
            .unwrap();
        let mut c = Consultation::new(patient);
        let (applied, _) = apply(&t, &c);
        c.set_text(TextField::Anamnesis, "Début : …".into());
        c.template = Some(applied);
        db.insert_consultation(&c).unwrap();
        let before = db.consultations_of(patient).unwrap();

        let mut changed = t.clone();
        changed.body.flags.clear();
        changed.name = "Autre".into();
        db.update_template(&changed).unwrap();
        db.delete_template(id).unwrap();

        assert!(db.templates_of(1).unwrap().is_empty());
        assert_eq!(db.consultations_of(patient).unwrap(), before);
    }

    #[test]
    fn exemples_fournis_une_seule_fois() {
        let mut db = base();
        assert_eq!(db.seed_example_templates(1).unwrap(), 2);
        let all = db.templates_of(1).unwrap();
        let names: Vec<&str> = all.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Cervicalgie", "Lombalgie"]);
        assert!(all.iter().all(|t| t.is_example && !t.active));

        assert_eq!(db.seed_example_templates(1).unwrap(), 0, "déjà reçus");
        for t in &all {
            db.delete_template(t.id.unwrap()).unwrap();
        }
        assert_eq!(db.seed_example_templates(1).unwrap(), 0);
        assert!(db.templates_of(1).unwrap().is_empty(), "jamais recréés");

        // L'autre praticien reçoit les siens.
        assert_eq!(db.seed_example_templates(2).unwrap(), 2);
        assert_eq!(db.templates_of(2).unwrap().len(), 2);
    }

    #[test]
    fn exemple_au_nom_deja_pris() {
        let mut db = base();
        db.insert_template(&lombalgie(1)).unwrap();
        assert_eq!(db.seed_example_templates(1).unwrap(), 2);
        let names: Vec<String> = db
            .templates_of(1)
            .unwrap()
            .into_iter()
            .map(|t| t.name)
            .collect();
        assert_eq!(names, ["Cervicalgie", "Lombalgie", "Lombalgie (exemple)"]);
    }

    #[test]
    fn nom_vide_ou_deja_pris() {
        let db = base();
        db.insert_template(&lombalgie(1)).unwrap();
        let err = db.insert_template(&Template::new(1, " ")).unwrap_err();
        assert_eq!(refusal(&err), Some(Refusal::TemplateNameEmpty));
        let err = db
            .insert_template(&Template::new(1, "LOMBALGIE"))
            .unwrap_err();
        assert_eq!(refusal(&err), Some(Refusal::TemplateNameTaken));
        assert_eq!(db.templates_of(1).unwrap().len(), 1);
    }
}

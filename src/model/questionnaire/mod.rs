//! Les questionnaires validés (STarT Back, DN4, TSK…) : catalogue fixe,
//! calcul des scores, interprétation et recommandations.
//!
//! Tout est pur : ni base, ni interface. Le découpage :
//! - `catalogue.rs` : les 13 questionnaires (textes, seuils, fiches) ;
//! - `scoring.rs` : du jeu de réponses au score et à son interprétation ;
//! - `recommend.rs` : quels questionnaires proposer, et pourquoi.
//!
//! Les tests cliniques de l'examen (Lasègue, Slump…) pourront s'ajouter plus
//! tard comme une nouvelle famille, avec leurs propres codes.

pub mod catalogue;
pub mod recommend;
pub mod scoring;

use chrono::NaiveDateTime;

pub use catalogue::{by_code, catalogue};
pub use scoring::{Outcome, results_log_line, score_items, score_quick};

/// La famille d'un questionnaire (filtre de l'onglet « Tous »).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Pronostic,
    Psychosocial,
    Douleur,
    Incapacite,
}

impl Category {
    pub const ALL: [Category; 4] = [
        Category::Pronostic,
        Category::Psychosocial,
        Category::Douleur,
        Category::Incapacite,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Pronostic => "Pronostic",
            Category::Psychosocial => "Psychosocial",
            Category::Douleur => "Douleur",
            Category::Incapacite => "Incapacité",
        }
    }
}

/// Une question, avec ses réponses possibles et leur valeur.
#[derive(Debug)]
pub struct Item {
    pub text: &'static str,
    pub options: &'static [(&'static str, i32)],
    /// Item inversé dans le calcul (TSK : 5 − valeur).
    pub reversed: bool,
    /// Titre de section affiché avant cet item (DN4).
    pub section: Option<&'static str>,
}

/// Un total saisi directement (mode « score seul »).
#[derive(Debug)]
pub struct QuickField {
    pub label: &'static str,
    /// Abréviation pour le résumé (« AP », « T », « A », « D ») ; vide
    /// s'il n'y a qu'un total.
    pub short: &'static str,
    pub min: i32,
    pub max: i32,
}

impl QuickField {
    /// Ramène une valeur dans les bornes du questionnaire.
    pub fn clamp(&self, value: i32) -> i32 {
        value.clamp(self.min, self.max)
    }
}

/// La règle de calcul et d'interprétation (voir `scoring.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scoring {
    StartBack,
    Dn4,
    Tsk,
    Orebro,
    Fabq,
    Pcs,
    Hads,
    Csi,
    Eifel,
    Oswestry,
    Ndi,
    QuickDash,
    Hit6,
}

/// Un questionnaire du catalogue.
#[derive(Debug)]
pub struct Questionnaire {
    /// Code stable, enregistré avec les résultats (`"tsk"`).
    pub code: &'static str,
    pub name: &'static str,
    /// Nom complet, vide s'il n'apporte rien.
    pub full_name: &'static str,
    pub category: Category,
    /// Ce qu'il mesure.
    pub measures: &'static str,
    /// « 17 items · 5 min · le patient répond ».
    pub meta: &'static str,
    /// Consigne lue au patient (saisie item par item).
    pub instructions: &'static str,
    /// Les items ; vide si seul le score peut être saisi.
    pub items: &'static [Item],
    /// Les totaux du mode « score seul ».
    pub quick_fields: &'static [QuickField],
    pub scoring: Scoring,
    /// La fiche d'interprétation courte.
    pub guide: &'static str,
    pub reference: &'static str,
    /// Mention de licence (outil payant ou soumis à autorisation).
    pub licence: Option<&'static str>,
}

impl Questionnaire {
    /// Peut-on le faire passer item par item ?
    pub fn has_items(&self) -> bool {
        !self.items.is_empty()
    }

    /// « TSK · Échelle de kinésiophobie de Tampa ».
    pub fn title(&self) -> String {
        if self.full_name.is_empty() {
            self.name.to_string()
        } else {
            format!("{} · {}", self.name, self.full_name)
        }
    }
}

/// Le niveau d'un résultat, qui donne sa couleur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Low,
    Moderate,
    High,
    /// Pas de seuil : à suivre dans le temps.
    Neutral,
}

impl Level {
    pub fn code(self) -> &'static str {
        match self {
            Level::Low => "low",
            Level::Moderate => "moderate",
            Level::High => "high",
            Level::Neutral => "neutral",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "low" => Level::Low,
            "moderate" => Level::Moderate,
            "high" => Level::High,
            _ => Level::Neutral,
        }
    }
}

/// Comment le questionnaire a été rempli.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Item par item, avec le patient.
    Patient,
    /// Seul le total est saisi (rempli sur papier).
    Score,
}

impl Mode {
    pub fn code(self) -> &'static str {
        match self {
            Mode::Patient => "patient",
            Mode::Score => "score",
        }
    }

    pub fn from_code(code: &str) -> Self {
        if code == "patient" {
            Mode::Patient
        } else {
            Mode::Score
        }
    }
}

/// Un résultat enregistré (table `questionnaire_results`).
#[derive(Debug, Clone, PartialEq)]
pub struct QuestionnaireResult {
    pub id: Option<i64>,
    pub consultation_id: i64,
    /// Code du questionnaire.
    pub questionnaire: String,
    pub mode: Mode,
    /// Les réponses, dans l'ordre des items (mode `Patient` seulement).
    pub answers: Option<Vec<i32>>,
    /// Le ou les totaux.
    pub scores: Vec<i32>,
    /// L'interprétation telle qu'affichée à l'enregistrement.
    pub level: Level,
    pub summary: String,
    /// « 44 / 68 ».
    pub label: String,
    pub recorded_at: NaiveDateTime,
}

impl QuestionnaireResult {
    /// Un résultat à partir d'un calcul.
    pub fn new(
        consultation_id: i64,
        questionnaire: &Questionnaire,
        mode: Mode,
        answers: Option<Vec<i32>>,
        outcome: Outcome,
        recorded_at: NaiveDateTime,
    ) -> Self {
        Self {
            id: None,
            consultation_id,
            questionnaire: questionnaire.code.to_string(),
            mode,
            answers,
            scores: outcome.scores,
            level: outcome.level,
            summary: outcome.summary,
            label: outcome.label,
            recorded_at,
        }
    }

    /// Le complément d'information (sous-score du STarT Back), recalculé.
    pub fn detail(&self) -> Option<String> {
        let q = by_code(&self.questionnaire)?;
        scoring::outcome(q, self.scores.clone()).detail
    }
}

/// La passation précédente d'un questionnaire, pour le suivi.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviousResult {
    pub date: chrono::NaiveDate,
    pub result: QuestionnaireResult,
}

//! Quels questionnaires proposer, et pourquoi.
//!
//! Des règles fixes (celles de la maquette) : mots-clés du motif, mots-clés
//! et durée de la douleur dans l'anamnèse, drapeaux cochés, questionnaires du
//! modèle appliqué. Chaque recommandation garde toutes ses raisons, pour que
//! le praticien puisse l'ignorer en connaissance de cause.

use super::catalogue::rank;
use crate::model::flags::{FlagColor, FlagReview};
use crate::model::text::fold;

/// Les mots-clés du motif (repliés : sans accents ni majuscules) et les
/// questionnaires qu'ils déclenchent.
const REASON_RULES: &[(&[&str], &[&str])] = &[
    (
        &[
            "lomb",
            "lumbago",
            "sciatique",
            "mal de dos",
            "tour de rein",
            "cruralgie",
        ],
        &["startback", "eifel"],
    ),
    (
        &["sciatique", "cruralgie", "nevralgie", "radicul"],
        &["dn4"],
    ),
    (&["cervic", "torticolis", "nuque"], &["ndi"]),
    (&["epaule", "coude", "poignet", "main"], &["quickdash"]),
    (
        &["cephal", "migraine", "mal de tete", "maux de tete"],
        &["hit6"],
    ),
];

/// Les mots-clés de l'anamnèse.
const ANAMNESIS_RULES: &[(&[&str], &[&str])] = &[
    (
        &[
            "brulure",
            "fourmill",
            "decharge",
            "engourdi",
            "picote",
            "froid douloureux",
        ],
        &["dn4"],
    ),
    (
        &["peur", "evite", "n'ose plus", "redoute"],
        &["tsk", "fabq"],
    ),
    (
        &["guerira", "jamais", "catastroph", "insupportable"],
        &["pcs"],
    ),
    (
        &["stress", "anxi", "moral", "deprim", "dort mal"],
        &["hads"],
    ),
    (&["arret de travail", "arret maladie"], &["orebro", "fabq"]),
    (&["partout", "diffus", "fatigue chronique"], &["csi"]),
    (
        &["maux de tete", "mal de tete", "cephal", "migraine"],
        &["hit6"],
    ),
];

/// Douleur ancienne (≥ 3 mois) : risque de chronicité.
const LONG_PAIN: &[&str] = &["orebro", "csi"];
const LONG_PAIN_MONTHS: u32 = 3;

/// Un motif plus court est ignoré (« lo » ne veut rien dire encore).
const MIN_REASON_CHARS: usize = 3;

/// Combien de recommandations l'onglet « Recommandés » affiche.
pub const SHOWN: usize = 5;

/// Ce sur quoi reposent les recommandations.
pub struct RecommendInput<'a> {
    pub reason: &'a str,
    pub anamnesis: &'a str,
    pub flags: &'a FlagReview,
    /// Le modèle appliqué : son nom et ses questionnaires.
    pub template: Option<(&'a str, &'a [String])>,
}

/// Une raison de recommander un questionnaire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// Le modèle appliqué le propose.
    Template(String),
    /// Un drapeau coché (sa couleur et son libellé court).
    Flag(FlagColor, &'static str),
    /// Un mot-clé du motif.
    Motif(&'static str),
    /// Un mot-clé de l'anamnèse.
    Anamnesis(&'static str),
    /// La douleur dure depuis longtemps (« 4 mois »).
    Duration(String),
}

impl Reason {
    /// Le poids de la raison dans le classement : le modèle (choix du
    /// praticien) pèse plus qu'un drapeau, qui pèse plus qu'un mot-clé.
    fn weight(&self) -> u32 {
        match self {
            Reason::Template(_) => 3,
            Reason::Flag(..) => 2,
            _ => 1,
        }
    }

    /// Le texte de l'étiquette (le drapeau est précédé de sa pastille).
    pub fn label(&self) -> String {
        match self {
            Reason::Template(name) => format!("modèle {name}"),
            Reason::Flag(_, short) => short.to_string(),
            Reason::Motif(kw) => format!("motif : « {kw} »"),
            Reason::Anamnesis(kw) => format!("anamnèse : « {kw} »"),
            Reason::Duration(d) => format!("anamnèse : douleur depuis {d}"),
        }
    }
}

/// Un questionnaire recommandé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recommendation {
    pub code: &'static str,
    pub reasons: Vec<Reason>,
    pub weight: u32,
}

/// Les recommandations, de la plus forte à la plus faible (à poids égal,
/// dans l'ordre du catalogue).
pub fn recommend(input: &RecommendInput) -> Vec<Recommendation> {
    let mut found: Vec<Recommendation> = Vec::new();
    // Ajoute une raison (sans doublon) au questionnaire `code`.
    let mut add = |code: &str, reason: Reason| {
        let Some(q) = super::by_code(code) else {
            return; // code inconnu (modèle d'une version future) : ignoré
        };
        match found.iter_mut().find(|r| r.code == q.code) {
            Some(r) if !r.reasons.contains(&reason) => r.reasons.push(reason),
            Some(_) => {}
            None => found.push(Recommendation {
                code: q.code,
                reasons: vec![reason],
                weight: 0,
            }),
        }
    };

    if let Some((name, codes)) = input.template {
        for code in codes {
            add(code, Reason::Template(name.to_string()));
        }
    }
    let reason = normalize(input.reason);
    if reason.chars().count() >= MIN_REASON_CHARS {
        for (keywords, codes) in REASON_RULES {
            if let Some(kw) = keywords.iter().find(|k| has_word(&reason, k)) {
                for code in *codes {
                    add(code, Reason::Motif(kw));
                }
            }
        }
    }
    let anamnesis = normalize(input.anamnesis);
    for (keywords, codes) in ANAMNESIS_RULES {
        if let Some(kw) = keywords.iter().find(|k| has_word(&anamnesis, k)) {
            for code in *codes {
                add(code, Reason::Anamnesis(kw));
            }
        }
    }
    if let Some(duration) = long_pain(&anamnesis) {
        for code in LONG_PAIN {
            add(code, Reason::Duration(duration.clone()));
        }
    }
    for sign in input.flags.checked_signs() {
        for code in sign.questionnaires {
            add(code, Reason::Flag(sign.color, sign.short));
        }
    }

    for r in &mut found {
        r.weight = r.reasons.iter().map(Reason::weight).sum();
    }
    // Tri stable : poids décroissant, puis ordre du catalogue.
    found.sort_by_key(|r| (std::cmp::Reverse(r.weight), rank(r.code)));
    found
}

/// Le mot-clé apparaît-il en début de mot ? (« main » ne doit pas être
/// reconnu dans « semaines », ni « lomb » dans un mot qui le contiendrait
/// au milieu ; « lomb » reste reconnu dans « lombaire ».)
fn has_word(text: &str, keyword: &str) -> bool {
    text.match_indices(keyword).any(|(at, _)| {
        text[..at]
            .chars()
            .next_back()
            .is_none_or(|before| !before.is_alphanumeric())
    })
}

/// Texte replié, apostrophe typographique ramenée à l'apostrophe droite.
fn normalize(s: &str) -> String {
    fold(s).replace('’', "'")
}

/// « depuis 4 mois », « depuis 2 ans » : la première durée trouvée, si elle
/// atteint 3 mois (toute durée en années compte).
fn long_pain(anamnesis: &str) -> Option<String> {
    let mut rest = anamnesis;
    while let Some(at) = rest.find("depuis ") {
        rest = &rest[at + "depuis ".len()..];
        let after = rest.trim_start();
        let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            continue;
        }
        let unit = after[digits.len()..].trim_start();
        let n: u32 = digits.parse().ok()?;
        if unit.starts_with("mois") {
            // Comme la maquette : on s'arrête à la première durée trouvée.
            return (n >= LONG_PAIN_MONTHS).then(|| format!("{n} mois"));
        }
        if unit.starts_with("an") {
            let word = if unit.starts_with("ans") { "ans" } else { "an" };
            return Some(format!("{n} {word}"));
        }
        // « depuis 3 semaines » : on cherche une autre durée.
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(
        reason: &str,
        anamnesis: &str,
        flags: &[&str],
        template: Option<(&str, &[String])>,
    ) -> Vec<Recommendation> {
        let mut review = FlagReview::default();
        for code in flags {
            review.toggle(code, true);
        }
        recommend(&RecommendInput {
            reason,
            anamnesis,
            flags: &review,
            template,
        })
    }

    fn codes(recs: &[Recommendation]) -> Vec<&'static str> {
        recs.iter().map(|r| r.code).collect()
    }

    fn labels(recs: &[Recommendation], code: &str) -> Vec<String> {
        recs.iter()
            .find(|r| r.code == code)
            .unwrap()
            .reasons
            .iter()
            .map(Reason::label)
            .collect()
    }

    /// Situation 1 de la maquette : lombalgie, peur de bouger.
    #[test]
    fn maquette_lombalgie_peur_de_bouger() {
        let recs = run(
            "Lombalgie depuis 3 semaines",
            "Douleur lombaire basse apparue en soulevant un meuble. Le patient a peur de se \
             pencher et évite de porter ses enfants. Dort mal depuis.",
            &["jaune.kinesio"],
            None,
        );
        assert_eq!(codes(&recs), ["tsk", "fabq", "startback", "hads", "eifel"]);
        assert_eq!(
            labels(&recs, "tsk"),
            ["anamnèse : « peur »", "peur du mouvement"]
        );
        assert_eq!(labels(&recs, "startback"), ["motif : « lomb »"]);
        assert_eq!(labels(&recs, "hads"), ["anamnèse : « dort mal »"]);
    }

    /// Situation 2 : sciatique, brûlures, arrêt de travail.
    #[test]
    fn maquette_sciatique_arret_de_travail() {
        let recs = run(
            "Sciatique gauche",
            "Douleur fesse et mollet gauche depuis 4 mois, sensation de brûlure et fourmillements \
             sur le dessus du pied. En arrêt de travail depuis 6 semaines, menuisier.",
            &["noir.arret", "bleu.reprise"],
            None,
        );
        assert_eq!(
            codes(&recs),
            ["orebro", "fabq", "dn4", "startback", "csi", "eifel"]
        );
        assert_eq!(
            labels(&recs, "orebro"),
            [
                "anamnèse : « arret de travail »",
                "anamnèse : douleur depuis 4 mois",
                "doute sur la reprise",
                "arrêt de travail"
            ]
        );
        assert_eq!(
            labels(&recs, "dn4"),
            ["motif : « sciatique »", "anamnèse : « brulure »"]
        );
        assert_eq!(recs[0].weight, 6);
    }

    /// Situation 3 : cervicalgie chronique, stress.
    #[test]
    fn maquette_cervicalgie_chronique() {
        let recs = run(
            "Cervicalgie",
            "Douleurs cervicales depuis 2 ans, maux de tête fréquents en fin de journée. Se dit \
             très stressé au travail et pense que ça ne guérira jamais.",
            &["jaune.catastrophisme", "bleu.stress"],
            None,
        );
        assert_eq!(
            codes(&recs),
            ["orebro", "pcs", "hads", "csi", "ndi", "hit6"]
        );
        assert_eq!(labels(&recs, "csi"), ["anamnèse : douleur depuis 2 ans"]);
    }

    /// Situation 4 : consultation vide.
    #[test]
    fn maquette_consultation_vide() {
        assert!(run("", "", &[], None).is_empty());
    }

    #[test]
    fn accents_majuscules_et_motif_court() {
        assert_eq!(codes(&run("CÉPHALÉES", "", &[], None)), ["hit6"]);
        assert!(run("lo", "", &[], None).is_empty());
        // L'apostrophe typographique est reconnue.
        assert_eq!(
            codes(&run("", "Il n’ose plus se pencher", &[], None)),
            ["tsk", "fabq"]
        );
    }

    #[test]
    fn mots_cles_en_debut_de_mot() {
        assert!(has_word("lombalgie depuis 3 semaines", "lomb"));
        assert!(!has_word("lombalgie depuis 3 semaines", "main"));
        assert!(has_word("douleur a la main droite", "main"));
        assert!(has_word("il l'evite", "evite"));
    }

    #[test]
    fn durees() {
        let d = |a: &str| long_pain(&normalize(a));
        assert_eq!(d("depuis 4 mois"), Some("4 mois".into()));
        assert_eq!(d("Depuis 2 ans"), Some("2 ans".into()));
        assert_eq!(d("depuis 1 an"), Some("1 an".into()));
        assert_eq!(d("depuis 2 mois"), None);
        assert_eq!(
            d("depuis 3 semaines, puis depuis 5 mois"),
            Some("5 mois".into())
        );
        assert_eq!(d("depuis hier"), None);
    }

    #[test]
    fn modele_en_tete_et_raisons_sans_doublon() {
        let codes_tpl = ["tsk".to_string(), "inconnu".to_string()];
        let recs = run(
            "Lombalgie",
            "peur de bouger, peur de tomber",
            &[],
            Some(("Lombalgie", &codes_tpl)),
        );
        assert_eq!(recs[0].code, "tsk");
        assert_eq!(
            labels(&recs, "tsk"),
            ["modèle Lombalgie", "anamnèse : « peur »"]
        );
        assert_eq!(recs[0].weight, 4);
        assert!(!codes(&recs).contains(&"inconnu"));
    }
}

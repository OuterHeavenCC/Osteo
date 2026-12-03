//! Du jeu de réponses au score, puis du score à son interprétation.
//!
//! Les seuils sont des constantes nommées, chacune testée à sa borne
//! (valeur seuil, juste en dessous, juste au-dessus). Sources : voir la
//! référence de chaque questionnaire dans `catalogue.rs`.

use super::{Level, Questionnaire, QuestionnaireResult, Scoring, catalogue};

/// STarT Back : total ≤ 3 → risque faible.
const STARTBACK_LOW_MAX: i32 = 3;
/// STarT Back : sous-score psychosocial ≥ 4 → risque élevé.
const STARTBACK_PSY_HIGH: i32 = 4;
/// STarT Back : les items 5 à 9 forment le sous-score psychosocial.
const STARTBACK_PSY_FROM: usize = 4;
/// DN4 : score ≥ 4 / 10 → douleur neuropathique probable.
const DN4_POSITIVE: i32 = 4;
/// TSK : score > 37 → kinésiophobie élevée.
const TSK_HIGH_ABOVE: i32 = 37;
/// Örebro court : score ≥ 50 → risque élevé.
const OREBRO_HIGH: i32 = 50;
/// FABQ : sous-échelle activité physique > 14, travail > 34.
const FABQ_PA_ABOVE: i32 = 14;
const FABQ_WORK_ABOVE: i32 = 34;
/// PCS : score ≥ 30 → catastrophisme cliniquement significatif.
const PCS_HIGH: i32 = 30;
/// HADS : 8 à 10 douteux, ≥ 11 trouble probable (par sous-échelle).
const HADS_DOUBTFUL: i32 = 8;
const HADS_PROBABLE: i32 = 11;
/// CSI partie A : score ≥ 40 → sensibilisation centrale probable.
const CSI_HIGH: i32 = 40;

/// Le résultat d'un calcul.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Le ou les totaux.
    pub scores: Vec<i32>,
    /// « 44 / 68 », « AP 12 · T 30 », « 32 % ».
    pub label: String,
    /// Un complément (« sous-score psychosocial 3 / 5 »).
    pub detail: Option<String>,
    pub level: Level,
    /// « Kinésiophobie élevée ».
    pub summary: String,
}

/// Le score d'un questionnaire rempli item par item. `Err(n)` : il manque
/// `n` réponses.
pub fn score_items(q: &Questionnaire, answers: &[Option<i32>]) -> Result<Outcome, usize> {
    let missing = q
        .items
        .iter()
        .enumerate()
        .filter(|(i, _)| answers.get(*i).copied().flatten().is_none())
        .count();
    if missing > 0 {
        return Err(missing);
    }
    // `flatten` : les `Some(v)` deviennent `v` (toutes présentes ici).
    let values: Vec<i32> = answers
        .iter()
        .take(q.items.len())
        .flatten()
        .copied()
        .collect();
    let total: i32 = values
        .iter()
        .zip(q.items)
        .map(|(&v, item)| if item.reversed { 5 - v } else { v })
        .sum();
    let scores = match q.scoring {
        Scoring::StartBack => {
            let psy = values[STARTBACK_PSY_FROM..].iter().sum();
            vec![total, psy]
        }
        _ => vec![total],
    };
    Ok(outcome(q, scores))
}

/// Le score saisi directement (« score seul »). Chaque valeur est ramenée
/// dans ses bornes. `Err(n)` : il manque `n` totaux.
pub fn score_quick(q: &Questionnaire, values: &[Option<i32>]) -> Result<Outcome, usize> {
    let missing = q
        .quick_fields
        .iter()
        .enumerate()
        .filter(|(i, _)| values.get(*i).copied().flatten().is_none())
        .count();
    if missing > 0 {
        return Err(missing);
    }
    let scores = q
        .quick_fields
        .iter()
        .zip(values)
        .map(|(field, v)| field.clamp(v.unwrap_or_default()))
        .collect();
    Ok(outcome(q, scores))
}

/// L'interprétation de totaux déjà calculés.
pub fn outcome(q: &Questionnaire, scores: Vec<i32>) -> Outcome {
    let first = scores.first().copied().unwrap_or_default();
    let second = scores.get(1).copied().unwrap_or_default();
    let label = label(q, &scores);
    let mut detail = None;
    let (level, summary) = match q.scoring {
        Scoring::StartBack => {
            detail = Some(format!("sous-score psychosocial {second} / 5"));
            if first <= STARTBACK_LOW_MAX {
                (Level::Low, "Risque faible")
            } else if second >= STARTBACK_PSY_HIGH {
                (Level::High, "Risque élevé")
            } else {
                (Level::Moderate, "Risque moyen")
            }
        }
        Scoring::Dn4 if first >= DN4_POSITIVE => (Level::High, "Douleur neuropathique probable"),
        Scoring::Dn4 => (Level::Low, "Test négatif"),
        Scoring::Tsk if first > TSK_HIGH_ABOVE => (Level::High, "Kinésiophobie élevée"),
        Scoring::Tsk => (Level::Low, "Kinésiophobie faible"),
        Scoring::Orebro if first >= OREBRO_HIGH => (Level::High, "Risque élevé d'incapacité"),
        Scoring::Orebro => (Level::Low, "Risque faible"),
        Scoring::Fabq => match (first > FABQ_PA_ABOVE, second > FABQ_WORK_ABOVE) {
            (true, true) => (Level::High, "Croyances élevées (activité et travail)"),
            (false, true) => (Level::High, "Croyances élevées (travail)"),
            (true, false) => (Level::Moderate, "Croyances élevées (activité physique)"),
            (false, false) => (Level::Low, "Croyances faibles"),
        },
        Scoring::Pcs if first >= PCS_HIGH => (Level::High, "Catastrophisme significatif"),
        Scoring::Pcs => (Level::Low, "Sous le seuil"),
        Scoring::Hads => return hads(scores, label),
        Scoring::Csi if first >= CSI_HIGH => (Level::High, "Sensibilisation centrale probable"),
        Scoring::Csi => (Level::Low, "Sous le seuil"),
        Scoring::Eifel | Scoring::QuickDash => (Level::Neutral, "À suivre dans le temps"),
        Scoring::Oswestry => match first {
            ..=20 => (Level::Low, "Incapacité minime"),
            21..=40 => (Level::Moderate, "Incapacité modérée"),
            41..=60 => (Level::High, "Incapacité sévère"),
            61..=80 => (Level::High, "Invalidité"),
            _ => (Level::High, "Alitement ou majoration des symptômes"),
        },
        Scoring::Ndi => match first {
            ..=4 => (Level::Low, "Pas d'incapacité"),
            5..=14 => (Level::Low, "Incapacité légère"),
            15..=24 => (Level::Moderate, "Incapacité modérée"),
            25..=34 => (Level::High, "Incapacité sévère"),
            _ => (Level::High, "Incapacité complète"),
        },
        Scoring::Hit6 => match first {
            ..=49 => (Level::Low, "Impact faible"),
            50..=55 => (Level::Moderate, "Impact modéré"),
            56..=59 => (Level::Moderate, "Impact important"),
            _ => (Level::High, "Impact sévère"),
        },
    };
    Outcome {
        scores,
        label,
        detail,
        level,
        summary: summary.to_string(),
    }
}

/// HADS : chaque sous-échelle est interprétée ; on retient la plus haute et
/// on nomme celle(s) qui l'atteignent.
fn hads(scores: Vec<i32>, label: String) -> Outcome {
    let rank = |v: i32| {
        if v >= HADS_PROBABLE {
            2
        } else if v >= HADS_DOUBTFUL {
            1
        } else {
            0
        }
    };
    let ranks: Vec<i32> = scores.iter().map(|&v| rank(v)).collect();
    let top = ranks.iter().copied().max().unwrap_or(0);
    let names: Vec<&str> = ["anxiété", "dépression"]
        .into_iter()
        .zip(&ranks)
        .filter(|(_, r)| **r == top)
        .map(|(n, _)| n)
        .collect();
    let (level, summary) = match top {
        2 => (
            Level::High,
            format!("Trouble probable ({})", names.join(", ")),
        ),
        1 => (Level::Moderate, format!("Douteux ({})", names.join(", "))),
        _ => (Level::Low, "Absence de trouble".to_string()),
    };
    Outcome {
        scores,
        label,
        detail: None,
        level,
        summary,
    }
}

/// « 44 / 68 », « 32 % », « AP 12 · T 30 ».
fn label(q: &Questionnaire, scores: &[i32]) -> String {
    if q.scoring == Scoring::Oswestry {
        return format!("{} %", scores.first().copied().unwrap_or_default());
    }
    let fields = q.quick_fields;
    // STarT Back : le total seul (le sous-score va dans `detail`).
    if fields.len() == 1 || q.scoring == Scoring::StartBack {
        let max = fields.first().map_or(0, |f| f.max);
        return format!("{} / {max}", scores.first().copied().unwrap_or_default());
    }
    fields
        .iter()
        .zip(scores)
        .map(|(f, v)| format!("{} {v}", f.short))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// L'écart entre deux passations (premier total). `None` si elles n'ont pas
/// le même nombre de totaux.
pub fn trend(current: &[i32], previous: &[i32]) -> Option<i32> {
    if current.len() != previous.len() || current.is_empty() {
        return None;
    }
    Some(current[0] - previous[0])
}

/// Le début de la ligne consignée dans l'examen clinique.
pub const LOG_PREFIX: &str = "Questionnaires :";

/// « Questionnaires : TSK 44 / 68 (kinésiophobie élevée) ; … », dans l'ordre
/// du catalogue. `None` sans résultat.
pub fn results_log_line(results: &[QuestionnaireResult]) -> Option<String> {
    let parts: Vec<String> = catalogue()
        .iter()
        .filter_map(|q| {
            let r = results.iter().find(|r| r.questionnaire == q.code)?;
            Some(format!(
                "{} {} ({})",
                q.name,
                r.label,
                lowercase_first(&r.summary)
            ))
        })
        .collect();
    (!parts.is_empty()).then(|| format!("{LOG_PREFIX} {}.", parts.join(" ; ")))
}

/// « Risque moyen » → « risque moyen » (seule la première lettre).
fn lowercase_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Raccourci des tests : le calcul d'un code connu.
#[cfg(test)]
pub fn outcome_of(code: &str, scores: Vec<i32>) -> Option<Outcome> {
    super::by_code(code).map(|q| outcome(q, scores))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::questionnaire::by_code;

    fn level(code: &str, scores: &[i32]) -> (Level, String) {
        let o = outcome_of(code, scores.to_vec()).unwrap();
        (o.level, o.summary)
    }

    fn lv(code: &str, scores: &[i32]) -> Level {
        level(code, scores).0
    }

    #[test]
    fn startback_trois_niveaux() {
        assert_eq!(
            level("startback", &[3, 3]),
            (Level::Low, "Risque faible".into())
        );
        assert_eq!(lv("startback", &[4, 3]), Level::Moderate);
        assert_eq!(lv("startback", &[4, 4]), Level::High);
        assert_eq!(lv("startback", &[9, 5]), Level::High);
        let o = outcome_of("startback", vec![5, 3]).unwrap();
        assert_eq!(o.label, "5 / 9");
        assert_eq!(o.detail.as_deref(), Some("sous-score psychosocial 3 / 5"));
    }

    #[test]
    fn startback_item_par_item() {
        let q = by_code("startback").unwrap();
        // Items 1 à 4 « d'accord », 5 à 8 « pas d'accord », item 9 « Beaucoup ».
        let mut answers = vec![Some(1); 4];
        answers.extend([Some(0); 4]);
        answers.push(Some(1));
        let o = score_items(q, &answers).unwrap();
        assert_eq!(o.scores, [5, 1]);
        assert_eq!(o.level, Level::Moderate);
    }

    #[test]
    fn dn4_seuil() {
        assert_eq!(lv("dn4", &[3]), Level::Low);
        assert_eq!(lv("dn4", &[4]), Level::High);
        assert_eq!(lv("dn4", &[5]), Level::High);
    }

    #[test]
    fn tsk_items_inverses() {
        let q = by_code("tsk").unwrap();
        // Tout « plutôt d'accord » (3) : 13 × 3 + 4 × (5 − 3) = 47.
        let o = score_items(q, &[Some(3); 17]).unwrap();
        assert_eq!(o.scores, [47]);
        assert_eq!(o.label, "47 / 68");
        // Tout « pas du tout d'accord » (1) : 13 + 4 × 4 = 29.
        assert_eq!(score_items(q, &[Some(1); 17]).unwrap().scores, [29]);
        for (i, item) in q.items.iter().enumerate() {
            assert_eq!(item.reversed, [3, 7, 11, 15].contains(&i), "item {}", i + 1);
        }
    }

    #[test]
    fn tsk_seuil() {
        assert_eq!(lv("tsk", &[37]), Level::Low);
        assert_eq!(lv("tsk", &[38]), Level::High);
    }

    #[test]
    fn reponses_manquantes() {
        let q = by_code("dn4").unwrap();
        let mut answers = vec![Some(0); 10];
        answers[2] = None;
        answers[7] = None;
        assert_eq!(score_items(q, &answers), Err(2));
        assert_eq!(score_items(q, &[]), Err(10));
        let fabq = by_code("fabq").unwrap();
        assert_eq!(score_quick(fabq, &[Some(3)]), Err(1));
    }

    #[test]
    fn score_seul_borne() {
        let hads = by_code("hads").unwrap();
        let o = score_quick(hads, &[Some(25), Some(-3)]).unwrap();
        assert_eq!(o.scores, [21, 0]);
        assert_eq!(o.label, "A 21 · D 0");
        let hit6 = by_code("hit6").unwrap();
        assert_eq!(score_quick(hit6, &[Some(0)]).unwrap().scores, [36]);
    }

    #[test]
    fn seuils_simples() {
        assert_eq!(lv("orebro", &[49]), Level::Low);
        assert_eq!(lv("orebro", &[50]), Level::High);
        assert_eq!(lv("pcs", &[29]), Level::Low);
        assert_eq!(lv("pcs", &[30]), Level::High);
        assert_eq!(lv("csi", &[39]), Level::Low);
        assert_eq!(lv("csi", &[40]), Level::High);
        assert_eq!(lv("eifel", &[12]), Level::Neutral);
        assert_eq!(lv("quickdash", &[40]), Level::Neutral);
    }

    #[test]
    fn fabq_deux_sous_echelles() {
        assert_eq!(lv("fabq", &[14, 34]), Level::Low);
        assert_eq!(
            level("fabq", &[15, 34]).1,
            "Croyances élevées (activité physique)"
        );
        assert_eq!(level("fabq", &[14, 35]).1, "Croyances élevées (travail)");
        assert_eq!(lv("fabq", &[15, 35]), Level::High);
    }

    #[test]
    fn hads_par_sous_echelle() {
        assert_eq!(
            level("hads", &[7, 7]),
            (Level::Low, "Absence de trouble".into())
        );
        assert_eq!(
            level("hads", &[8, 3]),
            (Level::Moderate, "Douteux (anxiété)".into())
        );
        assert_eq!(lv("hads", &[10, 10]), Level::Moderate);
        assert_eq!(
            level("hads", &[9, 11]),
            (Level::High, "Trouble probable (dépression)".into())
        );
        assert_eq!(
            level("hads", &[12, 11]).1,
            "Trouble probable (anxiété, dépression)"
        );
    }

    #[test]
    fn paliers() {
        let odi = |v| level("odi", &[v]).1;
        assert_eq!(odi(20), "Incapacité minime");
        assert_eq!(odi(21), "Incapacité modérée");
        assert_eq!(odi(40), "Incapacité modérée");
        assert_eq!(odi(41), "Incapacité sévère");
        assert_eq!(odi(61), "Invalidité");
        assert_eq!(odi(81), "Alitement ou majoration des symptômes");
        assert_eq!(outcome_of("odi", vec![32]).unwrap().label, "32 %");

        let ndi = |v| level("ndi", &[v]).1;
        assert_eq!(ndi(4), "Pas d'incapacité");
        assert_eq!(ndi(5), "Incapacité légère");
        assert_eq!(ndi(15), "Incapacité modérée");
        assert_eq!(ndi(25), "Incapacité sévère");
        assert_eq!(ndi(34), "Incapacité sévère");
        assert_eq!(ndi(35), "Incapacité complète");

        let hit = |v| level("hit6", &[v]).1;
        assert_eq!(hit(49), "Impact faible");
        assert_eq!(hit(50), "Impact modéré");
        assert_eq!(hit(56), "Impact important");
        assert_eq!(hit(59), "Impact important");
        assert_eq!(hit(60), "Impact sévère");
    }

    #[test]
    fn evolution() {
        assert_eq!(trend(&[44], &[47]), Some(-3));
        assert_eq!(trend(&[5, 3], &[4, 1]), Some(1));
        assert_eq!(trend(&[5], &[4, 1]), None);
    }

    #[test]
    fn ligne_consignee_dans_l_ordre_du_catalogue() {
        let now = chrono::NaiveDateTime::default();
        let make = |code: &str, scores: Vec<i32>| {
            let q = by_code(code).unwrap();
            QuestionnaireResult::new(
                1,
                q,
                super::super::Mode::Score,
                None,
                outcome(q, scores),
                now,
            )
        };
        let results = [make("tsk", vec![44]), make("startback", vec![5, 3])];
        assert_eq!(
            results_log_line(&results).unwrap(),
            "Questionnaires : STarT Back 5 / 9 (risque moyen) ; TSK 44 / 68 (kinésiophobie élevée)."
        );
        assert_eq!(results_log_line(&[]), None);
    }
}

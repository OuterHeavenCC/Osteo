//! Le catalogue des questionnaires, dans l'ordre d'affichage.
//!
//! ⚠️ Contenu clinique : les libellés des items (STarT Back, DN4, TSK) et
//! les seuils doivent correspondre aux versions françaises validées citées
//! dans `reference`. Toute correction se fait ici, et les tests de
//! `scoring.rs` vérifient les seuils.
//!
//! Les outils sous licence restrictive (HADS, Oswestry, HIT-6) ne sont
//! proposés qu'en « score seul » : aucun de leurs textes n'est reproduit.

use super::{Category, Item, Questionnaire, QuickField, Scoring};

/// Le catalogue complet.
pub fn catalogue() -> &'static [Questionnaire] {
    &CATALOGUE
}

/// Le questionnaire de ce code, s'il existe.
pub fn by_code(code: &str) -> Option<&'static Questionnaire> {
    CATALOGUE.iter().find(|q| q.code == code)
}

/// Sa position dans le catalogue (ordre d'affichage), pour trier.
pub fn rank(code: &str) -> usize {
    CATALOGUE
        .iter()
        .position(|q| q.code == code)
        .unwrap_or(usize::MAX)
}

// ───────────────────────── Options de réponse ─────────────────────────

const AGREE: &[(&str, i32)] = &[("Pas d'accord", 0), ("D'accord", 1)];
const STARTBACK_BOTHER: &[(&str, i32)] = &[
    ("Pas du tout", 0),
    ("Un peu", 0),
    ("Modérément", 0),
    ("Beaucoup", 1),
    ("Extrêmement", 1),
];
const YES_NO: &[(&str, i32)] = &[("Non", 0), ("Oui", 1)];
const TSK_SCALE: &[(&str, i32)] = &[
    ("Pas du tout d'accord", 1),
    ("Plutôt pas d'accord", 2),
    ("Plutôt d'accord", 3),
    ("Tout à fait d'accord", 4),
];

/// Raccourcis pour écrire les items.
const fn item(text: &'static str, options: &'static [(&'static str, i32)]) -> Item {
    Item {
        text,
        options,
        reversed: false,
        section: None,
    }
}

const fn reversed(text: &'static str) -> Item {
    Item {
        text,
        options: TSK_SCALE,
        reversed: true,
        section: None,
    }
}

const fn section(section: &'static str, text: &'static str) -> Item {
    Item {
        text,
        options: YES_NO,
        reversed: false,
        section: Some(section),
    }
}

const fn total(label: &'static str, min: i32, max: i32) -> QuickField {
    QuickField {
        label,
        short: "",
        min,
        max,
    }
}

// ───────────────────────────── Items ─────────────────────────────

const STARTBACK_ITEMS: &[Item] = &[
    item(
        "Au cours des 2 dernières semaines, mon mal de dos s'est propagé dans ma ou mes jambes",
        AGREE,
    ),
    item(
        "Au cours des 2 dernières semaines, j'ai eu mal à l'épaule ou à la nuque",
        AGREE,
    ),
    item(
        "Je n'ai marché que sur de courtes distances à cause de mon mal de dos",
        AGREE,
    ),
    item(
        "Au cours des 2 dernières semaines, je me suis habillé(e) plus lentement que d'habitude à cause de mon mal de dos",
        AGREE,
    ),
    item(
        "Ce n'est pas vraiment prudent pour une personne dans mon état d'être physiquement active",
        AGREE,
    ),
    item(
        "Je me suis souvent inquiété(e) à cause de mon mal de dos",
        AGREE,
    ),
    item(
        "Je pense que mon mal de dos est terrible et qu'il ne va jamais s'améliorer",
        AGREE,
    ),
    item(
        "En général, je n'ai pas eu de plaisir à faire les choses que j'aime faire d'habitude",
        AGREE,
    ),
    item(
        "Dans l'ensemble, à quel point votre mal de dos vous a-t-il gêné(e) au cours des 2 dernières semaines ?",
        STARTBACK_BOTHER,
    ),
];

const DN4_ITEMS: &[Item] = &[
    section(
        "Interrogatoire · la douleur présente-t-elle une ou plusieurs des caractéristiques suivantes ?",
        "Brûlure",
    ),
    item("Sensation de froid douloureux", YES_NO),
    item("Décharges électriques", YES_NO),
    section(
        "Interrogatoire · la douleur est-elle associée dans la même région à un ou plusieurs des symptômes suivants ?",
        "Fourmillements",
    ),
    item("Picotements", YES_NO),
    item("Engourdissement", YES_NO),
    item("Démangeaisons", YES_NO),
    section(
        "Examen · la douleur est-elle localisée dans un territoire où l'examen met en évidence :",
        "Hypoesthésie au tact",
    ),
    item("Hypoesthésie à la piqûre", YES_NO),
    section(
        "Examen · la douleur est-elle provoquée ou augmentée par :",
        "Le frottement",
    ),
];

const TSK_ITEMS: &[Item] = &[
    item(
        "J'ai peur de me blesser si je fais de l'exercice",
        TSK_SCALE,
    ),
    item(
        "Si j'essayais de passer outre, ma douleur augmenterait",
        TSK_SCALE,
    ),
    item(
        "Mon corps me dit que quelque chose ne va vraiment pas",
        TSK_SCALE,
    ),
    reversed("Ma douleur serait probablement soulagée si je faisais de l'exercice"),
    item(
        "Les gens ne prennent pas mon état de santé suffisamment au sérieux",
        TSK_SCALE,
    ),
    item(
        "Mon accident a mis mon corps en danger pour le reste de ma vie",
        TSK_SCALE,
    ),
    item(
        "La douleur signifie toujours que je me suis blessé(e)",
        TSK_SCALE,
    ),
    reversed("Ce n'est pas parce que quelque chose augmente ma douleur que c'est dangereux"),
    item("J'ai peur de me blesser accidentellement", TSK_SCALE),
    item(
        "Le plus sûr pour éviter que ma douleur n'augmente est de faire attention à ne pas faire de mouvements inutiles",
        TSK_SCALE,
    ),
    item(
        "Je n'aurais pas si mal s'il ne se passait pas quelque chose de potentiellement dangereux dans mon corps",
        TSK_SCALE,
    ),
    reversed("Même si j'ai mal, je me sentirais mieux si j'étais physiquement actif(ve)"),
    item(
        "La douleur me signale quand arrêter l'exercice pour ne pas me blesser",
        TSK_SCALE,
    ),
    item(
        "Ce n'est pas vraiment prudent pour une personne dans mon état d'être physiquement active",
        TSK_SCALE,
    ),
    item(
        "Je ne peux pas tout faire comme les autres, car je risque trop de me blesser",
        TSK_SCALE,
    ),
    reversed(
        "Même si quelque chose me fait très mal, je ne pense pas que ce soit réellement dangereux",
    ),
    item(
        "Personne ne devrait faire de l'exercice lorsqu'il a mal",
        TSK_SCALE,
    ),
];

// ───────────────────────────── Catalogue ─────────────────────────────

static CATALOGUE: [Questionnaire; 13] = [
    Questionnaire {
        code: "startback",
        name: "STarT Back",
        full_name: "Keele STarT Back Screening Tool",
        category: Category::Pronostic,
        measures: "Risque de passage à la chronicité d'une lombalgie",
        meta: "9 items · 2 min · le patient répond",
        instructions: "En pensant aux 2 dernières semaines, indiquez votre réponse à chacune des questions suivantes.",
        items: STARTBACK_ITEMS,
        quick_fields: &[
            total("Score total", 0, 9),
            QuickField {
                label: "Sous-score psychosocial (items 5 à 9)",
                short: "psy",
                min: 0,
                max: 5,
            },
        ],
        scoring: Scoring::StartBack,
        guide: "Classe la lombalgie selon son risque d'évolution défavorable.\n\
                Total ≤ 3 : risque faible → conseils, réassurance, reprise des activités.\n\
                Total ≥ 4 et sous-score psychosocial (items 5 à 9) < 4 : risque moyen → prise en charge active centrée sur la fonction.\n\
                Sous-score psychosocial ≥ 4 : risque élevé → intégrer les facteurs psychosociaux, envisager une prise en charge pluridisciplinaire.",
        reference: "Hill JC et al., Arthritis Rheum 2008 ; version française : Bruyère O et al., Spine 2014.",
        licence: None,
    },
    Questionnaire {
        code: "dn4",
        name: "DN4",
        full_name: "Douleur neuropathique en 4 questions",
        category: Category::Douleur,
        measures: "Composante neuropathique de la douleur",
        meta: "10 items · 2 min · 7 à l'interrogatoire, 3 à l'examen",
        instructions: "Répondez à chaque item par oui ou par non.",
        items: DN4_ITEMS,
        quick_fields: &[total("Score total", 0, 10)],
        scoring: Scoring::Dn4,
        guide: "Dépiste une composante neuropathique (atteinte nerveuse) de la douleur.\n\
                Score ≥ 4 / 10 : douleur neuropathique probable (sensibilité 83 %, spécificité 90 % dans l'étude d'origine).\n\
                Si elle n'est pas déjà connue et explorée : avis médical (bilan neurologique, traitement spécifique).",
        reference: "Bouhassira D et al., Pain 2005.",
        licence: None,
    },
    Questionnaire {
        code: "tsk",
        name: "TSK",
        full_name: "Échelle de kinésiophobie de Tampa",
        category: Category::Psychosocial,
        measures: "Peur du mouvement et de se blesser à nouveau",
        meta: "17 items · 5 min · le patient répond",
        instructions: "Indiquez à quel point vous êtes d'accord avec chaque affirmation. Les items 4, 8, 12 et 16 sont inversés dans le calcul.",
        items: TSK_ITEMS,
        quick_fields: &[total("Score total", 17, 68)],
        scoring: Scoring::Tsk,
        guide: "Mesure la peur du mouvement (kinésiophobie), facteur de chronicisation.\n\
                Score de 17 à 68 ; > 37 : kinésiophobie élevée.\n\
                Un score élevé oriente vers l'éducation à la douleur et l'exposition progressive aux mouvements redoutés ; à suivre dans le temps.",
        reference: "Kori SH et al., Pain Management 1990 ; seuil : Vlaeyen JW et al., Pain 1995 ; version française : French DJ et al., Can J Behav Sci 2002.",
        licence: None,
    },
    Questionnaire {
        code: "orebro",
        name: "Örebro court",
        full_name: "ÖMPSQ-10",
        category: Category::Pronostic,
        measures: "Risque d'incapacité prolongée et d'arrêt de travail",
        meta: "10 items · 4 min",
        instructions: "",
        items: &[],
        quick_fields: &[total("Score total", 0, 100)],
        scoring: Scoring::Orebro,
        guide: "Repère le risque d'incapacité prolongée et d'absence au travail.\n\
                Score de 0 à 100 ; ≥ 50 : risque élevé.\n\
                Un risque élevé justifie d'agir tôt sur les facteurs psychosociaux et le retour au travail (lien avec le médecin du travail).",
        reference: "Linton SJ et al., Clin J Pain 2011.",
        licence: None,
    },
    Questionnaire {
        code: "fabq",
        name: "FABQ",
        full_name: "Fear-Avoidance Beliefs Questionnaire",
        category: Category::Psychosocial,
        measures: "Croyances de peur-évitement liées à l'activité et au travail",
        meta: "16 items · 5 min",
        instructions: "",
        items: &[],
        quick_fields: &[
            QuickField {
                label: "Activité physique",
                short: "AP",
                min: 0,
                max: 24,
            },
            QuickField {
                label: "Travail",
                short: "T",
                min: 0,
                max: 42,
            },
        ],
        scoring: Scoring::Fabq,
        guide: "Mesure les croyances d'évitement : l'activité ou le travail aggraveraient la douleur.\n\
                Activité physique (0-24) > 14 et travail (0-42) > 34 : croyances élevées.\n\
                Un score travail élevé est associé à un retour au travail plus difficile : éducation, reprise progressive.",
        reference: "Waddell G et al., Pain 1993 ; seuils : Fritz JM et al., Phys Ther 2001 ; version française : Chaory K et al., Spine 2004.",
        licence: None,
    },
    Questionnaire {
        code: "pcs",
        name: "PCS",
        full_name: "Échelle de dramatisation de la douleur",
        category: Category::Psychosocial,
        measures: "Catastrophisme face à la douleur",
        meta: "13 items · 4 min",
        instructions: "",
        items: &[],
        quick_fields: &[total("Score total", 0, 52)],
        scoring: Scoring::Pcs,
        guide: "Mesure la dramatisation : rumination, amplification, sentiment d'impuissance.\n\
                Score de 0 à 52 ; ≥ 30 : catastrophisme cliniquement significatif.\n\
                Facteur de mauvais pronostic modifiable : éducation, approche cognitive, voire orientation vers un psychologue.",
        reference: "Sullivan MJL et al., Psychol Assess 1995 ; version française : French DJ et al., Pain 2005.",
        licence: None,
    },
    Questionnaire {
        code: "hads",
        name: "HADS",
        full_name: "Hospital Anxiety and Depression Scale",
        category: Category::Psychosocial,
        measures: "Anxiété et dépression",
        meta: "14 items · 4 min",
        instructions: "",
        items: &[],
        quick_fields: &[
            QuickField {
                label: "Anxiété",
                short: "A",
                min: 0,
                max: 21,
            },
            QuickField {
                label: "Dépression",
                short: "D",
                min: 0,
                max: 21,
            },
        ],
        scoring: Scoring::Hads,
        guide: "Dépiste un trouble anxieux ou dépressif, chaque sous-échelle notée de 0 à 21.\n\
                ≤ 7 : absence ; 8 à 10 : douteux ; ≥ 11 : trouble probable.\n\
                Un score ≥ 11 justifie d'orienter vers le médecin traitant (drapeau orange).",
        reference: "Zigmond AS, Snaith RP, Acta Psychiatr Scand 1983.",
        licence: Some("licence payante (GL Assessment) : score seul"),
    },
    Questionnaire {
        code: "csi",
        name: "CSI",
        full_name: "Central Sensitization Inventory",
        category: Category::Douleur,
        measures: "Signes de sensibilisation centrale",
        meta: "25 items · 5 min",
        instructions: "",
        items: &[],
        quick_fields: &[total("Partie A", 0, 100)],
        scoring: Scoring::Csi,
        guide: "Repère les symptômes associés à une sensibilisation centrale (douleurs diffuses, fatigue, sommeil…).\n\
                Partie A de 0 à 100 ; ≥ 40 : sensibilisation centrale probable.\n\
                Oriente vers une approche centrée sur l'éducation à la douleur et l'activité graduée plutôt que sur la seule région douloureuse.",
        reference: "Mayer TG et al., Pain Pract 2012 ; version française : Pitance L et al., J Pain Res 2016.",
        licence: None,
    },
    Questionnaire {
        code: "eifel",
        name: "EIFEL",
        full_name: "Roland-Morris, version française",
        category: Category::Incapacite,
        measures: "Retentissement fonctionnel d'une lombalgie",
        meta: "24 items · 5 min",
        instructions: "",
        items: &[],
        quick_fields: &[total("Score", 0, 24)],
        scoring: Scoring::Eifel,
        guide: "Mesure l'incapacité fonctionnelle liée à la lombalgie (0 = aucune, 24 = maximale).\n\
                Pas de seuil diagnostique : il sert au suivi.\n\
                Une baisse d'environ 5 points (ou de 30 %) est généralement jugée cliniquement importante.",
        reference: "Coste J et al., Rev Rhum 1993.",
        licence: None,
    },
    Questionnaire {
        code: "odi",
        name: "Oswestry",
        full_name: "Oswestry Disability Index",
        category: Category::Incapacite,
        measures: "Incapacité liée à la lombalgie",
        meta: "10 sections · 5 min",
        instructions: "",
        items: &[],
        quick_fields: &[total("Pourcentage", 0, 100)],
        scoring: Scoring::Oswestry,
        guide: "Mesure l'incapacité liée à la lombalgie, en pourcentage.\n\
                0-20 % minime ; 21-40 % modérée ; 41-60 % sévère ; 61-80 % invalidité ; 81-100 % alitement ou majoration des symptômes.\n\
                Utile au suivi : une baisse d'environ 10 points est jugée cliniquement importante.",
        reference: "Fairbank JC, Pynsent PB, Spine 2000.",
        licence: Some("autorisation requise (Mapi Research Trust) : score seul"),
    },
    Questionnaire {
        code: "ndi",
        name: "NDI",
        full_name: "Neck Disability Index",
        category: Category::Incapacite,
        measures: "Incapacité liée à la cervicalgie",
        meta: "10 items · 4 min",
        instructions: "",
        items: &[],
        quick_fields: &[total("Score", 0, 50)],
        scoring: Scoring::Ndi,
        guide: "Mesure l'incapacité liée aux douleurs cervicales (0 à 50).\n\
                0-4 aucune ; 5-14 légère ; 15-24 modérée ; 25-34 sévère ; ≥ 35 complète.\n\
                Sert surtout au suivi de l'évolution.",
        reference: "Vernon H, Mior S, J Manipulative Physiol Ther 1991.",
        licence: None,
    },
    Questionnaire {
        code: "quickdash",
        name: "QuickDASH",
        full_name: "",
        category: Category::Incapacite,
        measures: "Incapacité du membre supérieur",
        meta: "11 items · 3 min",
        instructions: "",
        items: &[],
        quick_fields: &[total("Score", 0, 100)],
        scoring: Scoring::QuickDash,
        guide: "Mesure l'incapacité du membre supérieur (épaule, coude, poignet, main), de 0 à 100.\n\
                Pas de seuil diagnostique : il sert au suivi.\n\
                Une variation d'environ 15 points est généralement jugée cliniquement importante.",
        reference: "Beaton DE et al., J Bone Joint Surg Am 2005.",
        licence: None,
    },
    Questionnaire {
        code: "hit6",
        name: "HIT-6",
        full_name: "Headache Impact Test",
        category: Category::Douleur,
        measures: "Retentissement des céphalées",
        meta: "6 items · 2 min",
        instructions: "",
        items: &[],
        quick_fields: &[total("Score", 36, 78)],
        scoring: Scoring::Hit6,
        guide: "Mesure le retentissement des maux de tête sur la vie quotidienne (36 à 78).\n\
                ≤ 49 faible ; 50-55 modéré ; 56-59 important ; ≥ 60 sévère.\n\
                Un impact important ou sévère, ou des céphalées inhabituelles, justifient un avis médical.",
        reference: "Kosinski M et al., Qual Life Res 2003.",
        licence: Some("© QualityMetric : score seul"),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn treize_codes_uniques_et_complets() {
        let mut codes: Vec<&str> = CATALOGUE.iter().map(|q| q.code).collect();
        assert_eq!(codes.len(), 13);
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), 13, "codes en double");
        for q in &CATALOGUE {
            assert!(!q.quick_fields.is_empty(), "{} : aucun total", q.code);
            assert!(!q.guide.is_empty() && !q.reference.is_empty(), "{}", q.code);
            for item in q.items {
                assert!(!item.options.is_empty(), "{} : item sans réponse", q.code);
            }
        }
    }

    #[test]
    fn saisie_item_par_item_pour_trois_questionnaires() {
        let with_items: Vec<&str> = CATALOGUE
            .iter()
            .filter(|q| q.has_items())
            .map(|q| q.code)
            .collect();
        assert_eq!(with_items, ["startback", "dn4", "tsk"]);
        assert_eq!(by_code("startback").unwrap().items.len(), 9);
        assert_eq!(by_code("dn4").unwrap().items.len(), 10);
        assert_eq!(by_code("tsk").unwrap().items.len(), 17);
        // Aucun texte d'outil sous licence.
        for q in CATALOGUE.iter().filter(|q| q.licence.is_some()) {
            assert!(!q.has_items(), "{}", q.code);
        }
    }

    #[test]
    fn bornes_des_totaux() {
        let f = &by_code("tsk").unwrap().quick_fields[0];
        assert_eq!((f.clamp(5), f.clamp(40), f.clamp(99)), (17, 40, 68));
        assert_eq!(rank("startback"), 0);
        assert_eq!(rank("inconnu"), usize::MAX);
        assert!(by_code("inconnu").is_none());
    }
}

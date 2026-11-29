//! Recherche de patients : mots dans n'importe quel ordre, sans accents.
//!
//! Le texte tapé est découpé en mots repliés (minuscules, sans accents). Un patient
//! correspond si **chaque** mot apparaît, n'importe où, dans son nom, son prénom ou
//! son nom de naissance : « martin lea » et « lea martin » donnent donc les mêmes
//! mots et le même résultat. Un mot qui contient des chiffres est aussi cherché
//! dans les téléphones.

use super::Patient;
use super::text::{digits, push_searchable, words};

/// Le texte tapé dans le champ de recherche, analysé une fois pour toutes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchQuery {
    /// Rien d'utile tapé : tous les patients.
    All,
    /// Uniquement des chiffres et des séparateurs : un numéro de téléphone.
    Phone(String),
    /// Des mots repliés, qui doivent tous être trouvés chez le patient.
    Words(Vec<Word>),
}

/// Un mot tapé, replié, avec ses chiffres (vides s'il n'en a pas), calculés une
/// fois ici plutôt qu'une fois par patient.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    text: String,
    digits: String,
}

impl SearchQuery {
    /// Analyse la saisie. Aucune saisie n'est invalide.
    pub fn parse(query: &str) -> Self {
        // « 06 12 34 », « 06.12.34 » : un numéro, dont les chiffres doivent se
        // suivre. (Mêlés à des lettres, les chiffres sont des mots ordinaires.)
        let phone_like = query
            .chars()
            .all(|ch| ch.is_ascii_digit() || ch.is_whitespace() || matches!(ch, '.' | '-'));
        let number = digits(query);
        if phone_like && !number.is_empty() {
            return SearchQuery::Phone(number);
        }
        let words: Vec<Word> = words(query)
            .into_iter()
            .map(|text| Word {
                digits: digits(&text),
                text,
            })
            .collect();
        if words.is_empty() {
            SearchQuery::All
        } else {
            SearchQuery::Words(words)
        }
    }

    /// Le patient correspond-il à la recherche ?
    pub fn matches(&self, patient: &Patient) -> bool {
        // Ces chiffres se suivent-ils dans le portable ou le fixe ?
        let in_phones = |number: &str| {
            [&patient.mobile_phone, &patient.phone]
                .iter()
                .any(|phone| digits(phone).contains(number))
        };
        match self {
            SearchQuery::All => true,
            SearchQuery::Phone(number) => in_phones(number),
            SearchQuery::Words(wanted) => {
                // Nom, prénom et nom de naissance repliés dans un seul texte,
                // séparés par un saut de ligne : un mot tapé n'en contient
                // jamais, il ne peut donc pas chevaucher deux champs.
                let mut names = String::with_capacity(64);
                for field in [
                    &patient.family_name,
                    &patient.first_name,
                    &patient.birth_name,
                ] {
                    push_searchable(&mut names, field);
                    names.push('\n');
                }
                wanted.iter().all(|word| {
                    names.contains(word.text.as_str())
                        || (!word.digits.is_empty() && in_phones(&word.digits))
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    /// La base de référence de `contracts/search-query.md`.
    fn base() -> Vec<Patient> {
        let birth = NaiveDate::from_ymd_opt(1990, 1, 1).unwrap();
        let p = |family: &str, first: &str| Patient::new(family, first, birth);
        let mut lea = p("Martin", "Léa");
        lea.mobile_phone = "06 12 34 56 78".into();
        let mut claire = p("Durand", "Claire");
        claire.birth_name = "Moreau".into();
        vec![
            lea,
            p("Martin", "Lucas"),
            p("Le Gall", "Jean-Pierre"),
            claire,
            p("Dupré", "Hélène"),
            p("Lœuillet", "François"),
            p("Martin", "Leo"),
            p("D'Almeida", "Anaïs"),
        ]
    }

    /// Les « Prénom Nom » trouvés par la recherche, dans l'ordre de la base.
    fn found(query: &str) -> Vec<String> {
        let query = SearchQuery::parse(query);
        base()
            .iter()
            .filter(|p| query.matches(p))
            .map(Patient::full_name)
            .collect()
    }

    #[test]
    fn saisie_vide_tous_les_patients() {
        assert_eq!(found("").len(), 8);
        assert_eq!(found("  ").len(), 8);
    }

    #[test]
    fn nom_et_prenom_dans_les_deux_ordres() {
        for q in ["martin lea", "lea martin", "Martin Léa", " martin  lea "] {
            assert_eq!(found(q), ["Léa Martin"], "{q}");
        }
    }

    #[test]
    fn morceaux_de_mots() {
        let martins = ["Léa Martin", "Lucas Martin", "Leo Martin"];
        assert_eq!(found("martin"), martins);
        assert_eq!(found("martin l"), martins);
        assert_eq!(found("martin le"), ["Léa Martin", "Leo Martin"]);
        // N'importe où dans le mot, comme avant.
        assert_eq!(found("tin"), martins);
    }

    #[test]
    fn noms_composes() {
        for q in ["pierre", "le gall jean", "gall jean-pierre"] {
            assert_eq!(found(q), ["Jean-Pierre Le Gall"], "{q}");
        }
        for q in ["almeida", "d almeida", "d'almeida"] {
            assert_eq!(found(q), ["Anaïs D'Almeida"], "{q}");
        }
    }

    #[test]
    fn nom_de_naissance() {
        for q in ["moreau claire", "claire moreau", "durand"] {
            assert_eq!(found(q), ["Claire Durand"], "{q}");
        }
    }

    #[test]
    fn telephone() {
        for q in ["06 12 34", "061234", "06.12.34", "06-12-34", "0612"] {
            assert_eq!(found(q), ["Léa Martin"], "{q}");
        }
        // Les chiffres se suivent : « 06 34 » n'est pas dans le numéro.
        assert!(found("06 34").is_empty());
    }

    #[test]
    fn nom_et_telephone_meles() {
        assert_eq!(found("martin 0612"), ["Léa Martin"]);
        assert_eq!(found("martin 06.12"), ["Léa Martin"]);
    }

    #[test]
    fn telephone_fixe() {
        let mut p = Patient::new(
            "Kerjean",
            "Yann",
            NaiveDate::from_ymd_opt(1980, 5, 2).unwrap(),
        );
        p.phone = "02 98 11 22 33".into();
        assert!(SearchQuery::parse("0298").matches(&p));
        assert!(SearchQuery::parse("yann 02.98").matches(&p));
    }

    #[test]
    fn accents_et_majuscules_ignores() {
        for q in ["léo", "LEO"] {
            assert_eq!(found(q), ["Leo Martin"], "{q}");
        }
        for q in ["helene dupre", "dupre helene", "HÉLÈNE", "dupré", "HELENE"] {
            assert_eq!(found(q), ["Hélène Dupré"], "{q}");
        }
        assert_eq!(found("loeuillet francois"), ["François Lœuillet"]);
        assert_eq!(found("anais"), ["Anaïs D'Almeida"]);
    }

    #[test]
    fn tous_les_mots_doivent_correspondre() {
        assert!(found("martin bernard").is_empty());
        assert_eq!(found("martin martin").len(), 3);
    }

    #[test]
    fn pas_de_jokers() {
        assert!(found("le*").is_empty());
        assert!(found("mart?n").is_empty());
    }

    /// SC-002 : 5 000 patients filtrés en moins de 100 ms à chaque frappe.
    #[test]
    fn recherche_rapide_sur_5000_patients() {
        let birth = NaiveDate::from_ymd_opt(1990, 1, 1).unwrap();
        let families = ["Le Gall", "Martin", "Lœuillet", "D'Almeida", "Kerbellec"];
        let firsts = ["Léa", "Hélène", "François", "Jean-Pierre", "Océane"];
        let patients: Vec<Patient> = (0..5_000)
            .map(|i| {
                let mut p = Patient::new(
                    &format!("{} {i}", families[i % families.len()]),
                    firsts[(i / 5) % firsts.len()],
                    birth,
                );
                p.mobile_phone = format!("06 {:02} {:02} 00 00", i % 100, i / 100);
                p
            })
            .collect();
        for typed in [
            "m",
            "ma",
            "mar",
            "martin le",
            "lea martin",
            "06 12",
            "gall jean",
            "zzz",
        ] {
            // Le meilleur de trois essais : on mesure le coût du filtrage, pas
            // la charge de la machine (les autres tests tournent en parallèle).
            let elapsed = (0..3)
                .map(|_| {
                    let start = std::time::Instant::now();
                    let query = SearchQuery::parse(typed);
                    let count = patients.iter().filter(|p| query.matches(p)).count();
                    std::hint::black_box(count);
                    start.elapsed()
                })
                .min()
                .unwrap();
            assert!(elapsed.as_millis() < 100, "« {typed} » : {elapsed:?}");
        }
    }

    #[test]
    fn un_mot_ne_chevauche_pas_deux_champs() {
        // « léa » + « martin » collés ne forment pas un mot du patient.
        assert!(found("leamartin").is_empty());
    }
}

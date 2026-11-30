//! Outils de comparaison de textes : sans majuscules, sans accents, mot par mot.
//!
//! Servent au regroupement des motifs (tableau de bord), au CSV anonymisé, à la
//! confirmation de suppression d'un patient et à la recherche de patients.

/// Texte replié : en minuscules, sans accents ni espaces en trop.
/// « Lombalgie  aiguë » et « lombalgie aigue » donnent la même clé, comme
/// « Lœuillet » et « loeuillet », ou « Muñoz » et « munoz ».
pub fn fold(s: &str) -> String {
    let mut lower = String::with_capacity(s.len());
    // `to_lowercase` d'abord : É devient é, Œ devient œ, et la table de
    // `push_folded` n'a besoin que des minuscules.
    for ch in s.to_lowercase().chars() {
        push_folded(&mut lower, ch);
    }
    lower.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Ajoute à `out` une lettre minuscule sans son accent. Les ligatures donnent
/// deux lettres : c'est pourquoi on ajoute à une `String` au lieu de renvoyer
/// un `char`.
fn push_folded(out: &mut String, ch: char) {
    match ch {
        'œ' => out.push_str("oe"),
        'æ' => out.push_str("ae"),
        'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => out.push('a'),
        'é' | 'è' | 'ê' | 'ë' => out.push('e'),
        'î' | 'ï' | 'í' | 'ì' => out.push('i'),
        'ô' | 'ö' | 'ó' | 'ò' | 'õ' => out.push('o'),
        'ù' | 'û' | 'ü' | 'ú' => out.push('u'),
        'ç' => out.push('c'),
        'ñ' => out.push('n'),
        'ÿ' | 'ý' => out.push('y'),
        other => out.push(other),
    }
}

/// Un séparateur de mots : espace, apostrophe (droite ou typographique), tiret.
fn is_separator(ch: char) -> bool {
    ch.is_whitespace() || matches!(ch, '\'' | '’' | '-')
}

/// Ajoute à `out` le texte replié, chaque séparateur devenu une espace.
/// Rapide (aucune allocation intermédiaire) : la recherche l'appelle pour
/// chaque patient à chaque frappe. Les espaces ne sont pas réduites, ce qui ne
/// gêne pas une recherche de mots, qui n'en contiennent jamais.
pub fn push_searchable(out: &mut String, s: &str) {
    for ch in s.chars() {
        if is_separator(ch) {
            out.push(' ');
        } else {
            // Une majuscule peut donner plusieurs minuscules (rare) : d'où la
            // boucle.
            for lower in ch.to_lowercase() {
                push_folded(out, lower);
            }
        }
    }
}

/// Les mots d'un texte, repliés. L'apostrophe (droite ou typographique) et le
/// tiret séparent les mots : « D'Almeida » donne `["d", "almeida"]`.
pub fn words(s: &str) -> Vec<String> {
    fold(s)
        // `split` accepte une fonction : on coupe sur chaque caractère pour
        // lequel elle renvoie `true`.
        .split(is_separator)
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Les seuls chiffres d'un texte : « 06.12 34-56 » donne « 06123456 ».
pub fn digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

/// Le début d'un texte, pour l'afficher sur une ligne (en-tête du dossier).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excerpt {
    pub text: String,
    /// Une partie du texte n'est pas montrée (texte coupé ou autres lignes) :
    /// `text` finit alors par « … ».
    pub truncated: bool,
}

/// La première ligne non vide de `s`, limitée à `max_chars` caractères
/// (« … » compris). Si le texte est plus long, ou s'il a d'autres lignes
/// non vides, l'extrait finit par « … ». On compte des caractères, pas des
/// octets : un « é » compte pour un, et n'est jamais coupé en deux.
pub fn excerpt(s: &str, max_chars: usize) -> Excerpt {
    let mut lines = s.lines().map(str::trim).filter(|l| !l.is_empty());
    let Some(first) = lines.next() else {
        return Excerpt {
            text: String::new(),
            truncated: false,
        };
    };
    let more_lines = lines.next().is_some();
    let too_long = first.chars().count() > max_chars;
    if !too_long && !more_lines {
        return Excerpt {
            text: first.to_string(),
            truncated: false,
        };
    }
    let kept: String = if too_long {
        // On garde de quoi loger « … » dans la limite.
        first.chars().take(max_chars.saturating_sub(1)).collect()
    } else {
        first.to_string()
    };
    Excerpt {
        text: format!("{}…", kept.trim_end()),
        truncated: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ex(s: &str, max: usize) -> (String, bool) {
        let e = excerpt(s, max);
        (e.text, e.truncated)
    }

    #[test]
    fn extrait_d_un_texte() {
        // Vide, ou seulement des blancs : rien.
        assert_eq!(ex("", 10), (String::new(), false));
        assert_eq!(ex("  \n \n", 10), (String::new(), false));
        // Ligne courte : telle quelle, sans blancs autour.
        assert_eq!(ex("  Allergie  ", 10), ("Allergie".into(), false));
        // Pile à la limite : pas coupée.
        assert_eq!(ex("abcdefghij", 10), ("abcdefghij".into(), false));
        // Un caractère de trop : coupée, « … » compris dans la limite.
        assert_eq!(ex("abcdefghijk", 10), ("abcdefghi…".into(), true));
        // Première ligne courte, d'autres lignes : « … ».
        assert_eq!(ex("Allergie\nAsthme", 60), ("Allergie…".into(), true));
        // Lignes vides en tête (import LibreOsteo).
        assert_eq!(ex("\n\nAllergie", 60), ("Allergie".into(), false));
        assert_eq!(ex("Allergie\n\n  \n", 60), ("Allergie".into(), false));
    }

    #[test]
    fn extrait_sans_couper_de_caractere_ni_finir_par_un_blanc() {
        // Des accents : on compte des caractères, pas des octets.
        assert_eq!(ex("éééééé", 4), ("ééé…".into(), true));
        assert_eq!(ex("œuf", 3), ("œuf".into(), false));
        // L'espace avant « … » est retiré.
        assert_eq!(ex("Allergie à l'iode", 10), ("Allergie…".into(), true));
    }

    #[test]
    fn repli_des_motifs() {
        assert_eq!(fold("  Lombalgie   aiguë "), "lombalgie aigue");
        assert_eq!(fold("HÉLÈNE"), "helene");
    }

    #[test]
    fn repli_des_lettres_europeennes_et_ligatures() {
        assert_eq!(fold("Lœuillet"), "loeuillet");
        assert_eq!(fold("Æsa"), "aesa");
        assert_eq!(fold("Muñoz"), "munoz");
        assert_eq!(
            fold("Álvarez Íñigo Ólafur Úrsula"),
            "alvarez inigo olafur ursula"
        );
        assert_eq!(fold("João Simões"), "joao simoes");
        assert_eq!(fold("Ångström"), "angstrom");
    }

    #[test]
    fn decoupage_en_mots() {
        assert_eq!(words("D'Almeida"), ["d", "almeida"]);
        assert_eq!(words("D’Almeida"), ["d", "almeida"]);
        assert_eq!(words("Jean-Pierre"), ["jean", "pierre"]);
        assert_eq!(words(" Le  Gall "), ["le", "gall"]);
        assert!(words("  ").is_empty());
        assert!(words(" - ' ").is_empty());
    }

    #[test]
    fn texte_cherchable() {
        let mut out = String::new();
        push_searchable(&mut out, "D'Almeida-LŒUILLET Hélène");
        assert_eq!(out, "d almeida loeuillet helene");
    }

    #[test]
    fn chiffres_seuls() {
        assert_eq!(digits("06.12 34-56"), "06123456");
        assert_eq!(digits("martin"), "");
    }
}

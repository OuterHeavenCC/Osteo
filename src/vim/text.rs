//! Positions dans un texte, en décalages d'octets.
//!
//! Toutes les fonctions prennent un `&str` et une position en octets qui
//! tombe toujours au début d'un caractère (jamais au milieu d'un « é »).
//! Les lignes sont séparées par `\n`.

/// Début du caractère suivant (ou la fin du texte).
pub fn next_char(s: &str, i: usize) -> usize {
    match s[i..].chars().next() {
        Some(c) => i + c.len_utf8(),
        None => s.len(),
    }
}

/// Début du caractère précédent (ou 0).
pub fn prev_char(s: &str, i: usize) -> usize {
    match s[..i].chars().next_back() {
        Some(c) => i - c.len_utf8(),
        None => 0,
    }
}

/// Le caractère qui commence à `i`.
pub fn char_at(s: &str, i: usize) -> Option<char> {
    s.get(i..)?.chars().next()
}

/// Début de la ligne qui contient `i`.
pub fn line_start(s: &str, i: usize) -> usize {
    s[..i].rfind('\n').map_or(0, |p| p + 1)
}

/// Fin de la ligne qui contient `i` : la position du `\n`, ou la fin du texte.
pub fn line_end(s: &str, i: usize) -> usize {
    s[i..].find('\n').map_or(s.len(), |p| i + p)
}

/// Vrai si la ligne qui contient `i` est vide.
pub fn line_is_empty(s: &str, i: usize) -> bool {
    line_start(s, i) == line_end(s, i)
}

/// Numéro de ligne (à partir de 0) et colonne en octets.
pub fn line_col(s: &str, i: usize) -> (usize, usize) {
    let line = s[..i].matches('\n').count();
    (line, i - line_start(s, i))
}

/// Décalage du début de la ligne `line` (la dernière si elle n'existe pas).
pub fn line_offset(s: &str, line: usize) -> usize {
    let mut start = 0;
    for _ in 0..line {
        match s[start..].find('\n') {
            Some(p) => start += p + 1,
            None => return line_start(s, s.len()),
        }
    }
    start
}

/// Nombre de lignes (un texte vide a une ligne).
pub fn line_count(s: &str) -> usize {
    s.matches('\n').count() + 1
}

/// Position d'une `(ligne, colonne en octets)` d'Iced, bornée au texte.
pub fn offset_of(s: &str, line: usize, col: usize) -> usize {
    let start = line_offset(s, line);
    let end = line_end(s, start);
    let mut i = (start + col).min(end);
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Dernier caractère de la ligne (son début), ou le début si elle est vide.
/// C'est la position la plus à droite permise en mode Normal.
pub fn last_char(s: &str, i: usize) -> usize {
    let start = line_start(s, i);
    let end = line_end(s, i);
    if start == end {
        start
    } else {
        prev_char(s, end)
    }
}

/// Borne `i` à une position permise en mode Normal (sur un caractère).
pub fn clamp_normal(s: &str, i: usize) -> usize {
    i.min(last_char(s, i))
}

/// Premier caractère non blanc de la ligne (ou la fin de la ligne).
pub fn first_non_blank(s: &str, i: usize) -> usize {
    let start = line_start(s, i);
    let end = line_end(s, i);
    s[start..end]
        .char_indices()
        .find(|(_, c)| !is_blank(*c))
        .map_or(end, |(p, _)| start + p)
}

/// Colonne en caractères depuis le début de la ligne.
pub fn char_col(s: &str, i: usize) -> usize {
    s[line_start(s, i)..i].chars().count()
}

/// Position à la colonne `col` (en caractères) de la ligne qui commence à
/// `start`, sans dépasser `last` (dernier caractère ou fin de ligne).
pub fn at_char_col(s: &str, start: usize, col: usize, past_end: bool) -> usize {
    let end = line_end(s, start);
    let limit = if past_end { end } else { last_char(s, start) };
    s[start..end]
        .char_indices()
        .nth(col)
        .map_or(limit, |(p, _)| start + p)
        .min(limit)
}

/// Espace ou tabulation (pas le retour à la ligne).
pub fn is_blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// Classe d'un caractère pour les mots de Vim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Espace, tabulation ou retour à la ligne.
    Space,
    /// Lettre (accents compris), chiffre ou `_`.
    Word,
    /// Tout le reste (ponctuation).
    Punct,
}

/// Classe d'un caractère ; `big` : les « MOTS » ne distinguent que
/// l'espace du reste.
pub fn class(c: char, big: bool) -> Class {
    if c.is_whitespace() {
        Class::Space
    } else if big || c.is_alphanumeric() || c == '_' {
        Class::Word
    } else {
        Class::Punct
    }
}

/// Le plus petit remplacement qui transforme `old` en `new` : la plage
/// de `old` à remplacer et le texte qui la remplace.
pub fn diff(old: &str, new: &str) -> Option<(std::ops::Range<usize>, String)> {
    if old == new {
        return None;
    }
    let mut prefix = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(prefix) || !new.is_char_boundary(prefix) {
        prefix -= 1;
    }
    let max_suffix = old.len().min(new.len()) - prefix;
    let mut suffix = old
        .bytes()
        .rev()
        .zip(new.bytes().rev())
        .take(max_suffix)
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(old.len() - suffix) || !new.is_char_boundary(new.len() - suffix) {
        suffix -= 1;
    }
    Some((
        prefix..old.len() - suffix,
        new[prefix..new.len() - suffix].to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caracteres_accentues() {
        let s = "éœa";
        assert_eq!(next_char(s, 0), 2);
        assert_eq!(next_char(s, 2), 4);
        assert_eq!(prev_char(s, 4), 2);
        assert_eq!(prev_char(s, 0), 0);
        assert_eq!(char_at(s, 2), Some('œ'));
        assert_eq!(char_at(s, 5), None);
    }

    #[test]
    fn lignes() {
        let s = "ab\n\ncd";
        assert_eq!(line_start(s, 5), 4);
        assert_eq!(line_end(s, 0), 2);
        assert_eq!(line_end(s, 4), 6);
        assert!(line_is_empty(s, 3));
        assert_eq!(line_col(s, 5), (2, 1));
        assert_eq!(line_offset(s, 2), 4);
        assert_eq!(line_offset(s, 9), 4);
        assert_eq!(line_count(s), 3);
        assert_eq!(offset_of(s, 2, 9), 6);
        assert_eq!(last_char(s, 0), 1);
        assert_eq!(last_char(s, 3), 3);
        assert_eq!(clamp_normal(s, 2), 1);
    }

    #[test]
    fn colonne_au_milieu_d_un_caractere() {
        // Une colonne Iced ne tombe jamais au milieu, mais on reste prudent.
        assert_eq!(offset_of("é", 0, 1), 0);
    }

    #[test]
    fn premier_non_blanc_et_colonnes() {
        let s = "  été\nx";
        assert_eq!(first_non_blank(s, 0), 2);
        assert_eq!(char_col(s, 4), 3);
        assert_eq!(at_char_col(s, 0, 3, false), 4);
        assert_eq!(at_char_col(s, 0, 99, false), 5);
        assert_eq!(at_char_col(s, 0, 99, true), 7);
        assert_eq!(first_non_blank("   ", 0), 3);
    }

    #[test]
    fn classes() {
        assert_eq!(class('é', false), Class::Word);
        assert_eq!(class('_', false), Class::Word);
        assert_eq!(class('[', false), Class::Punct);
        assert_eq!(class('[', true), Class::Word);
        assert_eq!(class('\n', true), Class::Space);
    }

    #[test]
    fn plus_petit_remplacement() {
        assert_eq!(diff("abc", "abc"), None);
        assert_eq!(diff("abc", "aXc"), Some((1..2, "X".into())));
        assert_eq!(diff("aaa", "aa"), Some((2..3, String::new())));
        assert_eq!(diff("é", "è"), Some((0..2, "è".into())));
        assert_eq!(diff("", "x"), Some((0..0, "x".into())));
    }
}

//! Les objets de texte : `iw`, `aw`, `ip`, `i(`, `a"`…

use std::ops::Range;

use super::motion::{matching_close, matching_open};
use super::parse::{Object, ObjectKind};
use super::text::*;

/// La plage d'un objet, et s'il porte sur des lignes entières (`ip`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub linewise: bool,
}

fn chars(range: Range<usize>) -> Option<Span> {
    Some(Span {
        range,
        linewise: false,
    })
}

/// La plage de l'objet autour du curseur. `None` : pas d'objet (pas de
/// parenthèse autour du curseur, texte vide…).
pub fn find(s: &str, cursor: usize, object: Object) -> Option<Span> {
    match object.kind {
        ObjectKind::Word(big) => word(s, cursor, big, object.around),
        ObjectKind::Sentence => sentence(s, cursor, object.around),
        ObjectKind::Paragraph => paragraph(s, cursor, object.around),
        ObjectKind::Pair(open, close) => pair(s, cursor, open, close, object.around),
        ObjectKind::Quote(q) => quote(s, cursor, q, object.around),
    }
}

/// Classe sur la ligne : le retour à la ligne n'en fait pas partie.
fn line_class(c: char, big: bool) -> Option<Class> {
    (c != '\n').then(|| class(c, big))
}

/// Étend `[start, end)` tant que les caractères ont la classe `cls`, sans
/// quitter la ligne.
fn run(s: &str, at: usize, cls: Class, big: bool) -> Range<usize> {
    let mut start = at;
    while start > 0 {
        let p = prev_char(s, start);
        if char_at(s, p).and_then(|c| line_class(c, big)) != Some(cls) {
            break;
        }
        start = p;
    }
    let mut end = at;
    while let Some(c) = char_at(s, end) {
        if line_class(c, big) != Some(cls) {
            break;
        }
        end = next_char(s, end);
    }
    start..end
}

/// `iw`, `aw`, `iW`, `aW`.
fn word(s: &str, cursor: usize, big: bool, around: bool) -> Option<Span> {
    let c = char_at(s, cursor).filter(|c| *c != '\n')?;
    let cls = class(c, big);
    let here = run(s, cursor, cls, big);
    if !around {
        return chars(here);
    }
    let next_class = |p: usize| char_at(s, p).and_then(|c| line_class(c, big));
    if cls == Class::Space {
        // Sur des blancs : les blancs puis le mot qui suit.
        let end = match next_class(here.end) {
            Some(k) => run(s, here.end, k, big).end,
            None => here.end,
        };
        return chars(here.start..end);
    }
    // Sur un mot : le mot et les blancs qui suivent, sinon ceux qui précèdent.
    if next_class(here.end) == Some(Class::Space) {
        return chars(here.start..run(s, here.end, Class::Space, big).end);
    }
    let before = prev_char(s, here.start);
    if here.start > 0 && next_class(before) == Some(Class::Space) {
        let start = run(s, before, Class::Space, big).start;
        // Pas les blancs d'indentation en début de ligne.
        if start != line_start(s, here.start) {
            return chars(start..here.end);
        }
    }
    chars(here)
}

/// `is`, `as` : une phrase se termine par `.`, `!` ou `?` suivi d'un blanc
/// ou de la fin de la ligne ; elle ne sort pas du paragraphe.
fn sentence(s: &str, cursor: usize, around: bool) -> Option<Span> {
    if line_is_empty(s, cursor) {
        return None;
    }
    let (para_start, para_end) = paragraph_bounds(s, cursor);
    let text = &s[para_start..para_end];
    // Débuts de phrases dans le paragraphe.
    let mut starts = vec![0];
    let mut chars_iter = text.char_indices().peekable();
    while let Some((p, c)) = chars_iter.next() {
        if matches!(c, '.' | '!' | '?') {
            let mut q = p + c.len_utf8();
            // Fermants éventuels : « ) », « " »…
            while let Some(&(r, d)) = chars_iter.peek() {
                if matches!(d, ')' | ']' | '"' | '\'' | '»') {
                    q = r + d.len_utf8();
                    chars_iter.next();
                } else {
                    break;
                }
            }
            let next = text[q..].chars().next();
            if next.is_none_or(char::is_whitespace) {
                // Le début suivant est après les blancs.
                let rest = &text[q..];
                let skip = rest.len() - rest.trim_start().len();
                if q + skip < text.len() {
                    starts.push(q + skip);
                }
            }
        }
    }
    let rel = cursor - para_start;
    let i = starts.iter().rposition(|&st| st <= rel).unwrap_or(0);
    let start = starts[i];
    let next = starts.get(i + 1).copied().unwrap_or(text.len());
    // La phrase s'arrête avant les blancs qui la suivent.
    let body_end = start + text[start..next].trim_end().len();
    let end = if around { next } else { body_end };
    chars(para_start + start..para_start + end)
}

/// Début et fin (sans le dernier `\n`) du paragraphe qui contient `i`.
fn paragraph_bounds(s: &str, i: usize) -> (usize, usize) {
    let mut start = line_start(s, i);
    while start > 0 {
        let prev = line_start(s, start - 1);
        if line_is_empty(s, prev) {
            break;
        }
        start = prev;
    }
    let mut end = line_end(s, i);
    while end < s.len() {
        let next = end + 1;
        if line_is_empty(s, next) {
            break;
        }
        end = line_end(s, next);
    }
    (start, end)
}

/// Les lignes (début, fin après le `\n` ou fin du texte) du bloc de lignes
/// de même nature (vides ou non) qui contient `i`.
fn line_block(s: &str, i: usize) -> Range<usize> {
    let empty = line_is_empty(s, i);
    let mut start = line_start(s, i);
    while start > 0 {
        let prev = line_start(s, start - 1);
        if line_is_empty(s, prev) != empty {
            break;
        }
        start = prev;
    }
    let mut end = line_end(s, i);
    while end < s.len() {
        let next = end + 1;
        if line_is_empty(s, next) != empty {
            break;
        }
        end = line_end(s, next);
    }
    start..(end + 1).min(s.len())
}

/// `ip`, `ap`.
fn paragraph(s: &str, cursor: usize, around: bool) -> Option<Span> {
    let block = line_block(s, cursor);
    let mut range = block.clone();
    if around {
        if block.end < s.len() {
            // Le bloc qui suit (lignes vides après un paragraphe).
            range.end = line_block(s, block.end).end;
        } else if block.start > 0 {
            // Rien après : on prend les lignes vides qui précèdent.
            range.start = line_block(s, block.start - 1).start;
        }
    }
    Some(Span {
        range,
        linewise: true,
    })
}

/// `i(`, `a(`, `i[`… : la paire la plus proche qui entoure le curseur.
fn pair(s: &str, cursor: usize, open: char, close: char, around: bool) -> Option<Span> {
    let at = char_at(s, cursor);
    // Sur l'ouvrant : c'est lui ; ailleurs (fermant compris) : on remonte.
    let start = if at == Some(open) {
        cursor
    } else {
        matching_open(s, cursor, open, close)?
    };
    let from = next_char(s, start);
    let end = matching_close(s, from, open, close)?;
    if around {
        return chars(start..next_char(s, end));
    }
    let mut inner = from..end;
    // Bloc sur plusieurs lignes : garder les lignes des délimiteurs.
    if char_at(s, inner.start) == Some('\n') {
        inner.start += 1;
        let close_line = line_start(s, end);
        if inner.start <= close_line && s[close_line..end].trim().is_empty() {
            inner.end = close_line;
        }
    }
    chars(inner.start..inner.end.max(inner.start))
}

/// `i"`, `a"` : sur la ligne du curseur.
fn quote(s: &str, cursor: usize, q: char, around: bool) -> Option<Span> {
    let ls = line_start(s, cursor);
    let le = line_end(s, cursor);
    let quotes: Vec<usize> = s[ls..le]
        .char_indices()
        .filter(|(_, c)| *c == q)
        .map(|(p, _)| ls + p)
        .collect();
    // Les guillemets vont par paires dans l'ordre de la ligne.
    let pairs = || quotes.as_chunks::<2>().0.iter().map(|&[o, c]| (o, c));
    let (open, close) = pairs()
        .find(|&(o, c)| o <= cursor && cursor <= c)
        // Curseur avant toute paire : la première paire qui suit.
        .or_else(|| pairs().find(|&(o, _)| o > cursor))?;
    if !around {
        return chars(next_char(s, open)..close);
    }
    let end = next_char(s, close);
    let trailing = s[end..le].len() - s[end..le].trim_start_matches(is_blank).len();
    if trailing > 0 {
        return chars(open..end + trailing);
    }
    let leading = s[ls..open].len() - s[ls..open].trim_end_matches(is_blank).len();
    chars(open - leading..end)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// « tex|te » + objet → le texte avec la plage entre crochets « ⟦ ⟧ ».
    fn obj(marked: &str, around: bool, kind: ObjectKind) -> String {
        let cursor = marked.find('|').unwrap();
        let s = marked.replacen('|', "", 1);
        match find(&s, cursor, Object { around, kind }) {
            Some(span) => format!(
                "{}⟦{}⟧{}",
                &s[..span.range.start],
                &s[span.range.clone()],
                &s[span.range.end..]
            ),
            None => "aucun".into(),
        }
    }

    const W: ObjectKind = ObjectKind::Word(false);
    const BIGW: ObjectKind = ObjectKind::Word(true);
    const PAREN: ObjectKind = ObjectKind::Pair('(', ')');
    const BRACKET: ObjectKind = ObjectKind::Pair('[', ']');
    const BRACE: ObjectKind = ObjectKind::Pair('{', '}');

    #[test]
    fn mots() {
        assert_eq!(obj("un d|eux trois", false, W), "un ⟦deux⟧ trois");
        assert_eq!(obj("un d|eux trois", true, W), "un ⟦deux ⟧trois");
        // Dernier mot de la ligne : les blancs qui précèdent.
        assert_eq!(obj("un tr|ois\nx", true, W), "un⟦ trois⟧\nx");
        // Sur un blanc : les blancs et le mot suivant.
        assert_eq!(obj("un|  deux", true, W), "un⟦  deux⟧");
        assert_eq!(obj("un|  deux", false, W), "un⟦  ⟧deux");
        assert_eq!(obj("a,b|c,d", false, W), "a,⟦bc⟧,d");
        assert_eq!(obj("a,b|c,d e", false, BIGW), "⟦a,bc,d⟧ e");
        assert_eq!(obj("  |été", true, W), "  ⟦été⟧");
        assert_eq!(obj("|", false, W), "aucun");
    }

    #[test]
    fn phrases() {
        let s = "Une phrase. Deu|xième ici ! Fin";
        assert_eq!(
            obj(s, false, ObjectKind::Sentence),
            "Une phrase. ⟦Deuxième ici !⟧ Fin"
        );
        assert_eq!(
            obj(s, true, ObjectKind::Sentence),
            "Une phrase. ⟦Deuxième ici ! ⟧Fin"
        );
        assert_eq!(
            obj("U|n. Deux.", false, ObjectKind::Sentence),
            "⟦Un.⟧ Deux."
        );
    }

    #[test]
    fn paragraphes() {
        let s = "a\nb|b\n\nc\n";
        assert_eq!(obj(s, false, ObjectKind::Paragraph), "⟦a\nbb\n⟧\nc\n");
        assert_eq!(obj(s, true, ObjectKind::Paragraph), "⟦a\nbb\n\n⟧c\n");
        // Dernier paragraphe : les lignes vides qui précèdent.
        assert_eq!(obj("a\n\n\n|c", true, ObjectKind::Paragraph), "a\n⟦\n\nc⟧");
        assert_eq!(obj("a\n\n\n|c", false, ObjectKind::Paragraph), "a\n\n\n⟦c⟧");
        assert_eq!(obj("|", false, ObjectKind::Paragraph), "⟦⟧");
    }

    #[test]
    fn paires() {
        assert_eq!(
            obj("Douleur [lom|baire basse] x", false, BRACKET),
            "Douleur [⟦lombaire basse⟧] x"
        );
        assert_eq!(
            obj("Douleur [lom|baire basse] x", true, BRACKET),
            "Douleur ⟦[lombaire basse]⟧ x"
        );
        assert_eq!(obj("f(|a, (b), c)", false, PAREN), "f(⟦a, (b), c⟧)");
        assert_eq!(obj("f(a, (|b), c)", false, PAREN), "f(a, (⟦b⟧), c)");
        assert_eq!(obj("f(a, (b)|, c)", false, PAREN), "f(⟦a, (b), c⟧)");
        assert_eq!(obj("f|(a)", false, PAREN), "f(⟦a⟧)");
        assert_eq!(obj("f(a|)", true, PAREN), "f⟦(a)⟧");
        assert_eq!(obj("|sans", false, PAREN), "aucun");
        assert_eq!(obj("x {\n  |a\n} y", false, BRACE), "x {\n⟦  a\n⟧} y");
        assert_eq!(
            obj("x <a|b> y", false, ObjectKind::Pair('<', '>')),
            "x <⟦ab⟧> y"
        );
        assert_eq!(obj("()|", false, PAREN), "aucun");
        assert_eq!(obj("(|)", false, PAREN), "(⟦⟧)");
    }

    #[test]
    fn guillemets() {
        let q = ObjectKind::Quote('"');
        assert_eq!(
            obj("dit \"bon|jour\" puis", false, q),
            "dit \"⟦bonjour⟧\" puis"
        );
        assert_eq!(
            obj("dit \"bon|jour\" puis", true, q),
            "dit ⟦\"bonjour\" ⟧puis"
        );
        assert_eq!(obj("dit \"bon|jour\"", true, q), "dit⟦ \"bonjour\"⟧");
        assert_eq!(obj("|dit \"a\"", false, q), "dit \"⟦a⟧\"");
        assert_eq!(obj("\"a\" |b", false, q), "aucun");
        assert_eq!(obj("l'a|vant", false, ObjectKind::Quote('\'')), "aucun");
    }
}

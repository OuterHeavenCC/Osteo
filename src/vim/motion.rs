//! Les mouvements : où va le curseur, et comment un opérateur s'en sert.

use super::parse::{Find, Motion};
use super::text::*;

/// Où mène un mouvement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    pub pos: usize,
    /// Le caractère d'arrivée fait partie de la plage d'un opérateur (`e`,
    /// `$`, `f`).
    pub inclusive: bool,
    /// Le mouvement porte sur des lignes entières (`j`, `k`, `G`, `gg`).
    pub linewise: bool,
    /// Pour `j`/`k` : la colonne voulue, à conserver.
    pub want: Option<usize>,
}

/// Le contexte d'un mouvement.
pub struct Context {
    /// Nombre (au moins 1).
    pub count: usize,
    /// Un nombre a été tapé (`G` et `5G` diffèrent).
    pub has_count: bool,
    /// Le mouvement sert un opérateur : le curseur peut aller en fin de
    /// ligne (`dl` sur le dernier caractère), et `w` s'arrête en fin de ligne.
    pub for_operator: bool,
    /// Colonne voulue pour `j`/`k` (`usize::MAX` après `$`).
    pub want: Option<usize>,
    /// Dernière recherche `f`/`t`/`F`/`T`, pour `;` et `,`.
    pub last_find: Option<(Find, char)>,
}

fn reach(pos: usize, inclusive: bool) -> Option<Reach> {
    Some(Reach {
        pos,
        inclusive,
        linewise: false,
        want: None,
    })
}

/// Applique un mouvement. `None` : il n'y a pas de cible (`f` sans le
/// caractère, `%` sans délimiteur).
pub fn apply(s: &str, cursor: usize, motion: Motion, ctx: &Context) -> Option<Reach> {
    let n = ctx.count.max(1);
    match motion {
        Motion::Left => {
            let start = line_start(s, cursor);
            let mut p = cursor;
            for _ in 0..n {
                if p <= start {
                    break;
                }
                p = prev_char(s, p);
            }
            reach(p, false)
        }
        Motion::Right => {
            let limit = if ctx.for_operator {
                line_end(s, cursor)
            } else {
                last_char(s, cursor)
            };
            let mut p = cursor;
            for _ in 0..n {
                if p >= limit {
                    break;
                }
                p = next_char(s, p);
            }
            reach(p.min(limit.max(cursor)), false)
        }
        Motion::Down | Motion::Up => {
            let (line, _) = line_col(s, cursor);
            let last = line_count(s) - 1;
            let target = if motion == Motion::Down {
                (line + n).min(last)
            } else {
                line.saturating_sub(n)
            };
            let want = ctx.want.unwrap_or_else(|| char_col(s, cursor));
            let start = line_offset(s, target);
            Some(Reach {
                pos: at_char_col(s, start, want, false),
                inclusive: false,
                linewise: true,
                want: Some(want),
            })
        }
        Motion::WordStart(big) => Some(word_start(s, cursor, n, big, ctx.for_operator)),
        Motion::WordEnd(big) => {
            let mut p = cursor;
            for _ in 0..n {
                p = word_end(s, p, big);
            }
            reach(p, true)
        }
        Motion::WordBack(big) => {
            let mut p = cursor;
            for _ in 0..n {
                p = word_back(s, p, big);
            }
            reach(p, false)
        }
        Motion::LineStart => reach(line_start(s, cursor), false),
        Motion::FirstNonBlank => reach(first_non_blank(s, cursor), false),
        Motion::LineEnd => {
            // `3$` : fin de la ligne deux lignes plus bas.
            let (line, _) = line_col(s, cursor);
            let start = line_offset(s, line + n - 1);
            let end = line_end(s, start);
            let pos = if ctx.for_operator {
                end
            } else {
                last_char(s, start)
            };
            Some(Reach {
                pos,
                // La plage d'un opérateur s'arrête juste avant le `\n`.
                inclusive: false,
                linewise: false,
                want: Some(usize::MAX),
            })
        }
        Motion::FirstLine | Motion::LastLine => {
            let line = if ctx.has_count {
                n - 1
            } else if motion == Motion::FirstLine {
                0
            } else {
                line_count(s) - 1
            };
            let start = line_offset(s, line);
            Some(Reach {
                pos: first_non_blank(s, start).min(last_char(s, start).max(start)),
                inclusive: false,
                linewise: true,
                want: None,
            })
        }
        Motion::Find(kind, c) => find(s, cursor, kind, c, n),
        Motion::RepeatFind(reverse) => {
            let (kind, c) = ctx.last_find?;
            let kind = if reverse { reversed(kind) } else { kind };
            // `;` après `t` : ne pas rester collé au même caractère.
            let skip = match kind {
                Find::Till => char_at(s, next_char(s, cursor)) == Some(c),
                Find::BackTill => cursor > 0 && char_at(s, prev_char(s, cursor)) == Some(c),
                _ => false,
            };
            let from = if skip {
                match kind {
                    Find::Till => next_char(s, cursor),
                    _ => prev_char(s, cursor),
                }
            } else {
                cursor
            };
            find(s, from, kind, c, n)
        }
        Motion::ParagraphForward => {
            let mut p = cursor;
            for _ in 0..n {
                p = paragraph_forward(s, p);
            }
            reach(p, false)
        }
        Motion::ParagraphBack => {
            let mut p = cursor;
            for _ in 0..n {
                p = paragraph_back(s, p);
            }
            reach(p, false)
        }
        Motion::MatchPair => match_pair(s, cursor).and_then(|p| reach(p, true)),
    }
}

fn reversed(kind: Find) -> Find {
    match kind {
        Find::To => Find::BackTo,
        Find::Till => Find::BackTill,
        Find::BackTo => Find::To,
        Find::BackTill => Find::Till,
    }
}

/// `f`, `t`, `F`, `T` : sur la ligne seulement.
fn find(s: &str, cursor: usize, kind: Find, c: char, n: usize) -> Option<Reach> {
    let start = line_start(s, cursor);
    let end = line_end(s, cursor);
    match kind {
        Find::To | Find::Till => {
            let after = next_char(s, cursor).min(end);
            let mut hits = s[after..end]
                .char_indices()
                .filter(|(_, x)| *x == c)
                .map(|(p, _)| after + p);
            let hit = hits.nth(n - 1)?;
            let pos = if kind == Find::Till {
                prev_char(s, hit)
            } else {
                hit
            };
            reach(pos, true)
        }
        Find::BackTo | Find::BackTill => {
            let mut hits = s[start..cursor]
                .char_indices()
                .rev()
                .filter(|(_, x)| *x == c)
                .map(|(p, _)| start + p);
            let hit = hits.nth(n - 1)?;
            let pos = if kind == Find::BackTill {
                next_char(s, hit)
            } else {
                hit
            };
            reach(pos, false)
        }
    }
}

/// Classe du caractère à `i` (la fin du texte compte comme un espace).
fn class_at(s: &str, i: usize, big: bool) -> Class {
    char_at(s, i).map_or(Class::Space, |c| class(c, big))
}

/// `w` : début du mot suivant. Une ligne vide compte comme un mot.
fn word_start(s: &str, cursor: usize, n: usize, big: bool, for_operator: bool) -> Reach {
    let mut p = cursor;
    let mut last_from = cursor;
    for _ in 0..n {
        if p >= s.len() {
            break;
        }
        last_from = p;
        let cls = class_at(s, p, big);
        // Passer le mot courant.
        if cls != Class::Space {
            while p < s.len() && class_at(s, p, big) == cls {
                p = next_char(s, p);
            }
        }
        // Passer les blancs ; s'arrêter sur une ligne vide.
        while p < s.len() && class_at(s, p, big) == Class::Space {
            if char_at(s, p) == Some('\n') && line_is_empty(s, p + 1) {
                p += 1;
                break;
            }
            p = next_char(s, p);
        }
    }
    let mut pos = p;
    if for_operator {
        // `dw` sur le dernier mot d'une ligne ne mange pas le retour à la
        // ligne : on s'arrête en fin de la ligne de départ du dernier saut.
        let end = line_end(s, last_from);
        if pos > end {
            pos = end;
        }
    } else if pos >= s.len() {
        pos = clamp_normal(s, s.len());
    }
    Reach {
        pos,
        inclusive: false,
        linewise: false,
        want: None,
    }
}

/// `e` : fin du mot (en avançant d'au moins un caractère).
fn word_end(s: &str, cursor: usize, big: bool) -> usize {
    let mut p = next_char(s, cursor);
    while p < s.len() && class_at(s, p, big) == Class::Space {
        p = next_char(s, p);
    }
    if p >= s.len() {
        return clamp_normal(s, s.len()).max(cursor);
    }
    let cls = class_at(s, p, big);
    loop {
        let q = next_char(s, p);
        if q >= s.len() || class_at(s, q, big) != cls {
            return p;
        }
        p = q;
    }
}

/// `b` : début du mot (en reculant d'au moins un caractère).
fn word_back(s: &str, cursor: usize, big: bool) -> usize {
    if cursor == 0 {
        return 0;
    }
    let mut p = prev_char(s, cursor);
    while p > 0 && class_at(s, p, big) == Class::Space {
        // Une ligne vide est un mot.
        if char_at(s, p) == Some('\n') && p > 0 && char_at(s, p - 1) == Some('\n') {
            return p;
        }
        p = prev_char(s, p);
    }
    let cls = class_at(s, p, big);
    while p > 0 {
        let q = prev_char(s, p);
        if class_at(s, q, big) != cls {
            break;
        }
        p = q;
    }
    p
}

/// `}` : la prochaine ligne vide après un paragraphe, ou la fin du texte.
fn paragraph_forward(s: &str, cursor: usize) -> usize {
    let mut p = line_start(s, cursor);
    // Sortir des lignes vides où l'on se trouve.
    while p < s.len() && line_is_empty(s, p) {
        p = line_end(s, p) + 1;
    }
    while p < s.len() {
        if line_is_empty(s, p) {
            return p;
        }
        let end = line_end(s, p);
        if end >= s.len() {
            break;
        }
        p = end + 1;
    }
    clamp_normal(s, s.len())
}

/// `{` : la ligne vide précédente, ou le début du texte.
fn paragraph_back(s: &str, cursor: usize) -> usize {
    let mut p = line_start(s, cursor);
    while p > 0 && line_is_empty(s, p) {
        p = line_start(s, p - 1);
    }
    while p > 0 {
        p = line_start(s, p - 1);
        if line_is_empty(s, p) {
            return p;
        }
    }
    0
}

/// `%` : le délimiteur qui correspond au premier délimiteur trouvé à partir
/// du curseur, sur la ligne.
fn match_pair(s: &str, cursor: usize) -> Option<usize> {
    let end = line_end(s, cursor);
    let (at, c) = s[cursor..end]
        .char_indices()
        .find(|(_, c)| "()[]{}".contains(*c))
        .map(|(p, c)| (cursor + p, c))?;
    let (open, close, forward) = match c {
        '(' => ('(', ')', true),
        '[' => ('[', ']', true),
        '{' => ('{', '}', true),
        ')' => ('(', ')', false),
        ']' => ('[', ']', false),
        _ => ('{', '}', false),
    };
    if forward {
        matching_close(s, next_char(s, at), open, close)
    } else {
        matching_open(s, at, open, close)
    }
}

/// Le fermant qui correspond, en partant juste après un ouvrant.
pub fn matching_close(s: &str, from: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    for (p, c) in s[from..].char_indices() {
        if c == open {
            depth += 1;
        } else if c == close {
            if depth == 0 {
                return Some(from + p);
            }
            depth -= 1;
        }
    }
    None
}

/// L'ouvrant qui correspond, en partant juste avant `before` (exclu).
pub fn matching_open(s: &str, before: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    for (p, c) in s[..before].char_indices().rev() {
        if c == close {
            depth += 1;
        } else if c == open {
            if depth == 0 {
                return Some(p);
            }
            depth -= 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lit « tex|te » : le texte et la position du curseur.
    fn at(marked: &str) -> (String, usize) {
        let i = marked.find('|').expect("curseur");
        (marked.replacen('|', "", 1), i)
    }

    fn mv(marked: &str, motion: Motion, count: usize) -> String {
        let (s, c) = at(marked);
        let ctx = Context {
            count,
            has_count: count > 1,
            for_operator: false,
            want: None,
            last_find: None,
        };
        match apply(&s, c, motion, &ctx) {
            Some(r) => {
                let mut out = s.clone();
                out.insert(r.pos, '|');
                out
            }
            None => "aucune cible".into(),
        }
    }

    #[test]
    fn h_et_l_restent_sur_la_ligne() {
        assert_eq!(mv("ab\n|cd", Motion::Left, 1), "ab\n|cd");
        assert_eq!(mv("a|bé", Motion::Right, 5), "ab|é");
        assert_eq!(mv("é|té", Motion::Left, 1), "|été");
    }

    #[test]
    fn j_et_k_gardent_la_colonne() {
        assert_eq!(mv("ab|cd\nx\nefgh", Motion::Down, 1), "abcd\n|x\nefgh");
        assert_eq!(mv("ab|cd\nx\nefgh", Motion::Down, 2), "abcd\nx\nef|gh");
        assert_eq!(mv("abcd\n|x", Motion::Up, 9), "|abcd\nx");
        // Colonne voulue conservée de `abcd` à `efgh` en passant par `x`.
        let (s, c) = at("ab|cd\nx\nefgh");
        let ctx = |want| Context {
            count: 1,
            has_count: false,
            for_operator: false,
            want,
            last_find: None,
        };
        let r1 = apply(&s, c, Motion::Down, &ctx(None)).unwrap();
        let r2 = apply(&s, r1.pos, Motion::Down, &ctx(r1.want)).unwrap();
        assert_eq!(&s[r2.pos..], "gh");
    }

    #[test]
    fn mots() {
        assert_eq!(mv("|un deux", Motion::WordStart(false), 1), "un |deux");
        assert_eq!(mv("|un, deux", Motion::WordStart(false), 1), "un|, deux");
        assert_eq!(mv("|un, deux", Motion::WordStart(true), 1), "un, |deux");
        assert_eq!(
            mv("|un\n\ndeux", Motion::WordStart(false), 1),
            "un\n|\ndeux"
        );
        assert_eq!(mv("un |deux", Motion::WordStart(false), 1), "un deu|x");
        assert_eq!(mv("|été chaud", Motion::WordEnd(false), 1), "ét|é chaud");
        assert_eq!(mv("ét|é chaud", Motion::WordEnd(false), 1), "été chau|d");
        assert_eq!(mv("un, de|ux", Motion::WordBack(false), 1), "un, |deux");
        assert_eq!(mv("un, |deux", Motion::WordBack(true), 1), "|un, deux");
        assert_eq!(mv("a b c |d", Motion::WordBack(false), 2), "a |b c d");
    }

    #[test]
    fn debut_et_fin_de_ligne() {
        assert_eq!(mv("x\n  ab|c", Motion::LineStart, 1), "x\n|  abc");
        assert_eq!(mv("x\n  ab|c", Motion::FirstNonBlank, 1), "x\n  |abc");
        assert_eq!(mv("|abc\nde", Motion::LineEnd, 1), "ab|c\nde");
        assert_eq!(mv("|abc\nde", Motion::LineEnd, 2), "abc\nd|e");
    }

    #[test]
    fn premiere_et_derniere_ligne() {
        assert_eq!(mv("a\nb\n  |c", Motion::FirstLine, 1), "|a\nb\n  c");
        assert_eq!(mv("|a\nb\n  c", Motion::LastLine, 1), "a\nb\n  |c");
        assert_eq!(mv("|a\nb\n  c", Motion::LastLine, 2), "a\n|b\n  c");
        assert_eq!(mv("|a\nb", Motion::LastLine, 99), "a\n|b");
    }

    #[test]
    fn recherche_sur_la_ligne() {
        assert_eq!(mv("|abcabc", Motion::Find(Find::To, 'c'), 1), "ab|cabc");
        assert_eq!(mv("|abcabc", Motion::Find(Find::To, 'c'), 2), "abcab|c");
        assert_eq!(mv("|abcabc", Motion::Find(Find::Till, 'c'), 1), "a|bcabc");
        assert_eq!(mv("abcab|c", Motion::Find(Find::BackTo, 'a'), 1), "abc|abc");
        assert_eq!(
            mv("abcab|c", Motion::Find(Find::BackTill, 'a'), 1),
            "abca|bc"
        );
        assert_eq!(mv("|ab\nc", Motion::Find(Find::To, 'c'), 1), "aucune cible");
    }

    #[test]
    fn repeter_la_recherche() {
        let (s, c) = at("|a-b-c-d");
        let ctx = Context {
            count: 1,
            has_count: false,
            for_operator: false,
            want: None,
            last_find: Some((Find::Till, '-')),
        };
        let r = apply(&s, c, Motion::RepeatFind(false), &ctx).unwrap();
        // Comme Vim : `;` ne reste pas collé devant le même caractère.
        assert_eq!(r.pos, 2);
        let r = apply(&s, 2, Motion::RepeatFind(false), &ctx).unwrap();
        assert_eq!(r.pos, 4);
        let r = apply(&s, 6, Motion::RepeatFind(true), &ctx).unwrap();
        assert_eq!(r.pos, 4);
    }

    #[test]
    fn paragraphes() {
        let text = "a\nb\n\nc\n\n\nd";
        assert_eq!(
            mv(&format!("|{text}"), Motion::ParagraphForward, 1),
            "a\nb\n|\nc\n\n\nd"
        );
        assert_eq!(
            mv(&format!("|{text}"), Motion::ParagraphForward, 2),
            "a\nb\n\nc\n|\n\nd"
        );
        assert_eq!(
            mv(&format!("|{text}"), Motion::ParagraphForward, 9),
            "a\nb\n\nc\n\n\n|d"
        );
        assert_eq!(
            mv("a\nb\n\nc\n\n\n|d", Motion::ParagraphBack, 1),
            "a\nb\n\nc\n\n|\nd"
        );
        assert_eq!(mv("a\nb\n\n|c", Motion::ParagraphBack, 2), "|a\nb\n\nc");
    }

    #[test]
    fn delimiteur_correspondant() {
        assert_eq!(mv("|f(a, (b), c)", Motion::MatchPair, 1), "f(a, (b), c|)");
        assert_eq!(mv("f(a, (b), c|)", Motion::MatchPair, 1), "f|(a, (b), c)");
        assert_eq!(mv("|abc", Motion::MatchPair, 1), "aucune cible");
    }
}

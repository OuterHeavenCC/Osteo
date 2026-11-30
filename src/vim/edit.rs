//! Les modifications : opérateurs `d`/`c`/`y` sur une région, `x`, `r`,
//! `J`, `~`, collage.

use std::ops::Range;

use super::Register;
use super::parse::Operator;
use super::text::*;

/// Le texte d'une zone et la position du curseur (en octets).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buffer {
    pub text: String,
    pub cursor: usize,
    /// Ancre d'une sélection à la souris (mode Insertion), au sens d'Iced.
    pub selection: Option<usize>,
}

/// Une région sur laquelle agit un opérateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Region {
    /// Des caractères `[début, fin)`.
    Chars(Range<usize>),
    /// Des lignes entières : une position dans la première et une dans la
    /// dernière.
    Lines(usize, usize),
}

/// Ce que produit un opérateur.
pub struct Outcome {
    /// Le texte supprimé ou copié, pour le registre.
    pub register: Register,
    /// Vrai pour `c` : passer en Insertion.
    pub insert: bool,
}

/// Applique un opérateur. `None` : région vide, rien n'est fait (sauf pour
/// `c`, qui passe quand même en Insertion).
pub fn operate(
    buf: &mut Buffer,
    op: Operator,
    region: Region,
    keep_cursor: bool,
) -> Option<Outcome> {
    match region {
        Region::Chars(range) => {
            if range.is_empty() {
                return (op == Operator::Change).then(|| {
                    buf.cursor = range.start;
                    Outcome {
                        register: Register::default(),
                        insert: true,
                    }
                });
            }
            let register = Register {
                text: buf.text[range.clone()].to_string(),
                linewise: false,
            };
            match op {
                Operator::Yank => buf.cursor = clamp_normal(&buf.text, range.start),
                Operator::Delete => {
                    buf.text.replace_range(range.clone(), "");
                    buf.cursor = clamp_normal(&buf.text, range.start);
                }
                Operator::Change => {
                    buf.text.replace_range(range.clone(), "");
                    buf.cursor = range.start;
                }
            }
            Some(Outcome {
                register,
                insert: op == Operator::Change,
            })
        }
        Region::Lines(a, b) => {
            let s = &buf.text;
            let start = line_start(s, a.min(b));
            let end = line_end(s, a.max(b));
            let register = Register {
                text: format!("{}\n", &s[start..end]),
                linewise: true,
            };
            match op {
                Operator::Yank => {
                    if !keep_cursor && line_start(s, buf.cursor) != start {
                        buf.cursor = first_non_blank(s, start);
                    }
                    buf.cursor = clamp_normal(s, buf.cursor);
                }
                Operator::Delete => {
                    let len = s.len();
                    let range = if end < len {
                        start..end + 1
                    } else if start > 0 {
                        // Dernières lignes : on prend le `\n` qui précède.
                        start - 1..end
                    } else {
                        start..end
                    };
                    let at = range.start;
                    buf.text.replace_range(range, "");
                    let line = line_start(&buf.text, at.min(buf.text.len()));
                    buf.cursor = clamp_normal(&buf.text, first_non_blank(&buf.text, line));
                }
                Operator::Change => {
                    buf.text.replace_range(start..end, "");
                    buf.cursor = start;
                }
            }
            Some(Outcome {
                register,
                insert: op == Operator::Change,
            })
        }
    }
}

/// `x` (`back` = faux) ou `X` : `n` caractères, sans quitter la ligne.
pub fn delete_chars(buf: &Buffer, n: usize, back: bool) -> Option<Region> {
    let s = &buf.text;
    let cursor = buf.cursor;
    if back {
        let start = line_start(s, cursor);
        let mut p = cursor;
        for _ in 0..n {
            if p <= start {
                break;
            }
            p = prev_char(s, p);
        }
        (p < cursor).then_some(Region::Chars(p..cursor))
    } else {
        let end = line_end(s, cursor);
        let mut p = cursor;
        for _ in 0..n {
            if p >= end {
                break;
            }
            p = next_char(s, p);
        }
        (p > cursor).then_some(Region::Chars(cursor..p))
    }
}

/// `r` : remplace `n` caractères (il faut qu'ils existent sur la ligne).
pub fn replace(buf: &mut Buffer, c: char, n: usize) -> bool {
    let s = &buf.text;
    let end = line_end(s, buf.cursor);
    let available = s[buf.cursor..end].chars().count();
    if available < n || n == 0 {
        return false;
    }
    let stop = s[buf.cursor..end]
        .char_indices()
        .nth(n)
        .map_or(end, |(p, _)| buf.cursor + p);
    let replacement: String = std::iter::repeat_n(c, n).collect();
    let start = buf.cursor;
    buf.text.replace_range(start..stop, &replacement);
    buf.cursor = start + replacement.len() - c.len_utf8();
    true
}

/// `J` : joint `joins` fois la ligne suivante à la ligne courante.
pub fn join(buf: &mut Buffer, joins: usize) -> bool {
    let mut done = false;
    for _ in 0..joins {
        let s = &buf.text;
        let e = line_end(s, buf.cursor);
        if e >= s.len() {
            break;
        }
        let next_start = e + 1;
        let next_end = line_end(s, next_start);
        let next = &s[next_start..next_end];
        let trimmed = next.trim_start_matches(is_blank);
        let current = &s[line_start(s, e)..e];
        let sep = if trimmed.is_empty()
            || trimmed.starts_with(')')
            || current.is_empty()
            || current.ends_with(is_blank)
        {
            ""
        } else {
            " "
        };
        let cut = next_start + (next.len() - trimmed.len());
        buf.text.replace_range(e..cut, sep);
        buf.cursor = clamp_normal(&buf.text, e);
        done = true;
    }
    done
}

/// Inverse la casse d'un caractère (« ß » peut devenir « SS »).
fn toggle(c: char) -> String {
    if c.is_lowercase() {
        c.to_uppercase().collect()
    } else if c.is_uppercase() {
        c.to_lowercase().collect()
    } else {
        c.to_string()
    }
}

/// `~` sur une plage ; rend la nouvelle fin de la plage.
pub fn toggle_case(buf: &mut Buffer, range: Range<usize>) -> usize {
    let toggled: String = buf.text[range.clone()].chars().map(toggle).collect();
    let end = range.start + toggled.len();
    buf.text.replace_range(range, &toggled);
    end
}

/// `~` en mode Normal : `n` caractères à partir du curseur, sur la ligne.
pub fn toggle_case_normal(buf: &mut Buffer, n: usize) -> bool {
    let s = &buf.text;
    let end = line_end(s, buf.cursor);
    if buf.cursor >= end {
        return false;
    }
    let stop = s[buf.cursor..end]
        .char_indices()
        .nth(n)
        .map_or(end, |(p, _)| buf.cursor + p);
    let new_end = toggle_case(buf, buf.cursor..stop);
    buf.cursor = clamp_normal(&buf.text, new_end);
    true
}

/// `p` / `P` : colle le registre `count` fois.
pub fn paste(buf: &mut Buffer, register: &Register, before: bool, count: usize) -> bool {
    if register.text.is_empty() {
        return false;
    }
    let text = register.text.repeat(count.max(1));
    let s = &buf.text;
    if register.linewise {
        let body = if text.ends_with('\n') {
            text
        } else {
            format!("{text}\n")
        };
        let at = if before {
            line_start(s, buf.cursor)
        } else {
            let e = line_end(s, buf.cursor);
            if e == s.len() {
                // Pas de ligne après : on en crée une.
                let body = format!("\n{}", &body[..body.len() - 1]);
                buf.text.insert_str(e, &body);
                buf.cursor = clamp_normal(&buf.text, first_non_blank(&buf.text, e + 1));
                return true;
            }
            e + 1
        };
        buf.text.insert_str(at, &body);
        buf.cursor = clamp_normal(&buf.text, first_non_blank(&buf.text, at));
    } else {
        let at = if before || buf.cursor >= line_end(s, buf.cursor) {
            buf.cursor
        } else {
            next_char(s, buf.cursor)
        };
        buf.text.insert_str(at, &text);
        buf.cursor = prev_char(&buf.text, at + text.len());
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buf(marked: &str) -> Buffer {
        let cursor = marked.find('|').unwrap();
        Buffer {
            text: marked.replacen('|', "", 1),
            cursor,
            selection: None,
        }
    }

    fn show(b: &Buffer) -> String {
        let mut s = b.text.clone();
        s.insert(b.cursor, '|');
        s
    }

    #[test]
    fn supprimer_des_lignes() {
        let mut b = buf("a\nb|b\nc");
        let out = {
            let c = b.cursor;
            operate(&mut b, Operator::Delete, Region::Lines(c, c), false)
        }
        .unwrap();
        assert_eq!(show(&b), "a\n|c");
        assert_eq!(out.register.text, "bb\n");
        assert!(out.register.linewise);
        // Dernière ligne : le `\n` qui précède part avec elle.
        let mut b = buf("a\n  |c");
        {
            let c = b.cursor;
            operate(&mut b, Operator::Delete, Region::Lines(c, c), false)
        };
        assert_eq!(show(&b), "|a");
        // Changer des lignes garde une ligne vide.
        let mut b = buf("a\nb|b\nc");
        let out = {
            let c = b.cursor;
            operate(&mut b, Operator::Change, Region::Lines(c, c), false)
        }
        .unwrap();
        assert!(out.insert);
        assert_eq!(show(&b), "a\n|\nc");
    }

    #[test]
    fn x_et_grand_x() {
        let b = buf("a|bc");
        assert_eq!(delete_chars(&b, 9, false), Some(Region::Chars(1..3)));
        assert_eq!(delete_chars(&b, 9, true), Some(Region::Chars(0..1)));
        assert_eq!(delete_chars(&buf("|\nx"), 1, false), None);
    }

    #[test]
    fn remplacer() {
        let mut b = buf("|abc");
        assert!(replace(&mut b, 'é', 2));
        assert_eq!(show(&b), "é|éc");
        assert!(!replace(&mut b, 'x', 5));
    }

    #[test]
    fn joindre() {
        let mut b = buf("|un\n   deux\ntrois");
        assert!(join(&mut b, 2));
        assert_eq!(show(&b), "un deux| trois");
        let mut b = buf("|un\n");
        assert!(join(&mut b, 1));
        assert_eq!(show(&b), "u|n");
        let mut b = buf("|seul");
        assert!(!join(&mut b, 1));
    }

    #[test]
    fn casse() {
        let mut b = buf("|aBé!");
        assert!(toggle_case_normal(&mut b, 9));
        assert_eq!(show(&b), "AbÉ|!");
    }

    #[test]
    fn coller() {
        let chars = Register {
            text: "XY".into(),
            linewise: false,
        };
        let mut b = buf("a|b");
        paste(&mut b, &chars, false, 2);
        assert_eq!(show(&b), "abXYX|Y");
        let mut b = buf("a|b");
        paste(&mut b, &chars, true, 1);
        assert_eq!(show(&b), "aX|Yb");
        let lines = Register {
            text: "  L\n".into(),
            linewise: true,
        };
        let mut b = buf("a|b\nc");
        paste(&mut b, &lines, false, 1);
        assert_eq!(show(&b), "ab\n  |L\nc");
        let mut b = buf("a|b");
        paste(&mut b, &lines, false, 1);
        assert_eq!(show(&b), "ab\n  |L");
        let mut b = buf("a|b");
        paste(&mut b, &lines, true, 1);
        assert_eq!(show(&b), "  |L\nab");
    }
}

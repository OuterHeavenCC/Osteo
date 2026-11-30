//! Lecture des commandes du mode Normal et du mode Visuel.
//!
//! Les touches s'accumulent dans `Pending` ; à chaque touche on relit tout
//! le tampon : la commande est incomplète (on attend la suite), complète,
//! ou invalide (on oublie tout, sans rien modifier).

use super::VimKey;

/// Un opérateur qui s'applique à un mouvement ou à un objet de texte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Delete,
    Change,
    Yank,
}

/// Le genre de recherche sur la ligne (`f`, `t`, `F`, `T`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Find {
    /// `f` : jusqu'au caractère (inclus), vers la droite.
    To,
    /// `t` : juste avant le caractère, vers la droite.
    Till,
    /// `F` : jusqu'au caractère, vers la gauche.
    BackTo,
    /// `T` : juste après le caractère, vers la gauche.
    BackTill,
}

/// Un mouvement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Down,
    Up,
    /// `w` / `W` (`true` : MOT).
    WordStart(bool),
    /// `b` / `B`.
    WordBack(bool),
    /// `e` / `E`.
    WordEnd(bool),
    LineStart,
    FirstNonBlank,
    LineEnd,
    /// `gg` : première ligne (ou ligne `n`).
    FirstLine,
    /// `G` : dernière ligne (ou ligne `n`).
    LastLine,
    Find(Find, char),
    /// `;` (`false`) et `,` (`true` : sens inverse).
    RepeatFind(bool),
    ParagraphForward,
    ParagraphBack,
    /// `%`.
    MatchPair,
}

/// Un objet de texte (`iw`, `a(`…).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Object {
    /// `true` pour `a…` (autour), `false` pour `i…` (intérieur).
    pub around: bool,
    pub kind: ObjectKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    /// `w` / `W` (`true` : MOT).
    Word(bool),
    Sentence,
    Paragraph,
    /// Une paire de délimiteurs : ouvrant et fermant.
    Pair(char, char),
    /// Des guillemets : `"`, `'` ou `` ` ``.
    Quote(char),
}

/// La cible d'un opérateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Motion(Motion),
    Object(Object),
    /// `dd`, `cc`, `yy` : des lignes entières.
    Lines,
}

/// Où passer en Insertion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertAt {
    /// `i`
    Before,
    /// `a`
    After,
    /// `I`
    LineStart,
    /// `A`
    LineEnd,
    /// `o`
    LineBelow,
    /// `O`
    LineAbove,
}

/// Une commande complète. `count` vaut au moins 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Move(Motion),
    Operate(Operator, Target),
    Insert(InsertAt),
    /// `x` (`false`) ou `X` (`true`).
    DeleteChar(bool),
    /// `r` + caractère.
    Replace(char),
    /// `J`.
    Join,
    /// `~`.
    ToggleCase,
    /// `p` (`false`) ou `P` (`true` : avant).
    Paste(bool),
    Undo,
    Redo,
    /// `.`
    Repeat,
    /// `v` (`false`) ou `V` (`true`).
    Visual(bool),
    /// Mode Visuel : `o`, changer d'extrémité.
    SwapEnds,
    /// Mode Visuel : sélectionner un objet de texte.
    SelectObject(Object),
    /// Mode Visuel : un opérateur sur la sélection.
    VisualOperate(Operator),
}

/// Résultat de la lecture du tampon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parsed {
    Incomplete,
    Invalid,
    Complete(Command, usize),
}

/// Un compteur un peu fou (`99999dd`) ne doit pas faire tourner une boucle
/// pendant des heures : on le borne.
const MAX_COUNT: usize = 9_999;

/// Lit un nombre en tête (`3`, `12`) ; un `0` seul en tête n'en est pas un.
fn count(keys: &[VimKey]) -> (Option<usize>, &[VimKey]) {
    let mut n: Option<usize> = None;
    let mut rest = keys;
    while let Some(VimKey::Char(c)) = rest.first() {
        let Some(d) = c.to_digit(10) else { break };
        if d == 0 && n.is_none() {
            break;
        }
        n = Some((n.unwrap_or(0) * 10 + d as usize).min(MAX_COUNT));
        rest = &rest[1..];
    }
    (n, rest)
}

/// Lit un mouvement. `None` dans `Ok` : il manque des touches.
fn motion(keys: &[VimKey]) -> Result<Option<(Motion, usize)>, ()> {
    use Motion::*;
    let Some(first) = keys.first() else {
        return Ok(None);
    };
    let m = match first {
        VimKey::Char(c) => match c {
            'h' => Left,
            'l' | ' ' => Right,
            'j' => Down,
            'k' => Up,
            'w' => WordStart(false),
            'W' => WordStart(true),
            'b' => WordBack(false),
            'B' => WordBack(true),
            'e' => WordEnd(false),
            'E' => WordEnd(true),
            '0' => LineStart,
            '^' => FirstNonBlank,
            '$' => LineEnd,
            'G' => LastLine,
            ';' => RepeatFind(false),
            ',' => RepeatFind(true),
            '}' => ParagraphForward,
            '{' => ParagraphBack,
            '%' => MatchPair,
            'g' => {
                return match keys.get(1) {
                    None => Ok(None),
                    Some(VimKey::Char('g')) => Ok(Some((FirstLine, 2))),
                    Some(_) => Err(()),
                };
            }
            'f' | 't' | 'F' | 'T' => {
                // `self::` : `Find` seul désignerait la variante `Motion::Find`.
                let kind = match c {
                    'f' => self::Find::To,
                    't' => self::Find::Till,
                    'F' => self::Find::BackTo,
                    _ => self::Find::BackTill,
                };
                return match keys.get(1) {
                    None => Ok(None),
                    Some(VimKey::Char(target)) => Ok(Some((Motion::Find(kind, *target), 2))),
                    Some(_) => Err(()),
                };
            }
            _ => return Err(()),
        },
        VimKey::Left | VimKey::Backspace => Left,
        VimKey::Right => Right,
        VimKey::Down | VimKey::Enter => Down,
        VimKey::Up => Up,
        VimKey::Home => LineStart,
        VimKey::End => LineEnd,
        _ => return Err(()),
    };
    Ok(Some((m, 1)))
}

/// Lit un objet de texte après `i` ou `a`.
fn object(keys: &[VimKey]) -> Result<Option<Object>, ()> {
    let around = match keys.first() {
        None => return Ok(None),
        Some(VimKey::Char('i')) => false,
        Some(VimKey::Char('a')) => true,
        Some(_) => return Err(()),
    };
    let kind = match keys.get(1) {
        None => return Ok(None),
        Some(VimKey::Char(c)) => match c {
            'w' => ObjectKind::Word(false),
            'W' => ObjectKind::Word(true),
            's' => ObjectKind::Sentence,
            'p' => ObjectKind::Paragraph,
            '(' | ')' | 'b' => ObjectKind::Pair('(', ')'),
            '[' | ']' => ObjectKind::Pair('[', ']'),
            '{' | '}' | 'B' => ObjectKind::Pair('{', '}'),
            '<' | '>' => ObjectKind::Pair('<', '>'),
            '"' | '\'' | '`' => ObjectKind::Quote(*c),
            _ => return Err(()),
        },
        Some(_) => return Err(()),
    };
    Ok(Some(Object { around, kind }))
}

/// Lit le tampon du mode Normal.
pub fn normal(keys: &[VimKey]) -> Parsed {
    let (n1, rest) = count(keys);
    let n1v = n1.unwrap_or(1);
    let Some(first) = rest.first() else {
        return Parsed::Incomplete;
    };
    let simple = |command| Parsed::Complete(command, n1v);
    if let VimKey::Ctrl(c) = first {
        return match c {
            'r' => simple(Command::Redo),
            _ => Parsed::Invalid,
        };
    }
    if let VimKey::Char(c) = first {
        let op = match c {
            'd' => Some(Operator::Delete),
            'c' => Some(Operator::Change),
            'y' => Some(Operator::Yank),
            _ => None,
        };
        if let Some(op) = op {
            return operator(op, *c, n1, &rest[1..]);
        }
        let command = match c {
            'i' => Command::Insert(InsertAt::Before),
            'a' => Command::Insert(InsertAt::After),
            'I' => Command::Insert(InsertAt::LineStart),
            'A' => Command::Insert(InsertAt::LineEnd),
            'o' => Command::Insert(InsertAt::LineBelow),
            'O' => Command::Insert(InsertAt::LineAbove),
            'x' => Command::DeleteChar(false),
            'X' => Command::DeleteChar(true),
            'D' => Command::Operate(Operator::Delete, Target::Motion(Motion::LineEnd)),
            'C' => Command::Operate(Operator::Change, Target::Motion(Motion::LineEnd)),
            'Y' => Command::Operate(Operator::Yank, Target::Lines),
            's' => Command::Operate(Operator::Change, Target::Motion(Motion::Right)),
            'S' => Command::Operate(Operator::Change, Target::Lines),
            'J' => Command::Join,
            '~' => Command::ToggleCase,
            'p' => Command::Paste(false),
            'P' => Command::Paste(true),
            'u' => Command::Undo,
            '.' => Command::Repeat,
            'v' => Command::Visual(false),
            'V' => Command::Visual(true),
            'r' => {
                return match rest.get(1) {
                    None => Parsed::Incomplete,
                    Some(VimKey::Char(r)) => simple(Command::Replace(*r)),
                    Some(_) => Parsed::Invalid,
                };
            }
            _ => return motion_command(rest, n1v),
        };
        return if rest.len() == 1 {
            simple(command)
        } else {
            Parsed::Invalid
        };
    }
    motion_command(rest, n1v)
}

fn motion_command(rest: &[VimKey], n: usize) -> Parsed {
    match motion(rest) {
        Ok(None) => Parsed::Incomplete,
        Ok(Some((m, used))) if used == rest.len() => Parsed::Complete(Command::Move(m), n),
        _ => Parsed::Invalid,
    }
}

/// La suite d'un opérateur : `[n]` puis mouvement, objet, ou l'opérateur
/// répété (`dd`).
fn operator(op: Operator, letter: char, n1: Option<usize>, keys: &[VimKey]) -> Parsed {
    let (n2, rest) = count(keys);
    let n = (n1.unwrap_or(1) * n2.unwrap_or(1)).min(MAX_COUNT);
    let done = |target| Parsed::Complete(Command::Operate(op, target), n);
    match rest.first() {
        None => Parsed::Incomplete,
        Some(VimKey::Char(c)) if *c == letter => {
            if rest.len() == 1 {
                done(Target::Lines)
            } else {
                Parsed::Invalid
            }
        }
        Some(VimKey::Char('i' | 'a')) => match object(rest) {
            Ok(None) => Parsed::Incomplete,
            Ok(Some(o)) if rest.len() == 2 => done(Target::Object(o)),
            _ => Parsed::Invalid,
        },
        Some(_) => match motion(rest) {
            Ok(None) => Parsed::Incomplete,
            Ok(Some((m, used))) if used == rest.len() => done(Target::Motion(m)),
            _ => Parsed::Invalid,
        },
    }
}

/// Lit le tampon du mode Visuel.
pub fn visual(keys: &[VimKey]) -> Parsed {
    let (n1, rest) = count(keys);
    let n = n1.unwrap_or(1);
    let Some(first) = rest.first() else {
        return Parsed::Incomplete;
    };
    let one = |command| {
        if rest.len() == 1 {
            Parsed::Complete(command, n)
        } else {
            Parsed::Invalid
        }
    };
    match first {
        VimKey::Char('i' | 'a') => match object(rest) {
            Ok(None) => Parsed::Incomplete,
            Ok(Some(o)) if rest.len() == 2 => Parsed::Complete(Command::SelectObject(o), n),
            _ => Parsed::Invalid,
        },
        VimKey::Char('d' | 'x') => one(Command::VisualOperate(Operator::Delete)),
        VimKey::Char('c' | 's') => one(Command::VisualOperate(Operator::Change)),
        VimKey::Char('y') => one(Command::VisualOperate(Operator::Yank)),
        VimKey::Char('o') => one(Command::SwapEnds),
        VimKey::Char('~') => one(Command::ToggleCase),
        VimKey::Char('J') => one(Command::Join),
        VimKey::Char('p' | 'P') => one(Command::Paste(false)),
        VimKey::Char('v') => one(Command::Visual(false)),
        VimKey::Char('V') => one(Command::Visual(true)),
        _ => motion_command(rest, n),
    }
}

/// Le texte de la commande en cours, pour l'indicateur (« 2d », « ci »).
pub fn display(keys: &[VimKey]) -> String {
    keys.iter()
        .map(|k| match k {
            VimKey::Char(c) => c.to_string(),
            VimKey::Ctrl(c) => format!("^{c}"),
            _ => String::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(s: &str) -> Vec<VimKey> {
        s.chars().map(VimKey::Char).collect()
    }

    fn parse(s: &str) -> Parsed {
        normal(&keys(s))
    }

    #[test]
    fn nombres_et_operateurs() {
        assert_eq!(
            parse("3dw"),
            Parsed::Complete(
                Command::Operate(Operator::Delete, Target::Motion(Motion::WordStart(false))),
                3
            )
        );
        assert_eq!(
            parse("2d3w"),
            Parsed::Complete(
                Command::Operate(Operator::Delete, Target::Motion(Motion::WordStart(false))),
                6
            )
        );
        assert_eq!(
            parse("d0"),
            Parsed::Complete(
                Command::Operate(Operator::Delete, Target::Motion(Motion::LineStart)),
                1
            )
        );
        assert_eq!(
            parse("10j"),
            Parsed::Complete(Command::Move(Motion::Down), 10)
        );
        assert_eq!(
            parse("2dd"),
            Parsed::Complete(Command::Operate(Operator::Delete, Target::Lines), 2)
        );
        assert_eq!(
            parse("0"),
            Parsed::Complete(Command::Move(Motion::LineStart), 1)
        );
    }

    #[test]
    fn objets_et_attentes() {
        assert_eq!(parse("c"), Parsed::Incomplete);
        assert_eq!(parse("ci"), Parsed::Incomplete);
        assert_eq!(
            parse("ci("),
            Parsed::Complete(
                Command::Operate(
                    Operator::Change,
                    Target::Object(Object {
                        around: false,
                        kind: ObjectKind::Pair('(', ')')
                    })
                ),
                1
            )
        );
        assert_eq!(parse("f"), Parsed::Incomplete);
        assert_eq!(
            parse("fa"),
            Parsed::Complete(Command::Move(Motion::Find(Find::To, 'a')), 1)
        );
        assert_eq!(parse("g"), Parsed::Incomplete);
        assert_eq!(
            parse("gg"),
            Parsed::Complete(Command::Move(Motion::FirstLine), 1)
        );
        assert_eq!(parse("r"), Parsed::Incomplete);
        assert_eq!(parse("rx"), Parsed::Complete(Command::Replace('x'), 1));
    }

    #[test]
    fn commandes_invalides() {
        assert_eq!(parse("dz"), Parsed::Invalid);
        assert_eq!(parse("cz"), Parsed::Invalid);
        assert_eq!(parse("ciz"), Parsed::Invalid);
        assert_eq!(parse("gx"), Parsed::Invalid);
        assert_eq!(parse("Q"), Parsed::Invalid);
        assert_eq!(normal(&[VimKey::Ctrl('z')]), Parsed::Invalid);
    }

    #[test]
    fn mode_visuel() {
        assert_eq!(
            visual(&keys("iw")),
            Parsed::Complete(
                Command::SelectObject(Object {
                    around: false,
                    kind: ObjectKind::Word(false)
                }),
                1
            )
        );
        assert_eq!(
            visual(&keys("d")),
            Parsed::Complete(Command::VisualOperate(Operator::Delete), 1)
        );
        assert_eq!(
            visual(&keys("2e")),
            Parsed::Complete(Command::Move(Motion::WordEnd(false)), 2)
        );
    }

    #[test]
    fn affichage() {
        assert_eq!(display(&keys("2d")), "2d");
    }
}

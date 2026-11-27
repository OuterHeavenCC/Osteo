//! Conversion du HTML de LibreOsteo en texte simple.
//!
//! LibreOsteo saisissait les textes avec un éditeur visuel (Hallo) qui
//! enregistre du HTML : `<div>`, `<br>`, `<b>`, listes, `&nbsp;`… Osteo garde
//! du texte simple : on convertit à l'import, en gardant les paragraphes, les
//! retours à la ligne et les listes (« • », « 1. »). Le gras, l'italique, les
//! titres… deviennent du texte normal. Rien n'est chargé ni exécuté : on ne
//! fait que lire du texte.
//!
//! Règles détaillées : specs/003-tab-navigation-html/contracts/html-to-text.md.

/// Les balises que l'on reconnaît pour décider qu'un texte est du HTML.
const KNOWN_TAGS: &[&str] = &[
    "div",
    "p",
    "br",
    "b",
    "strong",
    "i",
    "em",
    "u",
    "s",
    "strike",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "ul",
    "ol",
    "li",
    "span",
    "font",
    "a",
    "img",
    "blockquote",
    "pre",
    "table",
    "tr",
    "td",
    "th",
    "sup",
    "sub",
    "hr",
];

/// Balises qui commencent et terminent un bloc (donc une nouvelle ligne).
const BLOCK_TAGS: &[&str] = &[
    "div",
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "blockquote",
    "pre",
    "table",
    "tr",
];

/// Le texte ressemble-t-il à du HTML ? (Balise connue ou caractère codé.)
/// « douleur < 3/10 » n'en est pas : il sera gardé tel quel.
pub fn looks_like_html(text: &str) -> bool {
    let lower = text.to_lowercase();
    let bytes = lower.as_bytes();
    for (i, _) in lower.match_indices('<') {
        let rest = &lower[i + 1..];
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        let after = rest[name.len()..].chars().next();
        if KNOWN_TAGS.contains(&name.as_str())
            && matches!(after, Some('>' | '/' | ' ' | '\t' | '\n' | '\r'))
        {
            return true;
        }
    }
    bytes
        .iter()
        .enumerate()
        .any(|(i, b)| *b == b'&' && entity_at(&text[i..]).is_some())
}

/// Le caractère codé au début de `text` (« &eacute; ») : sa valeur et sa
/// longueur. `None` si ce n'est pas une entité connue.
fn entity_at(text: &str) -> Option<(String, usize)> {
    let end = text.char_indices().take(12).find(|(_, c)| *c == ';')?.0;
    let body = &text[1..end];
    let value = if let Some(num) = body.strip_prefix('#') {
        let code = match num.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => num.parse::<u32>().ok()?,
        };
        char::from_u32(code)?.to_string()
    } else {
        named_entity(body)?.to_string()
    };
    Some((value, end + 1))
}

fn named_entity(name: &str) -> Option<&'static str> {
    Some(match name {
        "nbsp" => " ",
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "eacute" => "é",
        "Eacute" => "É",
        "egrave" => "è",
        "Egrave" => "È",
        "ecirc" => "ê",
        "Ecirc" => "Ê",
        "euml" => "ë",
        "Euml" => "Ë",
        "agrave" => "à",
        "Agrave" => "À",
        "acirc" => "â",
        "Acirc" => "Â",
        "auml" => "ä",
        "ccedil" => "ç",
        "Ccedil" => "Ç",
        "icirc" => "î",
        "Icirc" => "Î",
        "iuml" => "ï",
        "Iuml" => "Ï",
        "ocirc" => "ô",
        "Ocirc" => "Ô",
        "ouml" => "ö",
        "ugrave" => "ù",
        "Ugrave" => "Ù",
        "ucirc" => "û",
        "Ucirc" => "Û",
        "uuml" => "ü",
        "oelig" => "œ",
        "OElig" => "Œ",
        "aelig" => "æ",
        "AElig" => "Æ",
        "laquo" => "«",
        "raquo" => "»",
        "hellip" => "…",
        "rsquo" => "'",
        "lsquo" => "'",
        "ldquo" => "\"",
        "rdquo" => "\"",
        "ndash" => "–",
        "mdash" => "—",
        "deg" => "°",
        "euro" => "€",
        "middot" => "·",
        "times" => "×",
        "plusmn" => "±",
        "frac12" => "½",
        "sup2" => "²",
        _ => return None,
    })
}

/// Le texte en cours de construction.
struct Out {
    text: String,
    /// Un espace est en attente (les espaces du HTML sont regroupés).
    space: bool,
    /// Listes ouvertes : `Some(n)` pour une liste numérotée (n = dernier
    /// numéro), `None` pour une liste à puces.
    lists: Vec<Option<usize>>,
}

impl Out {
    fn at_line_start(&self) -> bool {
        self.text.is_empty() || self.text.ends_with('\n')
    }

    /// Commence une nouvelle ligne, sauf si l'on y est déjà.
    fn new_line(&mut self) {
        if !self.at_line_start() {
            self.text.push('\n');
        }
        self.space = false;
    }

    fn push_char(&mut self, c: char) {
        if c.is_whitespace() && c != '\u{a0}' {
            // Comme un navigateur : les espaces et retours à la ligne du
            // source HTML ne comptent que pour un espace.
            if !self.at_line_start() {
                self.space = true;
            }
            return;
        }
        if self.space {
            self.text.push(' ');
            self.space = false;
        }
        self.text.push(if c == '\u{a0}' { ' ' } else { c });
    }

    fn push_str(&mut self, s: &str) {
        for c in s.chars() {
            self.push_char(c);
        }
    }

    fn tag(&mut self, name: &str, closing: bool) {
        match name {
            "br" => {
                self.text.push('\n');
                self.space = false;
            }
            "ul" | "ol" => {
                self.new_line();
                if closing {
                    self.lists.pop();
                } else {
                    self.lists.push(if name == "ol" { Some(0) } else { None });
                }
            }
            "li" if !closing => {
                self.new_line();
                let prefix = match self.lists.last_mut() {
                    Some(Some(n)) => {
                        *n += 1;
                        format!("{n}. ")
                    }
                    _ => "• ".to_string(),
                };
                self.text.push_str(&prefix);
            }
            "li" => self.new_line(),
            "hr" => {
                self.new_line();
                self.text.push_str("———\n");
            }
            "td" | "th" if !closing => {
                if !self.at_line_start() {
                    self.text.push_str(" · ");
                    self.space = false;
                }
            }
            _ if BLOCK_TAGS.contains(&name) => self.new_line(),
            // Balises de mise en forme (b, i, span…) et balises inconnues :
            // retirées, leur contenu est gardé.
            _ => {}
        }
    }
}

/// Convertit un texte LibreOsteo en texte simple. Un texte qui ne ressemble
/// pas à du HTML est rendu **tel quel**.
pub fn to_text(input: &str) -> String {
    if !looks_like_html(input) {
        return input.to_string();
    }
    let mut out = Out {
        text: String::new(),
        space: false,
        lists: Vec::new(),
    };
    let mut rest = input;
    while let Some(c) = rest.chars().next() {
        match c {
            '<' if rest.starts_with("<!--") => {
                // Commentaire : ignoré jusqu'à sa fin.
                rest = rest.find("-->").map_or("", |end| &rest[end + 3..]);
            }
            '<' => {
                let Some(end) = rest.find('>') else {
                    // Un « < » isolé : c'est du texte.
                    out.push_char('<');
                    rest = &rest[1..];
                    continue;
                };
                let inside = &rest[1..end];
                let closing = inside.starts_with('/');
                let name: String = inside
                    .trim_start_matches('/')
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect::<String>()
                    .to_lowercase();
                rest = &rest[end + 1..];
                if name.is_empty() {
                    // « < 3 > » : pas une balise.
                    out.push_str(&format!("<{inside}>"));
                } else if (name == "script" || name == "style") && !closing {
                    // Contenu jamais affiché ni exécuté : on le saute.
                    let lower = rest.to_lowercase();
                    let close = format!("</{name}");
                    rest = match lower.find(&close) {
                        Some(i) => rest[i..].find('>').map_or("", |e| &rest[i + e + 1..]),
                        None => "",
                    };
                } else {
                    out.tag(&name, closing);
                }
            }
            '&' => match entity_at(rest) {
                Some((value, len)) => {
                    out.push_str(&value);
                    rest = &rest[len..];
                }
                None => {
                    out.push_char('&');
                    rest = &rest[1..];
                }
            },
            _ => {
                out.push_char(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    tidy(&out.text)
}

/// Finitions : espaces de fin de ligne retirés, au plus une ligne vide de
/// suite, pas de ligne vide au début ni à la fin.
fn tidy(text: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() && lines.last().is_none_or(|l| l.is_empty()) {
            continue;
        }
        lines.push(line);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection() {
        for html in [
            "<div>a</div>",
            "a<br>b",
            "a<br/>b",
            "a<br />b",
            "<DIV class=\"x\">a</DIV>",
            "</p>",
            "<li>a",
            "a&nbsp;b",
            "&eacute;t&eacute;",
            "&#233;",
            "&#xE9;",
        ] {
            assert!(looks_like_html(html), "{html}");
        }
        for plain in [
            "douleur < 3/10",
            "a<b",
            "3 > 2",
            "",
            "AT & T",
            "<divd>x</divd>",
            "Lombalgie",
        ] {
            assert!(!looks_like_html(plain), "{plain}");
        }
    }

    #[test]
    fn exemples_du_contrat() {
        let cases = [
            (
                "<div>Douleur lombaire<br>depuis 3&nbsp;jours</div>",
                "Douleur lombaire\ndepuis 3 jours",
            ),
            ("<div>A</div><div><br></div><div>B</div>", "A\n\nB"),
            (
                "<ul><li>Pire le matin</li><li>Mieux en marchant</li></ul>",
                "• Pire le matin\n• Mieux en marchant",
            ),
            ("<ol><li>Un</li><li>Deux</li></ol>", "1. Un\n2. Deux"),
            ("<b>Attention</b> : allergie", "Attention : allergie"),
            ("<div>A</div><divd>B</divd>", "A\nB"),
            ("douleur < 3/10", "douleur < 3/10"),
            ("<div><br></div>", ""),
        ];
        for (input, expected) in cases {
            assert_eq!(to_text(input), expected, "entrée : {input}");
        }
    }

    #[test]
    fn regles_de_conversion() {
        let cases = [
            ("<p>Un</p><p>Deux</p>", "Un\nDeux"),
            ("<h2>Titre</h2>texte", "Titre\ntexte"),
            ("a<hr>b", "a\n———\nb"),
            ("<table><tr><td>x</td><td>y</td></tr></table>", "x · y"),
            (
                "<i>a</i> <em>b</em> <u>c</u> <s>d</s> <strike>e</strike> <span style=\"x\">f</span> <font color=\"red\">g</font>",
                "a b c d e f g",
            ),
            ("<div>a<script>alert(1)</script>b</div>", "ab"),
            ("<div>a<style>p{}</style>b<!-- note -->c</div>", "abc"),
            ("<div>a<img src=\"http://x/y.png\">b</div>", "ab"),
            (
                "<div>&amp; &lt; &gt; &quot; &#39; &apos;</div>",
                "& < > \" ' '",
            ),
            (
                "<div>&eacute;&egrave;&ecirc;&agrave;&ccedil;&oelig; &Eacute;</div>",
                "éèêàçœ É",
            ),
            (
                "<div>&laquo;&nbsp;oui&nbsp;&raquo; &hellip; &deg; &euro;</div>",
                "« oui » … ° €",
            ),
            ("<div>&#233;&#xE9;</div>", "éé"),
            ("<div>&inconnu; x</div>", "&inconnu; x"),
            (
                "<div>  beaucoup\n   d'espaces  </div>",
                "beaucoup d'espaces",
            ),
            ("a<br><br><br><br>b", "a\n\nb"),
            ("<ol><li>a</li></ol><ol><li>b</li></ol>", "1. a\n1. b"),
            (
                "<ul><li>a<ol><li>b</li><li>c</li></ol></li><li>d</li></ul>",
                "• a\n1. b\n2. c\n• d",
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(to_text(input), expected, "entrée : {input}");
        }
    }

    #[test]
    fn texte_simple_intact_et_conversion_stable() {
        for plain in [
            "Lombalgie aiguë\n\n  indentation gardée",
            "douleur < 3/10 et > 1",
            "a\tb",
        ] {
            assert_eq!(to_text(plain), plain);
        }
        for html in [
            "<div>Douleur<br>lombaire</div><ul><li>x</li></ul>",
            "<ol><li>Un</li></ol>",
            "a&nbsp;b",
        ] {
            let once = to_text(html);
            assert_eq!(to_text(&once), once, "deux conversions = une seule");
            assert!(!once.contains('\t'));
        }
    }
}

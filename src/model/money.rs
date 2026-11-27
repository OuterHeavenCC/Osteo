//! Les montants en euros.
//!
//! On stocke des **centimes entiers** (`i64`), jamais des `f64` : les nombres
//! à virgule flottante font des erreurs d'arrondi (0,1 + 0,2 ≠ 0,3), ce qui
//! est inacceptable sur une facture.
//!
//! `Amount` est un « newtype » : une structure qui enveloppe un seul `i64`.
//! Au lieu d'un simple nombre, le compilateur sait que c'est un montant, et
//! empêche par exemple de l'additionner par erreur à un identifiant.

use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct Amount(pub i64);

impl Amount {
    pub fn cents(self) -> i64 {
        self.0
    }

    /// Lit un montant saisi : « 60 », « 60,5 », « 60.50 », « 1 200,00 € ».
    pub fn parse(input: &str) -> Option<Self> {
        let cleaned: String = input
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '€')
            .map(|c| if c == ',' { '.' } else { c })
            .collect();
        let negative = cleaned.starts_with('-');
        let digits = cleaned.trim_start_matches('-');

        let (euros, cents) = match digits.split_once('.') {
            Some((e, c)) => (e, c),
            None => (digits, ""),
        };
        if euros.is_empty() || cents.len() > 2 {
            return None;
        }
        let euros: i64 = euros.parse().ok()?;
        // « 60,5 » signifie 60,50 : on complète à deux chiffres.
        let cents: i64 = if cents.is_empty() {
            0
        } else {
            format!("{cents:0<2}").parse().ok()?
        };

        let total = euros.checked_mul(100)?.checked_add(cents)?;
        Some(Amount(if negative { -total } else { total }))
    }

    /// « 60,00 » (sans le symbole), pour pré-remplir un champ.
    pub fn to_input(self) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        format!("{sign}{},{:02}", self.0.abs() / 100, self.0.abs() % 100)
    }
}

/// Affichage « 1 200,00 € » : implémenter `Display` permet d'écrire
/// `format!("{amount}")` ou `amount.to_string()`.
impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let euros = (self.0.abs() / 100).to_string();
        // Espace (insécable fine) tous les trois chiffres, à la française.
        let mut grouped = String::new();
        for (i, ch) in euros.chars().enumerate() {
            if i > 0 && (euros.len() - i).is_multiple_of(3) {
                grouped.push('\u{202F}');
            }
            grouped.push(ch);
        }
        write!(f, "{sign}{grouped},{:02}\u{A0}€", self.0.abs() % 100)
    }
}

/// Permet d'écrire `a + b` avec deux montants.
impl std::ops::Add for Amount {
    type Output = Amount;
    fn add(self, other: Amount) -> Amount {
        Amount(self.0 + other.0)
    }
}

/// Permet d'écrire `iter.sum()` sur des montants.
impl std::iter::Sum for Amount {
    fn sum<I: Iterator<Item = Amount>>(iter: I) -> Amount {
        iter.fold(Amount(0), |a, b| a + b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lecture() {
        assert_eq!(Amount::parse("60"), Some(Amount(6000)));
        assert_eq!(Amount::parse("60,5"), Some(Amount(6050)));
        assert_eq!(Amount::parse("60.05"), Some(Amount(6005)));
        assert_eq!(Amount::parse(" 1 200,00 € "), Some(Amount(120000)));
        assert_eq!(Amount::parse("-60"), Some(Amount(-6000)));
        assert_eq!(Amount::parse("60,123"), None);
        assert_eq!(Amount::parse("abc"), None);
        assert_eq!(Amount::parse(""), None);
    }

    #[test]
    fn affichage() {
        assert_eq!(Amount(6000).to_string(), "60,00\u{A0}€");
        assert_eq!(Amount(120050).to_string(), "1\u{202F}200,50\u{A0}€");
        assert_eq!(Amount(-6000).to_string(), "-60,00\u{A0}€");
        assert_eq!(Amount(6005).to_input(), "60,05");
    }

    #[test]
    fn somme() {
        let total: Amount = [Amount(6000), Amount(5500)].into_iter().sum();
        assert_eq!(total, Amount(11500));
    }
}

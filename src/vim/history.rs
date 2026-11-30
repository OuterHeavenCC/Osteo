//! Annuler (`u`) et rétablir (Ctrl+R).
//!
//! Le widget d'Iced n'a pas d'historique : on garde, par zone de texte, le
//! texte avant et après chaque modification. Si le texte de la zone ne vaut
//! plus le « texte après » de la dernière entrée, c'est qu'il a été changé
//! ailleurs (autre patient, formulaire rouvert, saisie sans Vim) : on
//! oublie alors l'historique plutôt que de restaurer un texte étranger.

/// Une modification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub before: String,
    pub after: String,
}

/// L'historique d'une zone de texte.
#[derive(Debug, Clone, Default)]
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
}

/// Au-delà, les plus anciennes modifications sont oubliées.
const MAX_ENTRIES: usize = 200;

impl History {
    /// Enregistre une modification (rien si le texte n'a pas changé).
    pub fn push(&mut self, before: String, after: String) {
        if before == after {
            return;
        }
        if self.undo.last().is_some_and(|e| e.after != before) {
            self.undo.clear();
        }
        self.undo.push(Entry { before, after });
        if self.undo.len() > MAX_ENTRIES {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Le texte à remettre pour annuler, si l'historique est valable pour
    /// `current`.
    pub fn undo(&mut self, current: &str) -> Option<String> {
        if self.undo.last().is_some_and(|e| e.after != current) {
            self.undo.clear();
            self.redo.clear();
        }
        let entry = self.undo.pop()?;
        let text = entry.before.clone();
        self.redo.push(entry);
        Some(text)
    }

    /// Le texte à remettre pour rétablir.
    pub fn redo(&mut self, current: &str) -> Option<String> {
        if self.redo.last().is_some_and(|e| e.before != current) {
            self.redo.clear();
        }
        let entry = self.redo.pop()?;
        let text = entry.after.clone();
        self.undo.push(entry);
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annuler_puis_retablir() {
        let mut h = History::default();
        h.push("a".into(), "ab".into());
        h.push("ab".into(), "abc".into());
        assert_eq!(h.undo("abc").as_deref(), Some("ab"));
        assert_eq!(h.undo("ab").as_deref(), Some("a"));
        assert_eq!(h.undo("a"), None);
        assert_eq!(h.redo("a").as_deref(), Some("ab"));
        assert_eq!(h.redo("ab").as_deref(), Some("abc"));
        assert_eq!(h.redo("abc"), None);
    }

    #[test]
    fn texte_change_ailleurs_l_historique_est_oublie() {
        let mut h = History::default();
        h.push("a".into(), "ab".into());
        assert_eq!(h.undo("autre chose"), None);
        // Une nouvelle modification qui ne suit pas la précédente repart de zéro.
        h.push("a".into(), "ab".into());
        h.push("x".into(), "xy".into());
        assert_eq!(h.undo("xy").as_deref(), Some("x"));
        assert_eq!(h.undo("x"), None);
    }

    #[test]
    fn une_modification_vide_le_retablissement() {
        let mut h = History::default();
        h.push("a".into(), "ab".into());
        h.undo("ab");
        h.push("a".into(), "ac".into());
        assert_eq!(h.redo("ac"), None);
    }
}

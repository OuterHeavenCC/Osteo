//! Découpage d'une liste en pages de 20, 50 ou 100 lignes.
//!
//! Le `Pager` ne sert qu'à l'affichage : les totaux et les exports CSV
//! portent toujours sur toute la sélection, jamais sur la seule page visible.

/// Le nombre de lignes par page. Un `enum` fermé plutôt qu'un nombre libre :
/// aucune autre taille n'est représentable, donc aucune n'est à valider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PageSize {
    #[default]
    P20,
    P50,
    P100,
}

impl PageSize {
    /// Ordre d'affichage du choix « 20 | 50 | 100 par page ».
    pub const ALL: [PageSize; 3] = [PageSize::P20, PageSize::P50, PageSize::P100];

    pub fn rows(self) -> usize {
        match self {
            PageSize::P20 => 20,
            PageSize::P50 => 50,
            PageSize::P100 => 100,
        }
    }
}

/// Taille de page et page courante (numérotée à partir de 0).
///
/// `page` peut dépasser le nombre de pages, par exemple après une annulation
/// qui raccourcit la liste. On ne la corrige pas à chaque message : toutes les
/// lectures passent par `current(n)`, qui la borne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pager {
    pub size: PageSize,
    pub page: usize,
}

/// Quelle liste paginée un message vise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagerTarget {
    /// La page « Factures ».
    Invoices,
    /// L'onglet « Factures » du dossier patient.
    PatientInvoices,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagerMessage {
    Size(PageSize),
    /// Aller à cette page (index à partir de 0).
    Goto(usize),
}

impl Pager {
    pub fn update(&mut self, message: PagerMessage) {
        match message {
            PagerMessage::Size(size) => {
                self.size = size;
                // Les lignes ne sont plus au même endroit : on repart du début.
                self.page = 0;
            }
            PagerMessage::Goto(page) => self.page = page,
        }
    }

    /// Nombre de pages pour `n` lignes ; au moins une, même vide.
    pub fn pages(&self, n: usize) -> usize {
        n.div_ceil(self.size.rows()).max(1)
    }

    /// La page réellement affichée, toujours existante.
    pub fn current(&self, n: usize) -> usize {
        self.page.min(self.pages(n) - 1)
    }

    /// Les lignes de la page courante.
    pub fn slice<'a, T>(&self, items: &'a [T]) -> &'a [T] {
        let n = items.len();
        let rows = self.size.rows();
        let start = (self.current(n) * rows).min(n);
        let end = (start + rows).min(n);
        &items[start..end]
    }

    pub fn has_previous(&self, n: usize) -> bool {
        self.current(n) > 0
    }

    pub fn has_next(&self, n: usize) -> bool {
        self.current(n) + 1 < self.pages(n)
    }

    /// « Page 2 sur 3 · lignes 21 à 40 sur 45 ».
    pub fn label(&self, n: usize) -> String {
        match n {
            0 => return "Aucune ligne".into(),
            1 => return "Page 1 sur 1 · 1 ligne".into(),
            _ => {}
        }
        let page = self.current(n);
        let pages = self.pages(n);
        let first = page * self.size.rows() + 1;
        let last = (first - 1 + self.size.rows()).min(n);
        format!(
            "Page {} sur {pages} · lignes {first} à {last} sur {n}",
            page + 1
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pager(size: PageSize, page: usize) -> Pager {
        Pager { size, page }
    }

    #[test]
    fn taille_de_page_seulement_20_50_100() {
        let rows: Vec<usize> = PageSize::ALL.iter().map(|s| s.rows()).collect();
        assert_eq!(rows, [20, 50, 100]);
        assert_eq!(Pager::default().size, PageSize::P20);
    }

    #[test]
    fn pager_decoupe_45_lignes() {
        let items: Vec<usize> = (1..=45).collect();
        let p = pager(PageSize::P20, 0);
        assert_eq!(p.pages(45), 3);
        assert_eq!(p.slice(&items), &items[0..20]);
        assert_eq!(pager(PageSize::P20, 1).slice(&items), &items[20..40]);
        assert_eq!(pager(PageSize::P20, 2).slice(&items), &items[40..45]);
        assert_eq!(pager(PageSize::P50, 0).slice(&items), &items[..]);
        assert_eq!(pager(PageSize::P50, 0).pages(45), 1);
    }

    #[test]
    fn pager_borne_la_page() {
        let items: Vec<usize> = (0..30).collect();
        let p = pager(PageSize::P20, 7);
        assert_eq!(p.current(30), 1);
        assert_eq!(p.slice(&items), &items[20..30]);
        // Liste vidée : retour à la seule page existante.
        assert_eq!(p.current(0), 0);
    }

    #[test]
    fn pager_liste_vide() {
        let items: Vec<u8> = Vec::new();
        let p = Pager::default();
        assert_eq!(p.pages(0), 1);
        assert!(p.slice(&items).is_empty());
        assert!(!p.has_previous(0));
        assert!(!p.has_next(0));
    }

    #[test]
    fn pager_libelle() {
        assert_eq!(
            pager(PageSize::P20, 1).label(45),
            "Page 2 sur 3 · lignes 21 à 40 sur 45"
        );
        assert_eq!(
            pager(PageSize::P20, 2).label(45),
            "Page 3 sur 3 · lignes 41 à 45 sur 45"
        );
        assert_eq!(Pager::default().label(1), "Page 1 sur 1 · 1 ligne");
    }

    #[test]
    fn pager_precedente_suivante() {
        let p = pager(PageSize::P20, 0);
        assert!(!p.has_previous(45));
        assert!(p.has_next(45));
        let p = pager(PageSize::P20, 2);
        assert!(p.has_previous(45));
        assert!(!p.has_next(45));
        // Tout tient sur une page : ni l'un ni l'autre.
        assert!(!Pager::default().has_next(20));
    }

    #[test]
    fn changer_de_taille_revient_a_la_page_1() {
        let mut p = pager(PageSize::P20, 2);
        p.update(PagerMessage::Size(PageSize::P50));
        assert_eq!(p, pager(PageSize::P50, 0));
        p.update(PagerMessage::Goto(1));
        assert_eq!(p.page, 1);
    }
}

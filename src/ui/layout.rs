//! La disposition de l'écran principal, déduite de la taille de la fenêtre.
//!
//! `Layout::for_window` est la **seule** source des seuils : les vues
//! reçoivent un `Layout` (ou l'un de ses champs) et ne recalculent rien.
//! La disposition n'est jamais enregistrée : elle se déduit de la taille à
//! chaque affichage, donc une même taille donne toujours la même disposition.
//!
//! Les largeurs sont en pixels *logiques* (mise à l'échelle de l'écran déjà
//! appliquée par Iced) : un écran 4K à 200 % se comporte comme un 1 920 px.

use iced::Size;

use super::patient_view::BODY_PADDING_X;

/// En deçà : disposition étroite (menu en icônes, liste *ou* dossier).
pub const NARROW_BELOW: f32 = 1100.0;
/// À partir de là : disposition large (plafonds levés).
pub const WIDE_FROM: f32 = 1800.0;

/// Largeur du menu latéral réduit à ses icônes.
pub const SIDEBAR_COMPACT: f32 = 64.0;
/// Largeur du menu latéral complet.
pub const SIDEBAR_FULL: f32 = 232.0;
/// Largeur de la liste des patients, quand elle est à côté du dossier.
pub const PATIENT_LIST: f32 = 300.0;
/// Largeur de la colonne des séances (onglet « Consultations »).
pub const SESSIONS_COLUMN: f32 = 230.0;
/// Espace entre la colonne des séances et l'éditeur.
pub const SESSIONS_SPACING: f32 = 24.0;
/// La colonne des séances n'est affichée que si l'éditeur garde au moins
/// cette largeur à côté d'elle ; sinon elle se replie en barre.
pub const EDITOR_MIN_BESIDE_SESSIONS: f32 = 650.0;
/// Largeur maximale de l'éditeur : au-delà, les lignes deviendraient trop
/// longues pour être lues confortablement (≈ 100 caractères par colonne).
pub const EDITOR_MAX: f32 = 1560.0;
/// À partir de cette largeur d'éditeur, Examen et Traitement côte à côte.
pub const FIELDS_PAIRED_FROM: f32 = 700.0;
/// À partir de cette largeur d'éditeur, tous les champs vont par deux.
pub const FIELDS_TWO_COLUMNS_FROM: f32 = 1200.0;

/// Largeur de la colonne « Drapeaux / Questionnaires » à droite des champs
/// de la consultation, et l'espace qui la sépare des champs.
pub const SIDE_PANEL: f32 = 340.0;
pub const SIDE_PANEL_SPACING: f32 = 20.0;
/// La colonne n'est à côté des champs que si l'éditeur leur laisse au moins
/// `FIELDS_PAIRED_FROM` ; sinon les cartes passent sous les champs.
pub const SIDE_PANEL_FROM: f32 = FIELDS_PAIRED_FROM + SIDE_PANEL + SIDE_PANEL_SPACING;

/// Largeur maximale des formulaires courts, quelle que soit la fenêtre
/// (sur un grand écran, un formulaire étiré deviendrait illisible).
pub const FORM_MAX: f32 = 900.0;
/// Plafond du dossier en dispositions étroite et normale.
const DOSSIER_MAX: f32 = 1100.0;
/// Plafond du dossier en disposition large.
const DOSSIER_MAX_WIDE: f32 = 1600.0;
/// Plafond des pages de listes (factures, tableau de bord) hors disposition large.
const LIST_PAGE_MAX: f32 = 1200.0;

/// Épaisseur d'un filet vertical (`ui::vline`).
const LINE: f32 = 1.0;

/// La classe de largeur de la fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidthClass {
    Narrow,
    Normal,
    Wide,
}

/// Le menu latéral.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarMode {
    /// Icônes seules, libellé dans une bulle au survol.
    Compact,
    /// Icône et libellé.
    Full,
}

/// La page « Patients ».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatientsMode {
    /// La liste *ou* le dossier, jamais les deux.
    Exclusive,
    /// La liste à côté du dossier.
    Beside,
}

/// Les séances de l'onglet « Consultations ».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsMode {
    /// En colonne à gauche de l'éditeur.
    Column,
    /// Repliées en barre au-dessus de l'éditeur.
    Folded,
}

/// Le rangement des champs de texte de la consultation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldsMode {
    /// Un champ par ligne.
    Single,
    /// Examen et Traitement côte à côte, sphères par deux (l'historique).
    Paired,
    /// Tous les champs par deux.
    TwoColumns,
}

/// Le type de contenu dont on veut la largeur maximale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    /// Les onglets du dossier patient.
    Dossier,
    /// Les pages de listes : factures, tableau de bord.
    ListPage,
}

/// Toute la disposition de l'écran principal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub width: WidthClass,
    pub sidebar: SidebarMode,
    pub patients: PatientsMode,
    pub sessions: SessionsMode,
    pub fields: FieldsMode,
    /// Les cartes « Drapeaux » et « Questionnaires » sont à droite des
    /// champs (sinon, dessous).
    pub side_panel: bool,
    /// Largeur du contenu du dossier (marges retirées).
    pub content_width: f32,
    /// Largeur de l'éditeur de consultation.
    pub editor_width: f32,
}

impl Layout {
    pub fn for_window(window: Size) -> Self {
        let w = window.width;
        let width = if w < NARROW_BELOW {
            WidthClass::Narrow
        } else if w < WIDE_FROM {
            WidthClass::Normal
        } else {
            WidthClass::Wide
        };
        let narrow = width == WidthClass::Narrow;
        let (sidebar, sidebar_width) = if narrow {
            (SidebarMode::Compact, SIDEBAR_COMPACT)
        } else {
            (SidebarMode::Full, SIDEBAR_FULL)
        };
        let (patients, list_width) = if narrow {
            (PatientsMode::Exclusive, 0.0)
        } else {
            (PatientsMode::Beside, PATIENT_LIST + LINE)
        };

        // Ce qui reste au dossier : la fenêtre moins le menu, son filet, la
        // liste des patients (avec son filet) et les marges du dossier.
        let content_width = (w - sidebar_width - LINE - list_width - 2.0 * BODY_PADDING_X).max(0.0);

        let beside = content_width - SESSIONS_COLUMN - SESSIONS_SPACING;
        let (sessions, editor) = if beside >= EDITOR_MIN_BESIDE_SESSIONS {
            (SessionsMode::Column, beside)
        } else {
            (SessionsMode::Folded, content_width)
        };
        let editor_width = editor.min(EDITOR_MAX);

        // La colonne latérale prend sa place sur la largeur des champs.
        let side_panel = editor_width >= SIDE_PANEL_FROM;
        let fields_width = if side_panel {
            editor_width - SIDE_PANEL - SIDE_PANEL_SPACING
        } else {
            editor_width
        };
        let fields = if fields_width < FIELDS_PAIRED_FROM {
            FieldsMode::Single
        } else if fields_width < FIELDS_TWO_COLUMNS_FROM {
            FieldsMode::Paired
        } else {
            FieldsMode::TwoColumns
        };

        Self {
            width,
            sidebar,
            patients,
            sessions,
            fields,
            side_panel,
            content_width,
            editor_width,
        }
    }

    /// La largeur maximale d'un type de contenu dans cette disposition, pour
    /// `max_width` (`f32::INFINITY` : toute la largeur disponible).
    pub fn content_max_width(&self, content: Content) -> f32 {
        let wide = self.width == WidthClass::Wide;
        match content {
            Content::Dossier if wide => DOSSIER_MAX_WIDE,
            Content::Dossier => DOSSIER_MAX,
            Content::ListPage if wide => f32::INFINITY,
            Content::ListPage => LIST_PAGE_MAX,
        }
    }
}

impl Default for Layout {
    /// La disposition de la fenêtre par défaut (1 280 × 800).
    fn default() -> Self {
        Self::for_window(Size::new(1280.0, 800.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(width: f32) -> Layout {
        Layout::for_window(Size::new(width, 800.0))
    }

    #[test]
    fn seuils_de_largeur() {
        assert_eq!(at(960.0).width, WidthClass::Narrow);
        assert_eq!(at(1099.0).width, WidthClass::Narrow);
        assert_eq!(at(1100.0).width, WidthClass::Normal);
        assert_eq!(at(1799.0).width, WidthClass::Normal);
        assert_eq!(at(1800.0).width, WidthClass::Wide);
    }

    #[test]
    fn meme_taille_meme_disposition() {
        for w in [960.0, 1099.5, 1280.0, 1502.0, 2560.0] {
            assert_eq!(at(w), at(w));
        }
    }

    /// Les valeurs de référence de data-model.md.
    #[test]
    fn valeurs_de_reference() {
        let l = at(960.0);
        assert_eq!(
            (l.sidebar, l.patients, l.sessions, l.fields),
            (
                SidebarMode::Compact,
                PatientsMode::Exclusive,
                SessionsMode::Folded,
                FieldsMode::Paired
            )
        );
        assert_eq!(l.editor_width, 831.0);

        let l = at(1280.0);
        assert_eq!(
            (l.width, l.sidebar, l.patients, l.sessions, l.fields),
            (
                WidthClass::Normal,
                SidebarMode::Full,
                PatientsMode::Beside,
                SessionsMode::Folded,
                FieldsMode::Single
            )
        );
        assert_eq!(l.editor_width, 682.0);

        let l = at(1520.0);
        assert_eq!(
            (l.sessions, l.fields),
            (SessionsMode::Column, FieldsMode::Single)
        );
        assert_eq!(l.editor_width, 668.0);

        let l = at(2560.0);
        assert_eq!(
            (l.width, l.sessions, l.fields, l.side_panel),
            (
                WidthClass::Wide,
                SessionsMode::Column,
                FieldsMode::TwoColumns,
                true
            )
        );
        // Fenêtres courantes : les cartes passent sous les champs.
        assert!(!at(960.0).side_panel && !at(1280.0).side_panel && !at(1520.0).side_panel);
    }

    #[test]
    fn colonne_laterale_des_que_les_champs_gardent_700() {
        let l = at(1920.0);
        assert!(l.editor_width >= SIDE_PANEL_FROM, "{}", l.editor_width);
        assert!(l.side_panel);
        assert_eq!(l.fields, FieldsMode::Paired);
    }

    #[test]
    fn seances_en_colonne_des_que_l_editeur_garde_650() {
        assert_eq!(at(1501.0).sessions, SessionsMode::Folded);
        assert_eq!(at(1502.0).sessions, SessionsMode::Column);
        assert!(at(1502.0).editor_width >= EDITOR_MIN_BESIDE_SESSIONS);
    }

    #[test]
    fn editeur_plafonne_a_1560() {
        assert_eq!(at(2560.0).editor_width, EDITOR_MAX);
        assert_eq!(at(5000.0).editor_width, EDITOR_MAX);
    }

    #[test]
    fn largeurs_maximales_selon_la_disposition() {
        assert_eq!(
            at(2560.0).content_max_width(Content::ListPage),
            f32::INFINITY
        );
        assert_eq!(at(1280.0).content_max_width(Content::ListPage), 1200.0);
        assert_eq!(at(2560.0).content_max_width(Content::Dossier), 1600.0);
    }

    /// Une fenêtre minuscule ne donne pas de largeur négative.
    #[test]
    fn jamais_de_largeur_negative() {
        let l = at(10.0);
        assert!(l.content_width >= 0.0 && l.editor_width >= 0.0);
    }
}

//! L'éditeur d'une consultation, avec enregistrement automatique.
//!
//! Les textes longs utilisent le widget `text_editor` d'Iced, dont le
//! contenu (`text_editor::Content`) vit dans notre état : c'est lui qui
//! retient le texte, le curseur et la sélection.
//!
//! On ne touche pas la base à chaque frappe : l'éditeur se marque « modifié »
//! (`dirty`), et l'application l'enregistre toutes les deux secondes, ainsi
//! qu'à chaque changement de patient, d'onglet ou à la fermeture.

use chrono::{Local, NaiveTime};
use iced::widget::{
    Column, Row, button, column, container, pick_list, row, space, text, text_editor, text_input,
};
use iced::{Alignment, Element, Length};

use super::layout::{self, FieldsMode};
use super::style;
use crate::model::consultation::{Consultation, Kind, Status, TextField};
use crate::theme::{BOLD, Colors, SEMIBOLD};
use crate::ui::vim::{mode_indicator, vim_editor};
use crate::vim::{VimKey, VimTarget, VimView};

#[derive(Debug, Clone)]
pub enum EditorMessage {
    ReasonChanged(String),
    KindPicked(Kind),
    Edit(TextField, text_editor::Action),
    /// Une touche pour le mode Vim (traitée par l'application).
    Vim(TextField, VimKey),
    ToggleSpheres,
    /// Demande de clôture : l'application ouvre le formulaire de clôture
    /// (facturée ou non) ; l'éditeur ne change rien lui-même.
    Close,
    /// Mode édition d'une consultation clôturée (jamais enregistré : la
    /// consultation reste clôturée).
    StartEdit,
    EndEdit,
    /// Suppression en deux temps : on demande, puis on confirme.
    AskDelete,
    AbortDelete,
    /// Traité par l'application, qui seule peut toucher la base.
    Delete,
}

pub struct ConsultationEditor {
    /// Dernières valeurs connues (date, type, statut, motif).
    consultation: Consultation,
    /// Un contenu d'éditeur par champ, dans l'ordre de `TextField::ALL`.
    contents: Vec<text_editor::Content>,
    show_spheres: bool,
    /// Des modifications attendent d'être enregistrées.
    pub dirty: bool,
    last_saved: Option<NaiveTime>,
    /// La suppression a été demandée et attend confirmation.
    confirm_delete: bool,
    /// Consultation clôturée ouverte en modification (« Éditer la
    /// consultation »). Repart à `false` à chaque ouverture.
    editing: bool,
    /// Le dernier champ de texte où l'on a cliqué ou écrit : quand la
    /// disposition change, Iced reconstruit les champs déplacés et leur
    /// focus est perdu ; l'application le leur rend grâce à ce repère.
    pub last_field: Option<TextField>,
}

impl ConsultationEditor {
    pub fn open(consultation: Consultation) -> Self {
        let contents = TextField::ALL
            .iter()
            .map(|&field| text_editor::Content::with_text(consultation.text(field)))
            .collect();
        // On déplie les sphères d'office si l'une d'elles est déjà remplie.
        let show_spheres = TextField::SPHERES
            .iter()
            .any(|&f| !consultation.text(f).is_empty());
        Self {
            consultation,
            contents,
            show_spheres,
            dirty: false,
            last_saved: None,
            confirm_delete: false,
            editing: false,
            last_field: None,
        }
    }

    pub fn id(&self) -> Option<i64> {
        self.consultation.id
    }

    /// La consultation telle qu'elle est à l'écran, prête à enregistrer.
    pub fn consultation(&self) -> Consultation {
        let mut c = self.consultation.clone();
        for (field, content) in TextField::ALL.iter().zip(&self.contents) {
            c.set_text(*field, content.text());
        }
        c
    }

    /// Lecture seule : clôturée, hors mode édition.
    pub fn read_only(&self) -> bool {
        self.consultation.is_closed() && !self.editing
    }

    pub fn is_closed(&self) -> bool {
        self.consultation.is_closed()
    }

    pub fn not_billed_reason(&self) -> &str {
        &self.consultation.not_billed_reason
    }

    #[cfg(test)]
    pub fn is_editing(&self) -> bool {
        self.editing
    }

    /// Clôture (après validation du formulaire de clôture).
    pub fn mark_closed(&mut self) {
        self.consultation.status = Status::Closed;
        self.confirm_delete = false;
        self.dirty = true;
    }

    /// Motif de non-facturation ("" pour l'effacer).
    pub fn set_not_billed_reason(&mut self, reason: String) {
        if self.consultation.not_billed_reason != reason {
            self.consultation.not_billed_reason = reason;
            self.dirty = true;
        }
    }

    /// Le contenu d'un champ, pour le mode Vim.
    pub fn content_mut(&mut self, field: TextField) -> &mut text_editor::Content {
        &mut self.contents[field as usize]
    }

    /// Un texte a été modifié hors de `update` (mode Vim).
    pub fn mark_edited(&mut self, field: TextField) {
        self.last_field = Some(field);
        self.dirty = true;
    }

    pub fn mark_saved(&mut self) {
        self.dirty = false;
        self.last_saved = Some(Local::now().time());
    }

    pub fn update(&mut self, message: EditorMessage) {
        // « closed » : en lecture seule (le mode édition lève la restriction).
        let closed = self.read_only();
        match message {
            EditorMessage::ReasonChanged(reason) if !closed => {
                self.last_field = None;
                self.consultation.reason = reason;
                self.dirty = true;
            }
            EditorMessage::KindPicked(kind) if !closed => {
                self.consultation.kind = kind;
                self.dirty = true;
            }
            EditorMessage::Edit(field, action) => {
                self.last_field = Some(field);
                // Une consultation clôturée reste lisible et sélectionnable
                // (copier un passage), mais on refuse les modifications.
                if closed && action.is_edit() {
                    return;
                }
                if action.is_edit() {
                    self.dirty = true;
                }
                self.contents[field as usize].perform(action);
            }
            EditorMessage::ToggleSpheres => self.show_spheres = !self.show_spheres,
            EditorMessage::Close => {}
            EditorMessage::StartEdit => self.editing = self.consultation.is_closed(),
            EditorMessage::EndEdit => self.editing = false,
            // Seule une consultation en cours peut être supprimée.
            EditorMessage::AskDelete => self.confirm_delete = !self.consultation.is_closed(),
            EditorMessage::AbortDelete => self.confirm_delete = false,
            EditorMessage::Delete | EditorMessage::Vim(..) => {}
            // Les gardes `if !closed` ci-dessus laissent passer ces cas.
            EditorMessage::ReasonChanged(_) | EditorMessage::KindPicked(_) => {}
        }
    }
}

// ───────────────────────────── Affichage ─────────────────────────────

/// `deletable` : la consultation est en cours et n'a jamais été facturée
/// (une facture, même annulée, doit garder sa consultation). `closing` : le
/// formulaire de clôture est déjà ouvert sous l'éditeur.
/// `fields` : rangement des champs selon la largeur de l'éditeur, et
/// `max_width` : sa largeur maximale (`Layout::editor_width`).
pub fn view<'a>(
    c: &'static Colors,
    editor: &'a ConsultationEditor,
    deletable: bool,
    closing: bool,
    fields: FieldsMode,
    max_width: f32,
    vim: &VimView,
) -> Element<'a, EditorMessage> {
    let consultation = &editor.consultation;
    let closed = editor.read_only();

    let kinds = Row::with_children(Kind::ALL.into_iter().map(|kind| {
        button(text(kind.label()).size(13))
            .padding([6, 10])
            .style(style::choice(c, consultation.kind == kind))
            .on_press_maybe((!closed).then_some(EditorMessage::KindPicked(kind)))
            .into()
    }))
    .spacing(6);

    let header = row![
        column![
            text(format!(
                "CONSULTATION DU {}",
                consultation.date.format("%d/%m/%Y · %H:%M")
            ))
            .size(12)
            .font(SEMIBOLD)
            .color(c.muted),
            text_input(
                "Motif de consultation (ex. lombalgie aiguë)",
                &consultation.reason
            )
            .on_input_maybe((!closed).then_some(EditorMessage::ReasonChanged))
            .size(18)
            .padding([8, 10])
            .style(style::input(c)),
        ]
        .spacing(6)
        .width(Length::Fill),
        kinds,
    ]
    .spacing(16)
    .align_y(Alignment::End);

    let field = |f: TextField| field(c, editor, f, closed, vim);

    // Les champs vont toujours par lignes (jamais en colonnes
    // indépendantes) : l'ordre de Tab suit ainsi l'ordre de lecture.
    use TextField::{Anamnesis, Conclusion, Diagnosis, Examination, Treatment};
    let rows: &[&[TextField]] = match fields {
        FieldsMode::Single => &[
            &[Anamnesis],
            &[Examination],
            &[Treatment],
            &[Diagnosis],
            &[Conclusion],
        ],
        FieldsMode::Paired => &[
            &[Anamnesis],
            &[Examination, Treatment],
            &[Diagnosis],
            &[Conclusion],
        ],
        FieldsMode::TwoColumns => &[
            &[Anamnesis, Examination],
            &[Treatment, Diagnosis],
            &[Conclusion],
        ],
    };
    let line = |fs: &[TextField]| -> Element<'a, EditorMessage> {
        Row::with_children(fs.iter().map(|&f| field(f)))
            .spacing(16)
            .into()
    };

    let mut body = Column::new().spacing(18).push(header);
    for fs in rows {
        body = body.push(line(fs));
    }
    let mut body = body.push(
        button(
            text(if editor.show_spheres {
                "▾ Questionnaire des sphères"
            } else {
                "▸ Questionnaire des sphères"
            })
            .font(SEMIBOLD)
            .color(c.accent_text),
        )
        .padding(0)
        .style(style::tab(c, true))
        .on_press(EditorMessage::ToggleSpheres),
    );

    if editor.show_spheres {
        // Les six sphères : deux par ligne, une seule si l'éditeur est étroit.
        let per_row = if fields == FieldsMode::Single { 1 } else { 2 };
        let rows = TextField::SPHERES.chunks(per_row).map(line);
        body = body.push(Column::with_children(rows).spacing(16));
    }

    container(column![body, footer(c, editor, deletable, closing)].spacing(22))
        .padding([20, 22])
        .width(Length::Fill)
        .max_width(max_width)
        .style(style::card(c))
        .into()
}

/// L'identifiant du champ, pour lui rendre le focus (`operation::focus`).
pub fn field_id(field: TextField) -> iced::widget::Id {
    iced::widget::Id::from(format!("consultation-{}", field.label()))
}

/// Un champ texte multi-ligne avec son libellé.
fn field<'a>(
    c: &'static Colors,
    editor: &'a ConsultationEditor,
    field: TextField,
    closed: bool,
    vim: &VimView,
) -> Element<'a, EditorMessage> {
    let placeholder = if closed { "—" } else { "…" };
    column![
        row![
            text(field.label()).size(13).font(SEMIBOLD).color(c.text),
            space::horizontal(),
            mode_indicator(c, vim, VimTarget::Consultation(field)),
        ]
        .align_y(Alignment::Center),
        vim_editor(
            c,
            &editor.contents[field as usize],
            vim,
            VimTarget::Consultation(field),
            Some(field_id(field)),
            move |action| EditorMessage::Edit(field, action),
            move |key| EditorMessage::Vim(field, key),
        )
        .placeholder(placeholder)
        .min_height(72)
        .padding(10),
    ]
    .spacing(6)
    .width(Length::Fill)
    .into()
}

fn footer<'a>(
    c: &'static Colors,
    editor: &'a ConsultationEditor,
    deletable: bool,
    closing: bool,
) -> Element<'a, EditorMessage> {
    let status = match (editor.dirty, editor.last_saved) {
        (true, _) => "Modifications en cours…".to_string(),
        (false, Some(time)) => format!("✓ Enregistré à {}", time.format("%H:%M:%S")),
        (false, None) => "✓ Enregistré".to_string(),
    };

    let action = if editor.editing {
        row![
            text("Édition en cours").font(SEMIBOLD).color(c.muted),
            button(text("Fin de l'édition").font(SEMIBOLD))
                .padding([10, 18])
                .style(style::primary_button(c))
                .on_press(EditorMessage::EndEdit),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
    } else if editor.consultation.is_closed() {
        row![
            text("Consultation clôturée").font(SEMIBOLD).color(c.muted),
            button(text("Éditer la consultation").font(SEMIBOLD))
                .padding([10, 16])
                .style(style::secondary_button(c))
                .on_press(EditorMessage::StartEdit),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
    } else if deletable && editor.confirm_delete {
        row![
            text("Supprimer définitivement cette consultation ?")
                .font(SEMIBOLD)
                .color(c.danger),
            button(text("Annuler").font(SEMIBOLD))
                .padding([10, 16])
                .style(style::secondary_button(c))
                .on_press(EditorMessage::AbortDelete),
            button(text("Supprimer").font(SEMIBOLD))
                .padding([10, 16])
                .style(style::alert_button(c, true))
                .on_press(EditorMessage::Delete),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
    } else {
        let mut actions = row![].spacing(12).align_y(Alignment::Center);
        if deletable {
            actions = actions.push(
                button(text("Supprimer…").font(SEMIBOLD))
                    .padding([10, 16])
                    .style(style::alert_button(c, false))
                    .on_press(EditorMessage::AskDelete),
            );
        }
        actions.push(
            button(text("Clôturer la consultation").font(SEMIBOLD))
                .padding([10, 18])
                .style(style::primary_button(c))
                // Déjà ouvert : le formulaire est juste en dessous.
                .on_press_maybe((!closing).then_some(EditorMessage::Close)),
        )
    };

    row![
        text(status).size(13).color(c.muted),
        space::horizontal(),
        action
    ]
    .align_y(Alignment::Center)
    .into()
}

/// La colonne chronologique des consultations du patient.
pub fn timeline<'a, M: Clone + 'a>(
    c: &'static Colors,
    consultations: &'a [Consultation],
    open: Option<i64>,
    on_new: M,
    on_select: impl Fn(i64) -> M,
    // Nom du praticien à afficher (quand ce n'est pas le praticien connecté :
    // les dossiers étant partagés, on voit qui a reçu le patient).
    author: impl Fn(&Consultation) -> Option<String>,
) -> Element<'a, M> {
    let items = consultations.iter().filter_map(|consultation| {
        // `?` dans une closure de `filter_map` : saute les entrées sans id.
        let id = consultation.id?;
        let reason = if consultation.reason.trim().is_empty() {
            "Sans motif".to_string()
        } else {
            consultation.reason.clone()
        };
        let mut line = row![
            text(consultation.date.format("%d/%m/%Y").to_string())
                .font(SEMIBOLD)
                .color(c.text)
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if !consultation.is_closed() {
            line = line.push(
                container(
                    text("En cours")
                        .size(11)
                        .font(SEMIBOLD)
                        .color(c.accent_text),
                )
                .padding([2, 6])
                .style(style::tag(c, c.accent_soft)),
            );
        }
        let mut details = column![line, text(reason).size(13).color(c.muted)].spacing(2);
        if let Some(name) = author(consultation) {
            details = details.push(text(format!("par {name}")).size(12).color(c.muted));
        }
        Some(
            button(details)
                .width(Length::Fill)
                .padding([10, 12])
                .style(style::list_item(c, open == Some(id)))
                .on_press(on_select(id))
                .into(),
        )
    });

    column![
        button(text("+ Nouvelle consultation").font(SEMIBOLD))
            .width(Length::Fill)
            .padding([10, 14])
            .style(style::primary_button(c))
            .on_press(on_new),
        Column::with_children(items).spacing(4),
    ]
    .spacing(14)
    .width(layout::SESSIONS_COLUMN)
    .into()
}

/// Une séance du sélecteur des séances repliées.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionChoice {
    pub id: i64,
    label: String,
}

impl std::fmt::Display for SessionChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// Les séances repliées (fenêtre trop étroite pour la colonne) : un menu
/// des séances et « + Nouvelle consultation », au-dessus de l'éditeur. Mêmes
/// informations et mêmes messages que `timeline`.
pub fn sessions_bar<'a, M: Clone + 'a>(
    c: &'static Colors,
    consultations: &'a [Consultation],
    open: Option<i64>,
    on_new: M,
    on_select: impl Fn(i64) -> M + 'a,
    author: impl Fn(&Consultation) -> Option<String>,
) -> Element<'a, M> {
    let choices: Vec<SessionChoice> = consultations
        .iter()
        .filter_map(|consultation| {
            let id = consultation.id?;
            let mut label = format!(
                "{} · {}",
                consultation.date.format("%d/%m/%Y"),
                if consultation.reason.trim().is_empty() {
                    "Sans motif"
                } else {
                    consultation.reason.trim()
                }
            );
            if !consultation.is_closed() {
                label.push_str(" · En cours");
            }
            if let Some(name) = author(consultation) {
                label.push_str(&format!(" · par {name}"));
            }
            Some(SessionChoice { id, label })
        })
        .collect();
    let current = choices.iter().find(|s| Some(s.id) == open).cloned();
    let count = choices.len();

    row![
        pick_list(choices, current, move |s: SessionChoice| on_select(s.id))
            .placeholder("Choisir une séance")
            .padding([8, 12])
            .width(Length::Fill)
            .style(style::dropdown(c))
            .menu_style(style::dropdown_menu(c)),
        text(match count {
            0 | 1 => format!("{count} séance"),
            n => format!("{n} séances"),
        })
        .size(13)
        .color(c.muted),
        button(text("+ Nouvelle consultation").font(SEMIBOLD))
            .padding([10, 14])
            .style(style::primary_button(c))
            .on_press(on_new),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

/// Rien à afficher : aucune consultation pour ce patient.
pub fn empty<'a, M: 'a>(c: &'static Colors) -> Element<'a, M> {
    container(
        column![
            text("Aucune consultation")
                .size(16)
                .font(BOLD)
                .color(c.text),
            text("Créez la première avec « Nouvelle consultation ».").color(c.muted),
        ]
        .spacing(6),
    )
    .padding([20, 22])
    .width(Length::Fill)
    .style(style::card(c))
    .into()
}

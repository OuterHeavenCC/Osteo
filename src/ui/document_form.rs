//! Ajout ou modification d'un document du dossier patient.
//!
//! Comme pour les antécédents, on enregistre explicitement (« Enregistrer » /
//! « Annuler ») : l'ajout d'un fichier est un acte ponctuel, qu'on veut
//! relire avant de valider. Le formulaire a son petit cycle Elm
//! (`DocumentForm`, `DocumentMessage`, `update`) ; `Save` et `Cancel` sont
//! traités par l'application.

use chrono::NaiveDate;
use iced::widget::{button, column, container, row, space, text, text_editor, text_input};
use iced::{Alignment, Element, Length};

use super::style;
use crate::model::document::{Document, DocumentFields, DocumentFile, human_size, kind_label};
use crate::theme::{BOLD, Colors, SEMIBOLD};
use crate::ui::vim::{mode_indicator, vim_editor};
use crate::vim::{VimKey, VimTarget, VimView};

/// Format de saisie des dates, comme dans la fiche patient.
const DATE_FORMAT: &str = "%d/%m/%Y";

#[derive(Debug, Clone)]
pub enum DocumentMessage {
    Name(String),
    Date(String),
    Description(text_editor::Action),
    /// Une touche pour le mode Vim (traitée par l'application).
    DescriptionVim(VimKey),
    Save,
    Cancel,
}

/// Ce que l'on enregistre : un nouveau fichier, ou un document existant.
enum Target {
    New(DocumentFile),
    Existing(i64),
}

pub struct DocumentForm {
    target: Target,
    name: String,
    /// La date telle que saisie (`JJ/MM/AAAA`), contrôlée à l'enregistrement.
    date: String,
    description: text_editor::Content,
    pub error: Option<String>,
}

impl DocumentForm {
    /// Formulaire d'ajout pour un fichier déjà contrôlé : le nom proposé est
    /// celui du fichier, la date celle du jour.
    pub fn new(name: String, file: DocumentFile, today: NaiveDate) -> Self {
        Self {
            target: Target::New(file),
            name,
            date: today.format(DATE_FORMAT).to_string(),
            description: text_editor::Content::new(),
            error: None,
        }
    }

    /// Formulaire de modification, pré-rempli.
    pub fn edit(document: &Document) -> Self {
        Self {
            target: Target::Existing(document.id),
            name: document.name.clone(),
            date: document.date.format(DATE_FORMAT).to_string(),
            description: text_editor::Content::with_text(&document.description),
            error: None,
        }
    }

    pub fn update(&mut self, message: DocumentMessage) {
        match message {
            DocumentMessage::Name(value) => self.name = value,
            DocumentMessage::Date(value) => self.date = value,
            DocumentMessage::Description(action) => self.description.perform(action),
            // Traités par l'application.
            DocumentMessage::Save
            | DocumentMessage::Cancel
            | DocumentMessage::DescriptionVim(_) => {}
        }
    }

    /// La description, pour le mode Vim.
    pub fn description_mut(&mut self) -> &mut text_editor::Content {
        &mut self.description
    }

    /// Le fichier à ajouter (`None` en modification).
    pub fn file(&self) -> Option<&DocumentFile> {
        match &self.target {
            Target::New(file) => Some(file),
            Target::Existing(_) => None,
        }
    }

    /// Le document modifié (`None` en ajout).
    pub fn document_id(&self) -> Option<i64> {
        match self.target {
            Target::Existing(id) => Some(id),
            Target::New(_) => None,
        }
    }

    /// Contrôle la saisie et renvoie les valeurs à enregistrer.
    pub fn validate(&self) -> Result<DocumentFields, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("Le nom est obligatoire.".to_string());
        }
        let date = NaiveDate::parse_from_str(self.date.trim(), DATE_FORMAT)
            .map_err(|_| "Date invalide (JJ/MM/AAAA).".to_string())?;
        Ok(DocumentFields {
            name: name.to_string(),
            date,
            description: self.description.text().trim_end().to_string(),
        })
    }
}

pub fn view<'a>(
    c: &'static Colors,
    form: &'a DocumentForm,
    vim: &VimView,
) -> Element<'a, DocumentMessage> {
    let title = if form.file().is_some() {
        "Nouveau document"
    } else {
        "Modifier le document"
    };
    let mut body = column![text(title).size(16).font(BOLD).color(c.text)].spacing(16);

    // En ajout, un rappel du fichier choisi.
    if let Some(file) = form.file() {
        body = body.push(
            text(format!(
                "{} · {}",
                kind_label(file.format),
                human_size(file.data.len())
            ))
            .size(13)
            .color(c.muted),
        );
    }
    if let Some(error) = &form.error {
        body = body.push(
            container(text(error.as_str()).color(c.danger))
                .padding([10, 14])
                .width(Length::Fill)
                .style(style::danger_banner(c)),
        );
    }

    let name = column![
        text("Nom *").size(13).font(SEMIBOLD).color(c.text),
        text_input("Compte rendu de radiologie…", &form.name)
            .on_input(DocumentMessage::Name)
            .padding([10, 12])
            .style(style::input(c)),
    ]
    .spacing(6)
    .width(Length::Fill);
    let date = column![
        text("Date *").size(13).font(SEMIBOLD).color(c.text),
        text_input("JJ/MM/AAAA", &form.date)
            .on_input(DocumentMessage::Date)
            .padding([10, 12])
            .style(style::input(c)),
    ]
    .spacing(6)
    .width(160);
    let description = column![
        row![
            text("Description").size(13).font(SEMIBOLD).color(c.text),
            space::horizontal(),
            mode_indicator(c, vim, VimTarget::DocumentDescription),
        ]
        .align_y(Alignment::Center),
        vim_editor(
            c,
            &form.description,
            vim,
            VimTarget::DocumentDescription,
            None,
            DocumentMessage::Description,
            DocumentMessage::DescriptionVim,
        )
        .placeholder("…")
        .min_height(80)
        .padding(10),
    ]
    .spacing(6);

    let actions = row![
        space::horizontal(),
        button(text("Annuler").font(SEMIBOLD))
            .padding([10, 16])
            .style(style::secondary_button(c))
            .on_press(DocumentMessage::Cancel),
        button(text("Enregistrer").font(SEMIBOLD))
            .padding([10, 18])
            .style(style::primary_button(c))
            .on_press(DocumentMessage::Save),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    container(
        body.push(row![name, date].spacing(16))
            .push(description)
            .push(actions),
    )
    .padding([18, 22])
    .width(Length::Fill)
    .max_width(super::layout::FORM_MAX)
    .style(style::card(c))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::document::ImageFormat;
    use iced::widget::text_editor::{Action, Edit};

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 27).unwrap()
    }

    fn form() -> DocumentForm {
        let file = DocumentFile {
            format: ImageFormat::Pdf,
            data: b"%PDF".to_vec(),
        };
        DocumentForm::new("radio".into(), file, today())
    }

    #[test]
    fn valeurs_par_defaut() {
        let f = form();
        let fields = f.validate().unwrap();
        assert_eq!(fields.name, "radio");
        assert_eq!(fields.date, today());
        assert_eq!(fields.description, "");
        assert!(f.file().is_some());
        assert_eq!(f.document_id(), None);
    }

    #[test]
    fn saisie_controlee() {
        let mut f = form();
        f.update(DocumentMessage::Name("   ".into()));
        assert_eq!(f.validate().unwrap_err(), "Le nom est obligatoire.");

        f.update(DocumentMessage::Name("Radio lombaire".into()));
        f.update(DocumentMessage::Date("31/02/2026".into()));
        assert_eq!(f.validate().unwrap_err(), "Date invalide (JJ/MM/AAAA).");

        f.update(DocumentMessage::Date("12/03/2026".into()));
        for ch in "L4-L5\n\n".chars() {
            f.update(DocumentMessage::Description(Action::Edit(Edit::Insert(ch))));
        }
        let fields = f.validate().unwrap();
        assert_eq!(fields.date, NaiveDate::from_ymd_opt(2026, 3, 12).unwrap());
        assert_eq!(fields.description, "L4-L5", "lignes vides finales retirées");
    }

    #[test]
    fn modification_pre_remplie() {
        let document = Document {
            id: 4,
            patient_id: 1,
            name: "Écho".into(),
            date: NaiveDate::from_ymd_opt(2026, 1, 5).unwrap(),
            description: "Épaule droite".into(),
            format: ImageFormat::Jpg,
            size: 10,
            added_by: None,
            added_at: today().and_hms_opt(9, 0, 0).unwrap(),
        };
        let f = DocumentForm::edit(&document);
        assert_eq!(f.document_id(), Some(4));
        assert!(f.file().is_none());
        let fields = f.validate().unwrap();
        assert_eq!(
            (
                fields.name.as_str(),
                fields.date,
                fields.description.as_str()
            ),
            ("Écho", document.date, "Épaule droite")
        );
    }
}

//! L'administration : statut d'administrateur, retrait d'un praticien,
//! suppression d'un cabinet. Les boutons sont sur la page « Paramètres »
//! (`SettingsMessage::Admin`) ; ce module décrit les messages et les deux
//! fenêtres de confirmation. Tout est traité par l'application, qui vérifie
//! que le praticien connecté est administrateur.

use iced::widget::{Column, button, column, container, row, scrollable, space, text};
use iced::{Alignment, Element, Length};

use super::style;
use crate::db::{CabinetSummary, RetirementSummary};
use crate::theme::{BOLD, Colors, SEMIBOLD};

#[derive(Debug, Clone)]
pub enum AdminMessage {
    /// Donne (`true`) ou retire le statut d'administrateur à un praticien.
    ToggleAdmin(i64, bool),
    /// « Retirer… » : ouvre la confirmation du retrait.
    AskRetire(i64),
    /// « Réintégrer » un praticien retiré.
    Reinstate(i64),
    /// « Supprimer… » : ouvre la confirmation de la suppression du cabinet.
    AskDeleteCabinet(i64),
    /// « Rétablir » un cabinet supprimé.
    RestoreCabinet(i64),
    /// Bouton de confirmation de la fenêtre ouverte.
    Confirm,
    /// « Annuler » ou Échap.
    Abort,
}

/// La fenêtre de confirmation ouverte.
pub enum AdminForm {
    Retire {
        id: i64,
        summary: RetirementSummary,
        error: Option<String>,
    },
    DeleteCabinet {
        id: i64,
        summary: CabinetSummary,
        error: Option<String>,
    },
}

impl AdminForm {
    pub fn set_error(&mut self, message: String) {
        match self {
            AdminForm::Retire { error, .. } | AdminForm::DeleteCabinet { error, .. } => {
                *error = Some(message)
            }
        }
    }
}

/// « 1 facture », « 3 factures ».
fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n > 1 { many } else { one })
}

/// « 12 consultations (dont 1 en cours), 9 factures et 1 avoir ».
fn retirement_counts(s: &RetirementSummary) -> String {
    let mut consultations = plural(s.consultations, "consultation", "consultations");
    if s.in_progress > 0 {
        consultations.push_str(&format!(" (dont {} en cours)", s.in_progress));
    }
    let mut parts = vec![consultations, plural(s.invoices, "facture", "factures")];
    if s.credit_notes > 0 {
        parts.push(plural(s.credit_notes, "avoir", "avoirs"));
    }
    let last = parts.pop().unwrap_or_default();
    if parts.is_empty() {
        last
    } else {
        format!("{} et {last}", parts.join(", "))
    }
}

/// Les phrases de la fenêtre : (titre, paragraphes, bouton de confirmation).
fn content(form: &AdminForm) -> (String, Vec<String>, &'static str) {
    match form {
        AdminForm::Retire { summary: s, .. } => {
            let mut lines = vec![
                format!(
                    "{}. Tout est conservé : ses factures restent consultables par un \
                     administrateur depuis la page Factures.",
                    retirement_counts(s)
                ),
                format!(
                    "{} ne pourra plus se connecter. « Réintégrer » annule ce retrait.",
                    s.name
                ),
            ];
            if s.is_admin {
                lines.push("Son statut d'administrateur lui sera aussi retiré.".into());
            }
            lines.push("Une copie de sécurité sera faite juste avant.".into());
            (format!("Retirer {} ?", s.name), lines, "Retirer")
        }
        AdminForm::DeleteCabinet { summary: s, .. } => {
            let mut lines = vec![if s.used() {
                format!(
                    "{} et {} y ont été faites : elles le gardent. Le cabinet ne sera plus \
                     proposé. « Rétablir » annule cette suppression.",
                    plural(s.consultations, "consultation", "consultations"),
                    plural(s.invoices, "facture", "factures"),
                )
            } else {
                "Ce cabinet n'a jamais servi : il sera effacé.".into()
            }];
            if !s.default_for.is_empty() {
                lines.push(format!(
                    "Cabinet par défaut de : {}.",
                    s.default_for.join(", ")
                ));
            }
            lines.push("Une copie de sécurité sera faite juste avant.".into());
            (
                format!("Supprimer le cabinet « {} » ?", s.name),
                lines,
                "Supprimer",
            )
        }
    }
}

pub fn view<'a>(c: &'static Colors, form: &'a AdminForm) -> Element<'a, AdminMessage> {
    let (title, lines, confirm) = content(form);
    let error = match form {
        AdminForm::Retire { error, .. } | AdminForm::DeleteCabinet { error, .. } => error,
    };

    let mut col = Column::new()
        .spacing(14)
        .push(text(title).size(18).font(BOLD).color(c.text));
    for line in lines {
        col = col.push(text(line).size(14).color(c.text));
    }
    if let Some(error) = error {
        col = col.push(
            container(text(error.as_str()).color(c.danger))
                .padding([10, 14])
                .width(Length::Fill)
                .style(style::danger_banner(c)),
        );
    }
    col = col.push(
        row![
            space::horizontal(),
            button(text("Annuler").font(SEMIBOLD))
                .padding([10, 16])
                .style(style::secondary_button(c))
                .on_press(AdminMessage::Abort),
            button(text(confirm).font(SEMIBOLD))
                .padding([10, 18])
                .style(style::alert_button(c, true))
                .on_press(AdminMessage::Confirm),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    );

    container(scrollable(column![col].padding(4)))
        .padding([22, 26])
        .max_width(600)
        .style(style::card(c))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn retirement(in_progress: usize, credit_notes: usize, is_admin: bool) -> AdminForm {
        AdminForm::Retire {
            id: 2,
            summary: RetirementSummary {
                name: "Alex Martin".into(),
                consultations: 12,
                in_progress,
                invoices: 9,
                credit_notes,
                is_admin,
            },
            error: None,
        }
    }

    #[test]
    fn textes_du_retrait() {
        let (title, lines, confirm) = content(&retirement(1, 1, true));
        assert_eq!(title, "Retirer Alex Martin ?");
        assert!(lines[0].starts_with("12 consultations (dont 1 en cours), 9 factures et 1 avoir."));
        assert!(lines.iter().any(|l| l.contains("statut d'administrateur")));
        assert_eq!(confirm, "Retirer");

        let (_, lines, _) = content(&retirement(0, 0, false));
        assert!(lines[0].starts_with("12 consultations et 9 factures."));
        assert!(!lines.iter().any(|l| l.contains("statut d'administrateur")));
    }

    #[test]
    fn textes_de_la_suppression_de_cabinet() {
        let form = |consultations, default_for: Vec<String>| AdminForm::DeleteCabinet {
            id: 1,
            summary: CabinetSummary {
                name: "Bellecour".into(),
                consultations,
                invoices: 0,
                default_for,
            },
            error: None,
        };
        let (title, lines, _) = content(&form(0, vec![]));
        assert_eq!(title, "Supprimer le cabinet « Bellecour » ?");
        assert!(lines[0].contains("jamais servi"));

        let (_, lines, _) = content(&form(3, vec!["Alex Martin".into()]));
        assert!(lines[0].starts_with("3 consultations et 0 facture y ont été faites"));
        assert!(
            lines
                .iter()
                .any(|l| l == "Cabinet par défaut de : Alex Martin.")
        );
    }
}

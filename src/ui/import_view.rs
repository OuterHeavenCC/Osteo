//! Écrans de l'import d'une base venant d'un autre logiciel.
//!
//! Le parcours : choix du logiciel → choix du dossier → analyse (en tâche de
//! fond) → résumé (rien n'est encore écrit) → import → compte rendu.

use std::sync::Arc;

use iced::widget::{Column, Row, button, column, container, row, scrollable, space, text};
use iced::{Alignment, Element, Length};

use super::style;
use crate::import::{Analysis, ImportOptions, ImportPlan, Report, Source, Warning};
use crate::theme::{BOLD, Colors, SEMIBOLD};

/// Nombre d'avertissements affichés à l'écran (tous sont dans le compte rendu).
const SHOWN_WARNINGS: usize = 10;

/// Où en est l'import.
pub enum ImportScreen {
    ChooseSource,
    Analyzing(Source),
    Summary {
        /// `Arc` : le plan (contenu des documents compris) n'est jamais copié.
        plan: Arc<ImportPlan>,
        analysis: Analysis,
        options: ImportOptions,
    },
    Done(Report),
    Failed(String),
}

#[derive(Debug, Clone)]
pub enum ImportMessage {
    SourceChosen(Source),
    /// Le praticien de la base source qui correspond au praticien connecté.
    LinkCurrent(Option<i64>),
    Confirm,
    SaveReport,
    Close,
}

pub fn view<'a>(c: &'static Colors, screen: &'a ImportScreen) -> Element<'a, ImportMessage> {
    let body: Element<'a, ImportMessage> = match screen {
        ImportScreen::ChooseSource => choose_source(c),
        ImportScreen::Analyzing(source) => column![
            text(format!("Lecture de la base {}…", source.label())).color(c.text),
            text("La base d'origine n'est jamais modifiée.")
                .size(13)
                .color(c.muted),
        ]
        .spacing(8)
        .into(),
        ImportScreen::Summary {
            analysis, options, ..
        } => summary(c, analysis, options),
        ImportScreen::Done(report) => done(c, report),
        ImportScreen::Failed(message) => column![
            container(text(message.as_str()).color(c.danger))
                .padding([10, 14])
                .width(Length::Fill)
                .style(style::danger_banner(c)),
            row![
                space::horizontal(),
                secondary(c, "Fermer", ImportMessage::Close)
            ],
        ]
        .spacing(16)
        .into(),
    };

    scrollable(
        container(
            column![
                text("Importer une base de données depuis un autre logiciel")
                    .size(22)
                    .font(BOLD)
                    .color(c.text),
                container(body)
                    .padding([18, 22])
                    .width(Length::Fill)
                    .style(style::card(c)),
            ]
            .spacing(20)
            .max_width(super::layout::FORM_MAX),
        )
        .padding([24, 32]),
    )
    .height(Length::Fill)
    .into()
}

fn secondary<'a>(
    c: &'static Colors,
    label: &'a str,
    message: ImportMessage,
) -> Element<'a, ImportMessage> {
    button(text(label).font(SEMIBOLD))
        .padding([8, 14])
        .style(style::secondary_button(c))
        .on_press(message)
        .into()
}

fn choose_source<'a>(c: &'static Colors) -> Element<'a, ImportMessage> {
    let sources = Column::with_children(Source::ALL.into_iter().map(|source| {
        row![
            column![
                text(source.label()).font(SEMIBOLD).color(c.text),
                text(source.hint()).size(13).color(c.muted),
            ]
            .spacing(4)
            .width(Length::Fill),
            button(text("Choisir le dossier…").font(SEMIBOLD))
                .padding([8, 14])
                .style(style::primary_button(c))
                .on_press(ImportMessage::SourceChosen(source)),
        ]
        .spacing(16)
        .align_y(Alignment::Center)
        .into()
    }))
    .spacing(12);
    column![
        text("Depuis quel logiciel ?").size(16).font(BOLD).color(c.text),
        text("L'import n'est possible que dans un Osteo qui ne contient encore ni patient ni facture. Une sauvegarde de sécurité est faite juste avant.")
            .size(13)
            .color(c.muted),
        sources,
        row![space::horizontal(), secondary(c, "Annuler", ImportMessage::Close)],
    ]
    .spacing(16)
    .into()
}

fn counts<'a>(c: &'static Colors, counts: &[(&'static str, usize)]) -> Element<'a, ImportMessage> {
    Column::with_children(counts.iter().map(|(label, n)| {
        row![
            text(*label).color(c.muted).width(200),
            text(n.to_string()).font(SEMIBOLD).color(c.text),
        ]
        .spacing(12)
        .into()
    }))
    .spacing(6)
    .into()
}

fn warnings<'a>(c: &'static Colors, list: &[Warning]) -> Element<'a, ImportMessage> {
    if list.is_empty() {
        return text("Aucun avertissement.").size(13).color(c.muted).into();
    }
    let mut col = Column::new().spacing(4).push(
        text(format!("Avertissements ({})", list.len()))
            .font(SEMIBOLD)
            .color(c.text),
    );
    for w in list.iter().take(SHOWN_WARNINGS) {
        col = col.push(text(format!("• {w}")).size(13).color(c.muted));
    }
    if list.len() > SHOWN_WARNINGS {
        col = col.push(
            text(format!(
                "… et {} autre(s), détaillés dans le compte rendu.",
                list.len() - SHOWN_WARNINGS
            ))
            .size(13)
            .color(c.muted),
        );
    }
    col.into()
}

fn summary<'a>(
    c: &'static Colors,
    a: &'a Analysis,
    options: &ImportOptions,
) -> Element<'a, ImportMessage> {
    let mut col = column![
        text("Voici ce qui sera importé. Rien n'est encore modifié.").color(c.text),
        counts(c, &a.counts),
        text(format!("Total facturé : {}", a.total)).color(c.text),
    ]
    .spacing(14);

    if let Some((number, date)) = &a.last_number {
        let next = a.next_number.as_deref().unwrap_or("—");
        col = col.push(
            text(format!(
                "Dernière facture : {number} ({}) — prochaine facture Osteo : {next}",
                date.format("%d/%m/%Y")
            ))
            .color(c.text),
        );
    }

    if !a.practitioners.is_empty() {
        let mut choices = Row::new().spacing(8).push(
            button(text("Aucun").size(13))
                .padding([6, 12])
                .style(style::choice(c, options.link_current_to.is_none()))
                .on_press(ImportMessage::LinkCurrent(None)),
        );
        for (id, name) in &a.practitioners {
            choices = choices.push(
                button(text(name.as_str()).size(13))
                    .padding([6, 12])
                    .style(style::choice(c, options.link_current_to == Some(*id)))
                    .on_press(ImportMessage::LinkCurrent(Some(*id))),
            );
        }
        col = col.push(
            column![
                text("Vous êtes :").font(SEMIBOLD).color(c.text),
                choices.wrap(),
                text("Vos consultations et factures LibreOsteo vous seront rattachées ; les autres praticiens choisiront leur mot de passe à leur première connexion.")
                    .size(12)
                    .color(c.muted),
            ]
            .spacing(8),
        );
    }

    col.push(super::hline(c))
        .push(warnings(c, &a.warnings))
        .push(
            row![
                space::horizontal(),
                secondary(c, "Annuler", ImportMessage::Close),
                button(text("Importer").font(SEMIBOLD))
                    .padding([8, 16])
                    .style(style::primary_button(c))
                    .on_press(ImportMessage::Confirm),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .into()
}

fn done<'a>(c: &'static Colors, report: &'a Report) -> Element<'a, ImportMessage> {
    let mut col = column![
        text("Import terminé.").size(16).font(BOLD).color(c.text),
        counts(c, &report.counts),
    ]
    .spacing(14);
    if let Some(path) = &report.backup {
        col = col.push(
            text(format!(
                "Sauvegarde de sécurité des données d'avant l'import : {}",
                path.display()
            ))
            .size(13)
            .color(c.muted),
        );
    }
    col.push(super::hline(c))
        .push(warnings(c, &report.warnings))
        .push(
            row![
                space::horizontal(),
                secondary(c, "Enregistrer le compte rendu…", ImportMessage::SaveReport),
                button(text("Fermer").font(SEMIBOLD))
                    .padding([8, 16])
                    .style(style::primary_button(c))
                    .on_press(ImportMessage::Close),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .into()
}

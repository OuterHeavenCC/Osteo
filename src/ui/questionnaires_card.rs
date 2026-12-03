//! La carte « Questionnaires » de l'éditeur de consultation : les
//! questionnaires recommandés (avec leurs raisons) ou tout le catalogue, les
//! résultats de la séance et leur évolution.

use iced::widget::{Column, Row, button, column, container, row, space, text};
use iced::{Alignment, Color, Element, Length};

use super::consultation_editor::{ConsultationEditor, EditorMessage, QuestionnaireTab};
use super::flags_card::{color_dot, dot, frame};
use super::style;
use crate::model::consultation::TextField;
use crate::model::questionnaire::recommend::{self, Reason, RecommendInput};
use crate::model::questionnaire::{
    Category, Level, Questionnaire, QuestionnaireResult, catalogue, scoring,
};
use crate::theme::{Colors, SEMIBOLD};

/// Couleurs (texte, fond) d'un niveau d'interprétation.
pub fn level_colors(c: &'static Colors, level: Level) -> (Color, Color) {
    match level {
        Level::Low => (c.accent_text, c.accent_soft),
        Level::Moderate => (c.warning, c.warning_soft),
        Level::High => (c.danger, c.danger_soft),
        Level::Neutral => (c.text, c.chip),
    }
}

/// Une étiquette colorée selon le niveau (« Risque moyen »).
pub fn level_badge<'a, M: 'a>(c: &'static Colors, level: Level, label: String) -> Element<'a, M> {
    let (fg, bg) = level_colors(c, level);
    container(text(label).size(12).font(SEMIBOLD).color(fg))
        .padding([2, 8])
        .style(style::tag(c, bg))
        .into()
}

pub fn view<'a>(
    c: &'static Colors,
    editor: &'a ConsultationEditor,
    closed: bool,
) -> Element<'a, EditorMessage> {
    // Recalculées à chaque affichage : elles suivent la frappe.
    let anamnesis = editor.text(TextField::Anamnesis);
    let template = editor
        .applied_template()
        .map(|t| (t.name.as_str(), t.questionnaires.as_slice()));
    let recs = recommend::recommend(&RecommendInput {
        reason: editor.reason(),
        anamnesis: &anamnesis,
        flags: editor.flags(),
        template,
    });

    let header = row![
        text("Questionnaires").font(SEMIBOLD).color(c.text),
        space::horizontal(),
        text(format!("{} dans le catalogue", catalogue().len()))
            .size(12)
            .color(c.muted),
    ]
    .align_y(Alignment::Center);

    let tab = |label: String, which: QuestionnaireTab| {
        button(text(label).size(12))
            .padding([4, 12])
            .style(style::choice(c, editor.tab == which))
            .on_press(EditorMessage::QuestionnaireTab(which))
    };
    let recommended = if recs.is_empty() {
        "Recommandés".to_string()
    } else {
        format!("Recommandés ({})", recs.len())
    };
    let tabs = row![
        tab(recommended, QuestionnaireTab::Recommended),
        tab("Tous".to_string(), QuestionnaireTab::All),
    ]
    .spacing(6);

    let mut card = Column::new().spacing(10).push(header).push(tabs);
    match editor.tab {
        QuestionnaireTab::Recommended if recs.is_empty() => {
            card = card.push(
                text(
                    "Rien de particulier pour l'instant. Les recommandations apparaissent \
                     avec le motif, l'anamnèse, les drapeaux cochés ou le modèle appliqué.",
                )
                .size(13)
                .color(c.muted),
            );
        }
        QuestionnaireTab::Recommended => {
            for r in recs.iter().take(recommend::SHOWN) {
                if let Some(q) = crate::model::questionnaire::by_code(r.code) {
                    card = card.push(test_card(c, editor, q, &r.reasons, closed));
                }
            }
            if recs.len() > recommend::SHOWN {
                card = card.push(
                    text(format!(
                        "+ {} autre(s) dans « Tous ».",
                        recs.len() - recommend::SHOWN
                    ))
                    .size(12)
                    .color(c.muted),
                );
            }
        }
        QuestionnaireTab::All => {
            let filter = |label: &'static str, value: Option<Category>| {
                button(text(label).size(12))
                    .padding([2, 9])
                    .style(style::choice(c, editor.filter == value))
                    .on_press(EditorMessage::QuestionnaireFilter(value))
            };
            let mut filters = Row::new().spacing(6).push(filter("Tous", None));
            for category in Category::ALL {
                filters = filters.push(filter(category.label(), Some(category)));
            }
            card = card.push(filters.wrap().vertical_spacing(6));
            for q in catalogue()
                .iter()
                .filter(|q| editor.filter.is_none_or(|f| f == q.category))
            {
                let reasons = recs
                    .iter()
                    .find(|r| r.code == q.code)
                    .map_or(&[][..], |r| r.reasons.as_slice());
                card = card.push(test_card(c, editor, q, reasons, closed));
            }
        }
    }

    if !editor.results.is_empty() {
        card = card.push(results_box(c, editor, closed));
    }
    card = card.push(
        text("Aide à la décision : ne remplace pas le jugement clinique.")
            .size(11)
            .color(c.muted),
    );
    frame(c, card.into())
}

/// La carte d'un questionnaire : nom, ce qu'il mesure, raisons, dernier
/// résultat, bouton « Remplir ».
fn test_card<'a>(
    c: &'static Colors,
    editor: &'a ConsultationEditor,
    q: &'static Questionnaire,
    reasons: &[Reason],
    closed: bool,
) -> Element<'a, EditorMessage> {
    let done = editor.results.iter().find(|r| r.questionnaire == q.code);
    let mut name = Row::new()
        .spacing(6)
        .push(text(q.name).size(13).font(SEMIBOLD).color(c.text));
    if !q.full_name.is_empty() {
        name = name.push(text(q.full_name).size(12).color(c.muted));
    }
    let mut actions = Column::new().spacing(4).align_x(Alignment::End);
    if let Some(r) = done {
        actions = actions.push(level_badge(c, r.level, r.label.clone()));
    }
    if !closed {
        let label = if done.is_some() { "Refaire" } else { "Remplir" };
        let b = button(text(label).size(12).font(SEMIBOLD))
            .padding([3, 10])
            .on_press(EditorMessage::OpenQuestionnaire(q.code));
        // Deux styles de types différents : chacun sa branche.
        actions = actions.push(if done.is_some() {
            b.style(style::tab(c, true))
        } else {
            b.style(style::secondary_button(c))
        });
    }
    let mut body = Column::new().spacing(6).push(
        row![
            column![
                name.wrap(),
                text(format!("{} · {}", q.measures, q.meta))
                    .size(12)
                    .color(c.muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            actions,
        ]
        .spacing(8),
    );
    if !reasons.is_empty() {
        let tags = reasons.iter().map(|reason| {
            let mut tag = Row::new().spacing(5).align_y(Alignment::Center);
            if let Reason::Flag(color, _) = reason {
                tag = tag.push(dot(c, color_dot(*color), 8.0));
            }
            tag = tag.push(text(reason.label()).size(11).color(c.text));
            container(tag)
                .padding([1, 8])
                .style(style::tag(c, c.chip))
                .into()
        });
        body = body.push(
            Row::with_children(tags)
                .spacing(5)
                .wrap()
                .vertical_spacing(5),
        );
    }
    if done.is_none()
        && let Some(previous) = editor.previous.get(q.code)
    {
        body = body.push(
            text(format!(
                "Dernière fois ({}) : {} · {}",
                previous.date.format("%d/%m/%Y"),
                previous.result.label,
                previous.result.summary
            ))
            .size(11)
            .color(c.muted),
        );
    }
    container(body)
        .padding([8, 10])
        .width(Length::Fill)
        .style(style::card(c))
        .into()
}

/// « Résultats de la séance » : score, interprétation, évolution.
fn results_box<'a>(
    c: &'static Colors,
    editor: &'a ConsultationEditor,
    closed: bool,
) -> Element<'a, EditorMessage> {
    let mut lines = Column::new().spacing(6).push(
        row![
            text("Résultats de la séance")
                .size(13)
                .font(SEMIBOLD)
                .color(c.text),
            space::horizontal(),
            button(text("Consigner dans l'examen").size(12).font(SEMIBOLD))
                .padding([3, 10])
                .style(style::tab(c, true))
                .on_press_maybe((!closed).then_some(EditorMessage::LogQuestionnaires)),
        ]
        .align_y(Alignment::Center),
    );
    for r in &editor.results {
        lines = lines.push(result_line(c, editor, r));
    }
    lines.into()
}

fn result_line<'a>(
    c: &'static Colors,
    editor: &'a ConsultationEditor,
    r: &QuestionnaireResult,
) -> Element<'a, EditorMessage> {
    let name = crate::model::questionnaire::by_code(&r.questionnaire).map_or("?", |q| q.name);
    let mut what = format!("{name} {}", r.label);
    if let Some(detail) = r.detail() {
        what.push_str(&format!(" ({detail})"));
    }
    let mut left = Column::new()
        .spacing(2)
        .width(Length::Fill)
        .push(text(what).size(13).color(c.text));
    if let Some(previous) = editor.previous.get(&r.questionnaire)
        && let Some(delta) = scoring::trend(&r.scores, &previous.result.scores)
    {
        left = left.push(
            text(format!(
                "{} : {} → aujourd'hui : {} ({delta:+})",
                previous.date.format("%d/%m"),
                previous.result.label,
                r.label
            ))
            .size(11)
            .color(c.muted),
        );
    }
    row![left, level_badge(c, r.level, r.summary.clone())]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

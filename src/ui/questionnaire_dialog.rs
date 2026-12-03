//! La fenêtre de saisie d'un questionnaire : item par item avec le patient,
//! ou score seul (rempli sur papier). Le score et son interprétation se
//! mettent à jour à chaque réponse ; une courte fiche explique comment lire
//! le résultat.
//!
//! La fenêtre ne touche pas la base : « Enregistrer » renvoie le calcul à
//! l'application, qui l'enregistre.

use iced::widget::{Column, Row, button, column, container, row, space, text, text_input};
use iced::{Alignment, Element, Length};

use super::questionnaires_card::level_colors;
use super::style;
use crate::model::questionnaire::{
    Mode, Outcome, Questionnaire, by_code, score_items, score_quick,
};
use crate::theme::{BOLD, Colors, SEMIBOLD};

#[derive(Debug, Clone)]
pub enum DialogMessage {
    Mode(Mode),
    /// Réponse à l'item `.0` : indice de l'option choisie.
    Answer(usize, usize),
    /// Saisie du total n° `.0`.
    Quick(usize, String),
    Save,
    Cancel,
}

/// Ce que l'application doit faire après un message.
#[derive(Debug, Clone, PartialEq)]
pub enum DialogAction {
    None,
    Close,
    /// Enregistrer ce résultat (réponses item par item le cas échéant).
    Save {
        mode: Mode,
        answers: Option<Vec<i32>>,
        outcome: Outcome,
    },
}

pub struct QuestionnaireDialog {
    pub questionnaire: &'static Questionnaire,
    pub mode: Mode,
    /// L'option choisie pour chaque item (son indice), s'il y en a une.
    choices: Vec<Option<usize>>,
    /// Les totaux saisis, en texte (chiffres seulement).
    quick: Vec<String>,
    /// « Enregistrer » a été tenté avec des réponses manquantes : on les
    /// signale.
    show_missing: bool,
}

impl QuestionnaireDialog {
    /// `None` si le code est inconnu.
    pub fn open(code: &str) -> Option<Self> {
        let q = by_code(code)?;
        Some(Self {
            questionnaire: q,
            mode: if q.has_items() {
                Mode::Patient
            } else {
                Mode::Score
            },
            choices: vec![None; q.items.len()],
            quick: vec![String::new(); q.quick_fields.len()],
            show_missing: false,
        })
    }

    /// Les valeurs des réponses données.
    fn answers(&self) -> Vec<Option<i32>> {
        self.questionnaire
            .items
            .iter()
            .zip(&self.choices)
            .map(|(item, choice)| choice.map(|k| item.options[k].1))
            .collect()
    }

    /// Le calcul en cours ; `Err(n)` : il manque `n` réponses ou totaux.
    pub fn outcome(&self) -> Result<Outcome, usize> {
        match self.mode {
            Mode::Patient => score_items(self.questionnaire, &self.answers()),
            Mode::Score => {
                let values: Vec<Option<i32>> = self.quick.iter().map(|v| v.parse().ok()).collect();
                score_quick(self.questionnaire, &values)
            }
        }
    }

    pub fn update(&mut self, message: DialogMessage) -> DialogAction {
        match message {
            DialogMessage::Mode(mode) => {
                // Les saisies de l'autre mode sont gardées.
                if mode == Mode::Score || self.questionnaire.has_items() {
                    self.mode = mode;
                    self.show_missing = false;
                }
            }
            DialogMessage::Answer(item, option) => {
                if let Some(slot) = self.choices.get_mut(item) {
                    *slot = Some(option);
                }
            }
            DialogMessage::Quick(i, value) => {
                let Some(field) = self.questionnaire.quick_fields.get(i) else {
                    return DialogAction::None;
                };
                let digits: String = value.chars().filter(char::is_ascii_digit).take(3).collect();
                // Au-delà du maximum : ramené au maximum dès la frappe. Le
                // minimum n'est appliqué qu'au calcul (on tape « 4 » avant
                // « 45 »).
                self.quick[i] = match digits.parse::<i32>() {
                    Ok(v) if v > field.max => field.max.to_string(),
                    _ => digits,
                };
            }
            DialogMessage::Save => match self.outcome() {
                Ok(outcome) => {
                    let answers = (self.mode == Mode::Patient)
                        .then(|| self.answers().into_iter().flatten().collect());
                    return DialogAction::Save {
                        mode: self.mode,
                        answers,
                        outcome,
                    };
                }
                Err(_) => self.show_missing = true,
            },
            DialogMessage::Cancel => return DialogAction::Close,
        }
        DialogAction::None
    }
}

/// La fenêtre, dans le cadre commun des fenêtres modales.
pub fn view<'a>(
    c: &'static Colors,
    dialog: &'a QuestionnaireDialog,
    window_height: f32,
) -> Element<'a, DialogMessage> {
    let q = dialog.questionnaire;
    let mut body = Column::new().spacing(12).push(
        row![
            text(q.title())
                .size(20)
                .font(BOLD)
                .color(c.text)
                .width(Length::Fill),
            button(text("Fermer").size(13).font(SEMIBOLD))
                .padding([4, 10])
                .style(style::tab(c, true))
                .on_press(DialogMessage::Cancel),
        ]
        .align_y(Alignment::Center),
    );
    body = body.push(
        text(format!("{} · {}", q.measures, q.meta))
            .size(13)
            .color(c.muted),
    );
    if q.has_items() {
        let mode = |label: &'static str, m: Mode| {
            button(text(label).size(13))
                .padding([4, 12])
                .style(style::choice(c, dialog.mode == m))
                .on_press(DialogMessage::Mode(m))
        };
        body = body.push(
            row![
                mode("Avec le patient", Mode::Patient),
                mode("Score seul (fait sur papier)", Mode::Score),
            ]
            .spacing(6),
        );
    }

    // La fiche d'interprétation.
    let mut guide = Column::new().spacing(4).push(
        text("Interprétation")
            .size(12)
            .font(SEMIBOLD)
            .color(c.accent_text),
    );
    for line in q.guide.lines() {
        guide = guide.push(text(line.trim()).size(13).color(c.text));
    }
    guide = guide.push(text(q.reference).size(11).color(c.muted));
    if let Some(licence) = q.licence {
        guide = guide.push(
            text(format!("Licence : {licence}"))
                .size(11)
                .color(c.warning),
        );
    }
    body = body.push(
        container(guide)
            .padding([10, 12])
            .width(Length::Fill)
            .style(style::tag(c, c.accent_soft)),
    );

    body = match dialog.mode {
        Mode::Patient => body.push(items(c, dialog)),
        Mode::Score => body.push(quick(c, dialog)),
    };

    // Le pied : score en direct, interprétation ou réponses manquantes.
    let outcome = dialog.outcome();
    let summary: Element<'a, DialogMessage> = match &outcome {
        Ok(o) => {
            let (fg, _) = level_colors(c, o.level);
            let mut line = Row::new()
                .spacing(10)
                .align_y(Alignment::Center)
                .push(text(o.label.clone()).size(20).font(BOLD).color(c.text))
                .push(text(o.summary.clone()).size(13).font(SEMIBOLD).color(fg));
            if let Some(detail) = &o.detail {
                line = line.push(text(detail.clone()).size(12).color(c.muted));
            }
            line.into()
        }
        Err(n) => {
            let s = if *n > 1 { "s" } else { "" };
            text(format!("{n} réponse{s} manquante{s}"))
                .size(13)
                .color(if dialog.show_missing {
                    c.warning
                } else {
                    c.muted
                })
                .into()
        }
    };
    let actions = row![
        container(summary).width(Length::Fill),
        button(text("Annuler").font(SEMIBOLD))
            .padding([8, 14])
            .style(style::secondary_button(c))
            .on_press(DialogMessage::Cancel),
        button(text("Enregistrer le résultat").font(SEMIBOLD))
            .padding([8, 14])
            .style(style::primary_button(c))
            .on_press_maybe(outcome.is_ok().then_some(DialogMessage::Save)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    super::modal(c, body, actions, 760.0, window_height)
}

/// Les items, numérotés, avec leurs réponses en boutons.
fn items<'a>(c: &'static Colors, dialog: &'a QuestionnaireDialog) -> Element<'a, DialogMessage> {
    let q = dialog.questionnaire;
    let mut list = Column::new().spacing(10);
    if !q.instructions.is_empty() {
        list = list.push(text(q.instructions).size(13).color(c.muted));
    }
    for (i, item) in q.items.iter().enumerate() {
        if let Some(section) = item.section {
            list = list.push(
                text(section)
                    .size(12)
                    .font(SEMIBOLD)
                    .color(c.muted)
                    .width(Length::Fill),
            );
        }
        let choice = dialog.choices[i];
        let missing = dialog.show_missing && choice.is_none();
        let options = item.options.iter().enumerate().map(|(k, (label, _))| {
            button(text(*label).size(12))
                .padding([3, 10])
                .style(style::choice(c, choice == Some(k)))
                .on_press(DialogMessage::Answer(i, k))
                .into()
        });
        let mut statement = text(item.text).size(14).color(c.text);
        if item.reversed {
            statement = text(format!("{}  (inversé)", item.text))
                .size(14)
                .color(c.text);
        }
        list = list.push(
            row![
                text(format!("{}.", i + 1))
                    .size(12)
                    .font(if missing {
                        SEMIBOLD
                    } else {
                        iced::Font::DEFAULT
                    })
                    .color(if missing { c.warning } else { c.muted })
                    .width(Length::Fixed(26.0)),
                column![
                    statement,
                    Row::with_children(options)
                        .spacing(5)
                        .wrap()
                        .vertical_spacing(5)
                ]
                .spacing(6)
                .width(Length::Fill),
            ]
            .spacing(6),
        );
    }
    list.into()
}

/// Les totaux à saisir (« score seul »).
fn quick<'a>(c: &'static Colors, dialog: &'a QuestionnaireDialog) -> Element<'a, DialogMessage> {
    let q = dialog.questionnaire;
    let fields = q.quick_fields.iter().enumerate().map(|(i, field)| {
        column![
            text(format!("{} ({} à {})", field.label, field.min, field.max))
                .size(12)
                .font(SEMIBOLD)
                .color(c.muted),
            text_input("", &dialog.quick[i])
                .on_input(move |v| DialogMessage::Quick(i, v))
                .on_submit(DialogMessage::Save)
                .padding([8, 10])
                .width(Length::Fixed(200.0))
                .style(style::input(c)),
        ]
        .spacing(5)
        .into()
    });
    let note = if q.has_items() {
        "Le patient a rempli le questionnaire sur papier : seul le total est enregistré."
    } else {
        "Le patient remplit le questionnaire sur papier ; saisissez ici le total."
    };
    column![
        Row::with_children(fields)
            .spacing(14)
            .wrap()
            .vertical_spacing(10),
        text(note).size(12).color(c.muted),
        space::vertical().height(4),
    ]
    .spacing(10)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enregistrer_seulement_si_complet() {
        let mut d = QuestionnaireDialog::open("dn4").unwrap();
        assert_eq!(d.mode, Mode::Patient);
        assert_eq!(d.update(DialogMessage::Save), DialogAction::None);
        assert!(d.show_missing);
        for i in 0..10 {
            d.update(DialogMessage::Answer(i, usize::from(i < 5)));
        }
        let DialogAction::Save {
            mode,
            answers,
            outcome,
        } = d.update(DialogMessage::Save)
        else {
            panic!("complet : enregistrable");
        };
        assert_eq!(mode, Mode::Patient);
        assert_eq!(answers, Some(vec![1, 1, 1, 1, 1, 0, 0, 0, 0, 0]));
        assert_eq!(outcome.summary, "Douleur neuropathique probable");
    }

    #[test]
    fn score_seul_borne_et_chiffres_seulement() {
        let mut d = QuestionnaireDialog::open("hads").unwrap();
        assert_eq!(d.mode, Mode::Score, "pas d'items : score seul d'office");
        d.update(DialogMessage::Mode(Mode::Patient));
        assert_eq!(d.mode, Mode::Score);
        d.update(DialogMessage::Quick(0, "25".into()));
        d.update(DialogMessage::Quick(1, "6a".into()));
        assert_eq!(d.quick, ["21", "6"]);
        assert_eq!(d.outcome().unwrap().label, "A 21 · D 6");
        assert_eq!(d.update(DialogMessage::Cancel), DialogAction::Close);
    }

    #[test]
    fn changer_de_mode_garde_les_saisies() {
        let mut d = QuestionnaireDialog::open("tsk").unwrap();
        d.update(DialogMessage::Answer(0, 2));
        d.update(DialogMessage::Mode(Mode::Score));
        d.update(DialogMessage::Quick(0, "40".into()));
        assert_eq!(d.outcome().unwrap().scores, [40]);
        d.update(DialogMessage::Mode(Mode::Patient));
        assert_eq!(d.choices[0], Some(2));
        assert_eq!(d.outcome(), Err(16));
    }
}

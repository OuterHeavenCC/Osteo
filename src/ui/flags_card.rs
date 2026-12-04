//! La carte « Drapeaux » de l'éditeur de consultation : le rouge (renvoi au
//! panneau du modèle ou liste générale) puis les quatre couleurs
//! psychosociales, avec leurs signes à cocher et « Rien de notable ».

use iced::widget::{Column, Row, button, checkbox, column, container, row, space, text};
use iced::{Alignment, Element, Length};

use super::consultation_editor::{ConsultationEditor, EditorMessage};
use super::reveal::{Anchor, reveal};
use super::{hline, style};
use crate::model::flags::{ColorState, FlagColor, RED_HINT, RED_SIGNS};
use crate::model::questionnaire::by_code;
use crate::theme::{Colors, FlagDot, SEMIBOLD};

/// La pastille d'une couleur.
pub fn dot<'a, M: 'a>(c: &'static Colors, which: FlagDot, size: f32) -> Element<'a, M> {
    container(text(""))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(style::dot(c, c.flag_dot(which)))
        .into()
}

/// La pastille d'une couleur psychosociale.
pub fn color_dot(color: FlagColor) -> FlagDot {
    match color {
        FlagColor::Orange => FlagDot::Orange,
        FlagColor::Jaune => FlagDot::Yellow,
        FlagColor::Bleu => FlagDot::Blue,
        FlagColor::Noir => FlagDot::Black,
    }
}

pub fn view<'a>(
    c: &'static Colors,
    editor: &'a ConsultationEditor,
    closed: bool,
) -> Element<'a, EditorMessage> {
    let review = editor.flags();

    let header = row![
        text("Drapeaux").font(SEMIBOLD).color(c.text),
        space::horizontal(),
        text(format!(
            "{} / 5 couleurs examinées",
            editor.colors_examined()
        ))
        .size(12)
        .color(c.muted),
    ]
    .align_y(Alignment::Center);

    // Le résumé : une pastille par couleur et son état.
    let red_label = if editor.has_red_flags_panel() {
        "modèle".to_string()
    } else {
        match review.red_state() {
            ColorState::Unexamined => "–".to_string(),
            ColorState::Nothing => "0".to_string(),
            ColorState::Checked(n) => n.to_string(),
        }
    };
    let mut summary =
        Row::new()
            .spacing(6)
            .push(chip(c, FlagDot::Red, red_label, !review.red.is_empty()));
    for color in FlagColor::ALL {
        let (label, hit) = match review.state(color) {
            ColorState::Unexamined => ("–".to_string(), false),
            ColorState::Nothing => ("0".to_string(), false),
            ColorState::Checked(n) => (n.to_string(), true),
        };
        summary = summary.push(chip(c, color_dot(color), label, hit));
    }

    // Un filet entre chaque couleur, comme sur la maquette.
    let mut card = Column::new()
        .spacing(12)
        .push(header)
        .push(summary.wrap())
        .push(hline(c))
        .push(red_group(c, editor, closed));
    for color in FlagColor::ALL {
        card = card
            .push(hline(c))
            .push(color_group(c, editor, color, closed));
    }
    card = card.push(hline(c));
    card = card.push(
        button(text("Consigner dans l'anamnèse").size(13).font(SEMIBOLD))
            .padding([6, 12])
            .style(style::secondary_button(c))
            .on_press_maybe((!closed).then_some(EditorMessage::LogPsyFlags)),
    );
    frame(c, card.into())
}

/// Le cadre commun aux cartes de la colonne : une carte bordée, comme la
/// consultation.
pub fn frame<'a>(
    c: &'static Colors,
    content: Element<'a, EditorMessage>,
) -> Element<'a, EditorMessage> {
    container(content)
        .padding([16, 18])
        .width(Length::Fill)
        .style(style::card(c))
        .into()
}

/// Une pastille du résumé : « ● 2 ».
fn chip<'a>(
    c: &'static Colors,
    which: FlagDot,
    label: String,
    hit: bool,
) -> Element<'a, EditorMessage> {
    let label = text(label)
        .size(12)
        .color(if hit { c.text } else { c.muted });
    let label = if hit { label.font(SEMIBOLD) } else { label };
    container(
        row![dot(c, which, 10.0), label]
            .spacing(5)
            .align_y(Alignment::Center),
    )
    .padding([2, 8])
    .style(style::tag(c, c.chip))
    .into()
}

/// Au-delà, un sous-titre ne tiendrait pas sur une ligne dans la colonne.
const SUBTITLE_MAX: usize = 24;

/// Marge du contenu d'un groupe déplié : aligné après la pastille, et
/// séparé de l'en-tête. L'écart est dans le contenu (et non un espacement
/// de colonne) pour se replier avec lui, sans saut à la fin.
const BODY_PADDING: iced::Padding = iced::Padding {
    top: 6.0,
    right: 0.0,
    bottom: 0.0,
    left: 19.0,
};

/// L'en-tête cliquable d'un groupe : pastille, nom, sous-titre, état.
#[allow(clippy::too_many_arguments)]
fn group_header<'a>(
    c: &'static Colors,
    which: FlagDot,
    name: &'static str,
    subtitle: &'static str,
    state: String,
    state_color: iced::Color,
    key: &'static str,
    open: bool,
) -> Element<'a, EditorMessage> {
    // Le sous-titre n'est affiché que s'il tient sur la ligne à côté du nom
    // et de l'état ; sinon, il est omis plutôt que de passer à la ligne.
    let subtitle = if subtitle.chars().count() <= SUBTITLE_MAX {
        subtitle
    } else {
        ""
    };
    button(
        row![
            text(if open { "▾" } else { "▸" }).size(12).color(c.muted),
            dot(c, which, 11.0),
            text(name).size(13).font(SEMIBOLD).color(c.text),
            text(subtitle)
                .size(12)
                .color(c.muted)
                .wrapping(text::Wrapping::None)
                .width(Length::Fill),
            text(state).size(12).color(state_color),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(0)
    .width(Length::Fill)
    .style(style::tab(c, true))
    .on_press(EditorMessage::PsyGroup(key))
    .into()
}

/// Le rouge : renvoi au panneau du modèle, ou liste générale.
fn red_group<'a>(
    c: &'static Colors,
    editor: &'a ConsultationEditor,
    closed: bool,
) -> Element<'a, EditorMessage> {
    let review = editor.flags();
    let open = editor.group_open("rouge");
    let shown = editor.group_progress("rouge");
    let applied = editor.applied_template().filter(|t| !t.flags.is_empty());
    let red = review.red_state();
    let state = match (applied, red) {
        (Some(_), _) => "dans le modèle".to_string(),
        (None, ColorState::Unexamined) => "à examiner".to_string(),
        (None, ColorState::Nothing) => "rien de notable".to_string(),
        (None, ColorState::Checked(1)) => "1 présent".to_string(),
        (None, ColorState::Checked(n)) => format!("{n} présents"),
    };
    let state_color = match (applied, red) {
        (None, ColorState::Checked(_)) => c.danger,
        (None, ColorState::Nothing) => c.accent_text,
        _ => c.muted,
    };
    let mut group = Column::new().push(group_header(
        c,
        FlagDot::Red,
        "Rouge",
        "pathologie grave",
        state,
        state_color,
        "rouge",
        open,
    ));
    // Replié (et fini de se replier) : l'en-tête seul.
    if shown <= 0.0 {
        return group.into();
    }
    if let Some(t) = applied {
        group = group.push(reveal(
            column![
                text(format!(
                    "Les {} drapeaux rouges du modèle {} se vérifient dans son panneau \
                     (oui / non, conduite à tenir).",
                    t.flags.len(),
                    t.name
                ))
                .size(12)
                .color(c.muted),
                button(text("Ouvrir le panneau").size(12).font(SEMIBOLD))
                    .padding([3, 9])
                    .style(style::secondary_button(c))
                    .on_press(EditorMessage::ShowRedFlags),
            ]
            .spacing(6)
            .padding(BODY_PADDING),
            shown,
            Anchor::Top,
        ));
        return group.into();
    }
    let mut items = Column::new()
        .spacing(4)
        .push(text(RED_HINT).size(12).color(c.muted));
    for sign in &RED_SIGNS {
        items = items.push(sign_box(
            c,
            sign.code,
            sign.label,
            None,
            review.is_checked(sign.code),
            closed,
        ));
    }
    items = items.push(nothing_button(
        c,
        red == ColorState::Nothing,
        closed,
        EditorMessage::RedNothing,
    ));
    group
        .push(reveal(items.padding(BODY_PADDING), shown, Anchor::Top))
        .into()
}

/// « Rien de notable » : sous les signes d'une couleur.
fn nothing_button<'a>(
    c: &'static Colors,
    nothing: bool,
    closed: bool,
    message: EditorMessage,
) -> Element<'a, EditorMessage> {
    button(
        text(if nothing {
            "✓ Rien de notable"
        } else {
            "Rien de notable"
        })
        .size(12),
    )
    .padding([3, 10])
    .style(style::choice(c, nothing))
    .on_press_maybe((!closed).then_some(message))
    .into()
}

/// Une couleur psychosociale.
fn color_group<'a>(
    c: &'static Colors,
    editor: &'a ConsultationEditor,
    color: FlagColor,
    closed: bool,
) -> Element<'a, EditorMessage> {
    let review = editor.flags();
    let open = editor.group_open(color.code());
    let shown = editor.group_progress(color.code());
    let state = review.state(color);
    let (label, state_color) = match state {
        ColorState::Unexamined => ("à examiner".to_string(), c.muted),
        ColorState::Nothing => ("rien de notable".to_string(), c.accent_text),
        ColorState::Checked(1) => ("1 coché".to_string(), c.text),
        ColorState::Checked(n) => (format!("{n} cochés"), c.text),
    };
    let group = Column::new().push(group_header(
        c,
        color_dot(color),
        color.name(),
        color.subtitle(),
        label,
        state_color,
        color.code(),
        open,
    ));
    if shown <= 0.0 {
        return group.into();
    }
    let mut items = Column::new()
        .spacing(4)
        .push(text(color.hint()).size(12).color(c.muted));
    for sign in color.signs() {
        // « → TSK, FABQ » : les questionnaires que ce signe fait remonter.
        let linked = (!sign.questionnaires.is_empty()).then(|| {
            let names: Vec<&str> = sign
                .questionnaires
                .iter()
                .filter_map(|code| by_code(code).map(|q| q.name))
                .collect();
            format!("→ {}", names.join(", "))
        });
        items = items.push(sign_box(
            c,
            sign.code,
            sign.label,
            linked,
            review.is_checked(sign.code),
            closed,
        ));
    }
    items = items.push(nothing_button(
        c,
        state == ColorState::Nothing,
        closed,
        EditorMessage::PsyNothing(color),
    ));
    group
        .push(reveal(items.padding(BODY_PADDING), shown, Anchor::Top))
        .into()
}

/// Une case à cocher, avec sous son libellé les questionnaires liés.
fn sign_box<'a>(
    c: &'static Colors,
    code: &'static str,
    label: &'static str,
    linked: Option<String>,
    checked: bool,
    closed: bool,
) -> Element<'a, EditorMessage> {
    let mut b = checkbox(checked).label(label).size(15).text_size(13);
    if !closed {
        b = b.on_toggle(move |on| EditorMessage::PsyFlag(code, on));
    }
    match linked {
        // Aligné sous le libellé, après la case.
        Some(linked) => column![
            b,
            container(text(linked).size(11).color(c.muted))
                .padding(iced::padding::left(23))
                .width(Length::Fill)
        ]
        .spacing(0)
        .padding(iced::padding::bottom(2))
        .into(),
        None => b.into(),
    }
}

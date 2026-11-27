//! La barre de pagination sous une liste de factures :
//! « ‹ Précédente · Page X sur Y · Suivante › · 20 | 50 | 100 par page ».

use iced::widget::{Row, button, row, space, text};
use iced::{Alignment, Element};

use super::style;
use crate::app::Message;
use crate::invoicing::{PageSize, Pager, PagerMessage, PagerTarget};
use crate::theme::Colors;

/// `n` : nombre total de lignes de la liste (pas seulement de la page).
pub fn view<'a>(
    c: &'static Colors,
    pager: &Pager,
    n: usize,
    target: PagerTarget,
) -> Element<'a, Message> {
    if n == 0 {
        return space().into();
    }
    let current = pager.current(n);
    let goto = move |page| Message::Pager(target, PagerMessage::Goto(page));
    // `on_press_maybe(None)` désactive le bouton aux extrémités ; son libellé
    // passe en gris pour que ça se voie (texte secondaire sur carte, contraste
    // déjà vérifié).
    let step = |label: &'a str, target_page: Option<usize>| {
        let color = if target_page.is_some() {
            c.text
        } else {
            c.muted
        };
        button(text(label).size(13).color(color))
            .padding([5, 10])
            .style(style::secondary_button(c))
            .on_press_maybe(target_page.map(goto))
    };
    let previous = step("‹ Précédente", pager.has_previous(n).then(|| current - 1));
    let next = step("Suivante ›", pager.has_next(n).then(|| current + 1));

    let sizes = Row::with_children(PageSize::ALL.map(|size| {
        button(text(size.rows().to_string()).size(13))
            .padding([5, 10])
            .style(style::choice(c, pager.size == size))
            .on_press(Message::Pager(target, PagerMessage::Size(size)))
            .into()
    }))
    .spacing(4);

    row![
        previous,
        text(pager.label(n)).size(13).color(c.muted),
        next,
        space::horizontal(),
        sizes,
        text("par page").size(13).color(c.muted),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}

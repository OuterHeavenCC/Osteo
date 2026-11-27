//! Un petit calendrier pour choisir une période : un clic sur le premier
//! jour, un clic sur le dernier. Iced n'en fournit pas ; une grille de
//! boutons suffit.

use chrono::{Datelike, Days, Months, NaiveDate};
use iced::widget::{Column, Row, button, column, container, row, space, text};
use iced::{Alignment, Element, Length};

use super::style;
use crate::stats::{MONTHS, capitalize};
use crate::theme::{Colors, SEMIBOLD};

const WEEKDAYS: [&str; 7] = ["lu", "ma", "me", "je", "ve", "sa", "di"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarMessage {
    PrevMonth,
    NextMonth,
    Pick(NaiveDate),
    /// Déplie ou replie le calendrier.
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calendar {
    /// Premier jour du mois affiché.
    pub month: NaiveDate,
    /// Premier jour cliqué, en attente du second.
    pub first: Option<NaiveDate>,
    pub open: bool,
}

impl Calendar {
    pub fn new(today: NaiveDate) -> Self {
        Self {
            month: first_of_month(today),
            first: None,
            open: false,
        }
    }

    /// Ouvre le calendrier sur le mois de `date`.
    pub fn open_at(&mut self, date: NaiveDate) {
        self.month = first_of_month(date);
        self.first = None;
        self.open = true;
    }

    /// Applique un message ; renvoie `(début, fin)` quand une période vient
    /// d'être choisie (au second clic), dates remises dans l'ordre.
    pub fn update(&mut self, message: CalendarMessage) -> Option<(NaiveDate, NaiveDate)> {
        match message {
            CalendarMessage::PrevMonth => self.month = self.month - Months::new(1),
            CalendarMessage::NextMonth => self.month = self.month + Months::new(1),
            CalendarMessage::Toggle => {
                self.open = !self.open;
                self.first = None;
            }
            CalendarMessage::Pick(day) => match self.first.take() {
                None => self.first = Some(day),
                Some(first) => {
                    self.open = false;
                    return Some(if first <= day {
                        (first, day)
                    } else {
                        (day, first)
                    });
                }
            },
        }
        None
    }

    /// Les 42 jours affichés (6 semaines), du lundi précédant le 1er du mois.
    pub fn grid(&self) -> Vec<NaiveDate> {
        let back = self.month.weekday().num_days_from_monday();
        let start = self.month - Days::new(back.into());
        (0..42).map(|i| start + Days::new(i)).collect()
    }
}

fn first_of_month(date: NaiveDate) -> NaiveDate {
    date.with_day(1).unwrap_or(date)
}

/// `period` : la période actuellement choisie, surlignée.
pub fn view<'a>(
    c: &'static Colors,
    cal: &Calendar,
    period: Option<(NaiveDate, NaiveDate)>,
) -> Element<'a, CalendarMessage> {
    let title = capitalize(&format!(
        "{} {}",
        MONTHS[cal.month.month0() as usize],
        cal.month.year()
    ));
    let nav = |label: &'a str, message| {
        button(text(label).size(13))
            .padding([4, 10])
            .style(style::secondary_button(c))
            .on_press(message)
    };
    let header = row![
        nav("‹", CalendarMessage::PrevMonth),
        text(title)
            .font(SEMIBOLD)
            .color(c.text)
            .width(Length::Fill)
            .center(),
        nav("›", CalendarMessage::NextMonth),
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    let names = Row::with_children(
        WEEKDAYS.map(|d| text(d).size(12).color(c.muted).width(40).center().into()),
    )
    .spacing(4);

    // Pendant la sélection : seul le premier jour est surligné.
    let highlighted = |day: NaiveDate| match (cal.first, period) {
        (Some(first), _) => day == first,
        (None, Some((start, end))) => start <= day && day <= end,
        (None, None) => false,
    };
    let mut weeks = Column::new().spacing(4);
    for week in cal.grid().chunks(7) {
        let days = week.iter().map(|&day| {
            let label = text(day.day().to_string())
                .size(13)
                .center()
                .width(Length::Fill);
            if day.month() != cal.month.month() {
                // Jour d'un mois voisin : grisé, non cliquable.
                container(label.color(c.muted))
                    .width(40)
                    .padding([6, 0])
                    .into()
            } else {
                button(label)
                    .width(40)
                    .padding([6, 0])
                    .style(style::choice(c, highlighted(day)))
                    .on_press(CalendarMessage::Pick(day))
                    .into()
            }
        });
        weeks = weeks.push(Row::with_children(days).spacing(4));
    }

    let help = if cal.first.is_some() {
        "Cliquez maintenant sur le dernier jour."
    } else {
        "Cliquez sur le premier jour, puis sur le dernier."
    };
    container(
        column![
            header,
            names,
            weeks,
            text(help).size(12).color(c.muted),
            space().height(0)
        ]
        .spacing(8),
    )
    .padding([14, 16])
    .width(330)
    .style(style::card(c))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn grille_du_mois() {
        let cal = Calendar::new(d(2026, 11, 27));
        let grid = cal.grid();
        assert_eq!(grid.len(), 42);
        assert_eq!(grid[0], d(2026, 10, 26), "commence le lundi");
        assert_eq!(grid[6], d(2026, 11, 1));
        // Un mois commençant un lundi : pas de jour du mois précédent.
        let june = Calendar::new(d(2026, 6, 15));
        assert_eq!(june.grid()[0], d(2026, 6, 1));
    }

    #[test]
    fn selection_en_deux_clics() {
        let mut cal = Calendar::new(d(2026, 11, 27));
        cal.open_at(d(2026, 11, 27));
        assert_eq!(cal.update(CalendarMessage::PrevMonth), None);
        assert_eq!(cal.month, d(2026, 10, 1));
        assert_eq!(cal.update(CalendarMessage::Pick(d(2026, 10, 15))), None);
        assert_eq!(cal.first, Some(d(2026, 10, 15)));
        cal.update(CalendarMessage::NextMonth);
        assert_eq!(
            cal.update(CalendarMessage::Pick(d(2026, 11, 10))),
            Some((d(2026, 10, 15), d(2026, 11, 10)))
        );
        assert!(!cal.open && cal.first.is_none());

        // Dans l'autre sens : dates remises dans l'ordre.
        cal.open_at(d(2026, 11, 1));
        cal.update(CalendarMessage::Pick(d(2026, 11, 10)));
        assert_eq!(
            cal.update(CalendarMessage::Pick(d(2026, 11, 2))),
            Some((d(2026, 11, 2), d(2026, 11, 10)))
        );
        // Un seul jour : deux clics sur le même.
        cal.open_at(d(2026, 11, 1));
        cal.update(CalendarMessage::Pick(d(2026, 11, 5)));
        assert_eq!(
            cal.update(CalendarMessage::Pick(d(2026, 11, 5))),
            Some((d(2026, 11, 5), d(2026, 11, 5)))
        );
        // Replier efface un premier clic en attente.
        cal.open_at(d(2026, 11, 1));
        cal.update(CalendarMessage::Pick(d(2026, 11, 5)));
        cal.update(CalendarMessage::Toggle);
        assert_eq!(cal.first, None);
    }
}

//! Ce que montre la page « Factures » : quelle période, quels filtres, quel
//! total. Ces règles servent à la fois à l'écran et aux exports CSV ; elles
//! ne dépendent pas de l'interface et se testent seules.

pub mod csv;
pub mod pager;

pub use pager::{PageSize, Pager, PagerMessage, PagerTarget};

use chrono::{Datelike, NaiveDate};

use crate::model::{Amount, Invoice};
use crate::stats::Period;

/// Filtre « Toutes / À encaisser ».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Unpaid,
}

/// Une facture « à encaisser » : facture (pas un avoir), non annulée, non réglée.
pub fn is_unpaid(i: &Invoice) -> bool {
    !i.is_credit_note() && !i.is_cancelled() && i.paid_on.is_none()
}

/// Un « encaissement » : facture (pas un avoir), non annulée (ni par avoir,
/// ni par remplacement), réglée. Une vraie rentrée d'argent.
pub fn is_cashed(i: &Invoice) -> bool {
    !i.is_credit_note() && !i.is_cancelled() && i.paid_on.is_some()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PeriodKind {
    #[default]
    Month,
    Year,
    Custom,
}

impl PeriodKind {
    pub const ALL: [PeriodKind; 3] = [PeriodKind::Month, PeriodKind::Year, PeriodKind::Custom];

    pub fn label(self) -> &'static str {
        match self {
            PeriodKind::Month => "Mois",
            PeriodKind::Year => "Année",
            PeriodKind::Custom => "Personnalisée",
        }
    }
}

/// La période affichée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvoicePeriod {
    pub kind: PeriodKind,
    /// Mois / Année : un jour quelconque de la période.
    pub anchor: NaiveDate,
    /// Personnalisée : premier et dernier jour, **compris** (`start <= end`).
    pub start: NaiveDate,
    pub end: NaiveDate,
}

impl InvoicePeriod {
    /// Le mois de `today` (période par défaut).
    pub fn month(today: NaiveDate) -> Self {
        Self {
            kind: PeriodKind::Month,
            anchor: today,
            start: today,
            end: today,
        }
    }

    pub fn year(today: NaiveDate) -> Self {
        Self {
            kind: PeriodKind::Year,
            ..Self::month(today)
        }
    }

    /// Du jour `a` au jour `b` compris, dans n'importe quel ordre.
    pub fn custom(a: NaiveDate, b: NaiveDate) -> Self {
        let (start, end) = if a <= b { (a, b) } else { (b, a) };
        Self {
            kind: PeriodKind::Custom,
            anchor: start,
            start,
            end,
        }
    }

    /// La période du tableau de bord qui correspond (Mois / Année).
    fn stats_period(self) -> Option<Period> {
        match self.kind {
            PeriodKind::Month => Some(Period::Month),
            PeriodKind::Year => Some(Period::Year),
            PeriodKind::Custom => None,
        }
    }

    /// Premier jour et dernier jour **compris**.
    pub fn bounds(self) -> (NaiveDate, NaiveDate) {
        match self.stats_period().and_then(|p| p.range(self.anchor)) {
            // `range` donne une fin exclue : on recule d'un jour.
            Some((start, end)) => (start, end.pred_opt().unwrap_or(start)),
            None => (self.start, self.end),
        }
    }

    pub fn contains(self, date: NaiveDate) -> bool {
        let (start, end) = self.bounds();
        start <= date && date <= end
    }

    /// Mois ou année précédent (`steps < 0`) ou suivant ; sans effet sur
    /// une période personnalisée.
    pub fn shift(self, steps: i32) -> Self {
        match self.stats_period() {
            Some(p) => Self {
                anchor: p.shift(self.anchor, steps),
                ..self
            },
            None => self,
        }
    }

    /// « Novembre 2026 », « 2026 », « Du 15/10/2026 au 10/11/2026 ».
    pub fn title(self, today: NaiveDate) -> String {
        match self.stats_period() {
            Some(p) => p.title(self.anchor, today),
            None => format!(
                "Du {} au {}",
                self.start.format("%d/%m/%Y"),
                self.end.format("%d/%m/%Y")
            ),
        }
    }

    /// Pour le nom du fichier exporté : « 2026-11 », « 2026 »,
    /// « 2026-10-15_2026-11-10 ».
    pub fn file_stamp(self) -> String {
        match self.kind {
            PeriodKind::Month => format!("{}-{:02}", self.anchor.year(), self.anchor.month()),
            PeriodKind::Year => self.anchor.year().to_string(),
            PeriodKind::Custom => format!(
                "{}_{}",
                self.start.format("%Y-%m-%d"),
                self.end.format("%Y-%m-%d")
            ),
        }
    }
}

/// La période et les filtres de la page Factures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub period: InvoicePeriod,
    pub filter: Filter,
    /// « Uniquement les encaissements ». Jamais en même temps que
    /// `Filter::Unpaid` (la liste serait toujours vide).
    pub cashed_only: bool,
}

impl Selection {
    pub fn new(today: NaiveDate) -> Self {
        Self {
            period: InvoicePeriod::month(today),
            filter: Filter::All,
            cashed_only: false,
        }
    }

    pub fn set_filter(&mut self, filter: Filter) {
        self.filter = filter;
        if filter == Filter::Unpaid {
            self.cashed_only = false;
        }
    }

    pub fn set_cashed_only(&mut self, on: bool) {
        self.cashed_only = on;
        if on {
            self.filter = Filter::All;
        }
    }

    pub fn matches(&self, i: &Invoice) -> bool {
        self.period.contains(i.date.date())
            && (self.filter == Filter::All || is_unpaid(i))
            && (!self.cashed_only || is_cashed(i))
    }

    /// Les pièces retenues, dans l'ordre de la liste (récentes d'abord).
    pub fn apply<'a>(&self, invoices: &'a [Invoice]) -> Vec<&'a Invoice> {
        invoices.iter().filter(|i| self.matches(i)).collect()
    }
}

/// Total de pièces : un avoir compte en négatif ; une facture remplacée par
/// une autre (ancien mode LibreOsteo, sans avoir) ne compte pas.
pub fn total(invoices: &[&Invoice]) -> Amount {
    invoices
        .iter()
        .filter(|i| !i.is_replaced())
        .map(|i| i.amount)
        .sum()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::Patient;
    use crate::model::invoice::{InvoiceKind, Issuer, PatientSnapshot, PaymentMethod, Snapshot};

    pub fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    /// Une facture de test : patient « Martin Léa » (id 1), impayée.
    pub fn invoice(id: i64, cents: i64, date: NaiveDate) -> Invoice {
        Invoice {
            id: Some(id),
            practitioner_id: 1,
            cabinet_id: None,
            kind: InvoiceKind::Invoice,
            year: date.year(),
            sequence: id,
            date: date.and_hms_opt(10, 0, 0).unwrap(),
            patient_id: 1,
            consultation_id: None,
            amount: Amount(cents),
            payment_method: PaymentMethod::Check,
            paid_on: None,
            cancels: None,
            cancelled_by: None,
            cancelled_by_kind: None,
            snapshot: Snapshot {
                issuer: Issuer {
                    practitioner_family_name: "Dupont".into(),
                    practitioner_first_name: "Camille".into(),
                    office_name: "Cabinet Bellecour".into(),
                    ..Issuer::default()
                },
                patient: PatientSnapshot {
                    address_street: "3 rue des Lilas".into(),
                    address_zipcode: "69003".into(),
                    address_city: "Lyon".into(),
                    ..PatientSnapshot::from(&Patient::new("Martin", "Léa", d(1985, 4, 12)))
                },
                label: "Consultation d'ostéopathie".into(),
                service_date: date,
                rate: None,
                original_number: None,
                replaces: None,
            },
        }
    }

    pub fn paid(i: Invoice) -> Invoice {
        let date = i.date.date();
        Invoice {
            paid_on: Some(date),
            ..i
        }
    }

    #[test]
    fn bornes_des_periodes() {
        let nov = InvoicePeriod::month(d(2026, 11, 27));
        assert!(nov.contains(d(2026, 11, 1)) && nov.contains(d(2026, 11, 30)));
        assert!(!nov.contains(d(2026, 10, 31)) && !nov.contains(d(2026, 12, 1)));
        let year = InvoicePeriod::year(d(2026, 6, 1));
        assert!(year.contains(d(2026, 1, 1)) && year.contains(d(2026, 12, 31)));
        assert!(!year.contains(d(2027, 1, 1)));
        let custom = InvoicePeriod::custom(d(2026, 10, 15), d(2026, 11, 10));
        assert!(custom.contains(d(2026, 10, 15)) && custom.contains(d(2026, 11, 10)));
        assert!(!custom.contains(d(2026, 10, 14)) && !custom.contains(d(2026, 11, 11)));
        let one_day = InvoicePeriod::custom(d(2026, 3, 1), d(2026, 3, 1));
        assert!(one_day.contains(d(2026, 3, 1)) && !one_day.contains(d(2026, 3, 2)));
    }

    #[test]
    fn navigation_titres_et_noms_de_fichier() {
        let today = d(2026, 11, 27);
        let nov = InvoicePeriod::month(today);
        let oct = nov.shift(-1);
        assert!(oct.contains(d(2026, 10, 5)));
        assert_eq!(oct.title(today), "Octobre 2026");
        assert_eq!(oct.file_stamp(), "2026-10");
        let year = InvoicePeriod::year(today);
        assert_eq!(year.shift(-1).title(today), "2025");
        assert_eq!(year.file_stamp(), "2026");
        // Dates données à l'envers : remises dans l'ordre.
        let custom = InvoicePeriod::custom(d(2026, 11, 10), d(2026, 10, 15));
        assert_eq!(custom.bounds(), (d(2026, 10, 15), d(2026, 11, 10)));
        assert_eq!(
            custom.shift(1),
            custom,
            "pas de flèches en période personnalisée"
        );
        assert_eq!(custom.title(today), "Du 15/10/2026 au 10/11/2026");
        assert_eq!(custom.file_stamp(), "2026-10-15_2026-11-10");
    }

    #[test]
    fn selection_et_total() {
        let today = d(2026, 11, 27);
        let a = paid(invoice(1, 5500, d(2026, 11, 3)));
        let b = invoice(2, 6000, d(2026, 11, 10));
        let old = invoice(3, 4000, d(2026, 10, 20));
        let cancelled = Invoice {
            cancelled_by: Some(5),
            cancelled_by_kind: Some(InvoiceKind::CreditNote),
            ..paid(invoice(4, 5000, d(2026, 11, 12)))
        };
        let credit = Invoice {
            kind: InvoiceKind::CreditNote,
            cancels: Some(4),
            ..invoice(5, -5000, d(2026, 11, 13))
        };
        let replaced = Invoice {
            cancelled_by: Some(7),
            cancelled_by_kind: Some(InvoiceKind::Invoice),
            ..invoice(6, 7000, d(2026, 11, 14))
        };
        let replacement = Invoice {
            cancels: Some(6),
            ..paid(invoice(7, 6500, d(2026, 11, 14)))
        };
        let all = [a, b, old, cancelled, credit, replaced, replacement];

        let mut s = Selection::new(today);
        let ids = |s: &Selection| {
            s.apply(&all)
                .iter()
                .map(|i| i.id.unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&s), [1, 2, 4, 5, 6, 7], "seulement novembre");
        assert_eq!(
            total(&s.apply(&all)),
            Amount(5500 + 6000 + 5000 - 5000 + 6500),
            "remplacée exclue"
        );

        s.set_filter(Filter::Unpaid);
        assert_eq!(ids(&s), [2]);

        s.set_cashed_only(true);
        assert_eq!(s.filter, Filter::All, "les deux s'excluent");
        assert_eq!(
            ids(&s),
            [1, 7],
            "ni avoir, ni annulée, ni remplacée, ni impayée"
        );
        assert_eq!(total(&s.apply(&all)), Amount(12000));
        s.set_filter(Filter::Unpaid);
        assert!(!s.cashed_only);

        s.period = InvoicePeriod::custom(d(2026, 10, 15), d(2026, 11, 5));
        s.set_filter(Filter::All);
        assert_eq!(ids(&s), [1, 3]);
    }
}

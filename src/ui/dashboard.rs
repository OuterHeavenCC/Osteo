//! Le tableau de bord : ce qu'il faut savoir en se connectant.
//!
//! En haut, ce qui attend une action (séances en cours, non facturées,
//! factures à encaisser), quelle que soit la période. Puis les chiffres de
//! la période choisie (jour, semaine, mois, année ou depuis le début) :
//! activité, patientèle, motifs et argent.
//!
//! Les calculs sont faits par `crate::stats` ; ce fichier ne fait que les
//! mettre en page. La largeur disponible (`width`) décide du nombre de
//! colonnes, pour rester lisible dans une fenêtre étroite.

use chrono::NaiveDate;
use iced::widget::{
    Column, Row, button, column, container, pick_list, row, scrollable, space, text,
};
use iced::{Alignment, Element, Length};

use super::style;
use crate::model::Amount;
use crate::model::consultation::Kind;
use crate::stats::{
    Bar, Comparison, Pending, Period, PeriodChoice, Share, Stats, compare_anchor, delta_percent,
};
use crate::theme::{BOLD, Colors, SEMIBOLD};

/// L'état de la page : la période regardée, et ses chiffres déjà calculés
/// (on ne recalcule pas à chaque affichage, seulement quand ça change).
pub struct Dashboard {
    pub period: Period,
    /// Un jour quelconque de la période affichée.
    pub anchor: NaiveDate,
    /// À quoi comparer (vues Semaine, Mois et Année seulement).
    pub comparison: Comparison,
    /// Les périodes proposées pour « Période au choix », déjà calculées.
    pub choices: Vec<PeriodChoice>,
    pub stats: Stats,
    /// La liste « à faire » dépliée, s'il y en a une.
    pub open: Option<PendingList>,
}

/// Les listes « à faire » qu'on peut déplier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingList {
    InProgress,
    Unbilled,
}

/// Lignes affichées au plus dans une liste dépliée.
const SHOWN_PENDING: usize = 50;

impl Dashboard {
    pub fn new(today: NaiveDate) -> Self {
        Self {
            period: Period::default(),
            anchor: today,
            comparison: Comparison::default(),
            choices: Vec::new(),
            stats: Stats::default(),
            open: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum DashboardMessage {
    Period(Period),
    /// Choisit le type de comparaison.
    Compare(Comparison),
    /// Choisit la période « au choix » dans la liste.
    CompareTo(PeriodChoice),
    Previous,
    Next,
    Today,
    /// Ouvre la page Factures, filtrée sur les impayées.
    ShowUnpaid,
    /// Déplie ou replie une liste « à faire ».
    Toggle(PendingList),
    /// Ouvre une consultation dans le dossier de son patient.
    OpenConsultation {
        patient: i64,
        consultation: i64,
    },
}

/// Nombre de motifs détaillés ; les suivants sont regroupés.
const TOP_REASONS: usize = 8;

pub fn view<'a>(
    c: &'static Colors,
    d: &'a Dashboard,
    today: NaiveDate,
    width: f32,
    // Largeur maximale de la page (`Layout::content_max_width`).
    max_width: f32,
) -> Element<'a, DashboardMessage> {
    let s = &d.stats;
    // Largeur utile, une fois retirées les marges de la page.
    let inner = width - 64.0;
    let tiles_per_row = if inner >= 1050.0 {
        5
    } else if inner >= 640.0 {
        3
    } else {
        2
    };
    let two_columns = inner >= 820.0;

    let mut page =
        Column::new()
            .spacing(20)
            .max_width(max_width)
            .push(header(c, d, today, two_columns));
    if let Some(bar) = comparison_bar(c, d, today) {
        page = page.push(bar);
    }
    page = page
        .push(todo(c, s, d.open))
        .push(grid(tiles(c, d, today), tiles_per_row));
    // Sur une seule journée, un histogramme par heure n'apprend rien.
    if d.period != Period::Day {
        page = page.push(card(
            c,
            "Activité",
            Some(chart_caption(d.period)),
            activity(c, s, d.period),
        ));
    }
    page = page
        .push(pair(two_columns, reasons_card(c, s), patients_card(c, s)))
        .push(pair(two_columns, kinds_card(c, s), money_card(c, s)));

    scrollable(container(page).padding([24, 32]).width(Length::Fill))
        .height(Length::Fill)
        .into()
}

// ───────────────────────────── En-tête ─────────────────────────────

fn header<'a>(
    c: &'static Colors,
    d: &'a Dashboard,
    today: NaiveDate,
    wide: bool,
) -> Element<'a, DashboardMessage> {
    let title = column![
        text("Tableau de bord").size(22).font(BOLD).color(c.text),
        text(d.period.title(d.anchor, today)).color(c.muted),
    ]
    .spacing(4);

    let periods = Row::with_children(Period::ALL.map(|p| {
        button(text(p.label()).size(13))
            .padding([8, 12])
            .style(style::choice(c, d.period == p))
            .on_press(DashboardMessage::Period(p))
            .into()
    }))
    .spacing(6);

    // Navigation « ‹ Ce mois-ci › » : le bouton du milieu ramène à la période
    // en cours et dit laquelle ; aucune navigation « depuis le début ».
    let mut nav = Row::new().spacing(6);
    if let Some(current) = current_label(d.period) {
        let is_current = d
            .period
            .range(d.anchor)
            .is_some_and(|(start, end)| start <= today && today < end);
        let future = d.period.shift(d.anchor, 1) > today;
        nav = nav
            .push(nav_button(c, "‹", Some(DashboardMessage::Previous)))
            .push(nav_button(
                c,
                current,
                (!is_current).then_some(DashboardMessage::Today),
            ));
        nav = nav.push(nav_button(
            c,
            "›",
            (!future).then_some(DashboardMessage::Next),
        ));
    }

    // `wrap` : si la place manque, la navigation passe à la ligne.
    let controls = row![periods, nav]
        .spacing(16)
        .align_y(Alignment::Center)
        .wrap()
        .vertical_spacing(8);
    if wide {
        row![title, space::horizontal(), controls]
            .align_y(Alignment::Center)
            .into()
    } else {
        column![title, controls].spacing(12).into()
    }
}

/// Le bouton entre « ‹ » et « › », qui ramène à la période en cours.
/// `None` : pas de navigation (« depuis le début »).
fn current_label(period: Period) -> Option<&'static str> {
    match period {
        Period::Day => Some("Aujourd'hui"),
        Period::Week => Some("Cette semaine"),
        Period::Month => Some("Ce mois-ci"),
        Period::Year => Some("Cette année"),
        Period::AllTime => None,
    }
}

/// « Novembre 2026 (en cours) comparé à : [Même mois l'an dernier]
/// [Mois dernier] [Période au choix] [▾ mars 2025] ». Absente en vue
/// Jour et « depuis le début ».
fn comparison_bar<'a>(
    c: &'static Colors,
    d: &'a Dashboard,
    today: NaiveDate,
) -> Option<Element<'a, DashboardMessage>> {
    let target = compare_anchor(d.period, d.anchor, d.comparison)?;
    let ongoing = d
        .period
        .range(d.anchor)
        .is_some_and(|(start, end)| start <= today && today < end);
    let shown = format!(
        "{}{} comparé à :",
        d.period.title(d.anchor, today),
        if ongoing { " (en cours)" } else { "" }
    );
    let kinds = Comparison::choices(d.period, target);
    let mut bar = Row::new()
        .spacing(8)
        .align_y(Alignment::Center)
        .push(text(shown).size(13).color(c.muted));
    for kind in kinds {
        let active = std::mem::discriminant(&kind) == std::mem::discriminant(&d.comparison);
        bar = bar.push(
            button(text(kind.label(d.period)).size(13))
                .padding([6, 12])
                .style(style::choice(c, active))
                .on_press(DashboardMessage::Compare(kind)),
        );
    }
    if d.comparison.is_custom() {
        // L'entrée de la liste qui couvre la période comparée.
        let current = d
            .choices
            .iter()
            .find(|ch| {
                d.period
                    .range(ch.anchor)
                    .is_some_and(|(s, e)| s <= target && target < e)
            })
            .cloned();
        bar = bar.push(
            pick_list(d.choices.as_slice(), current, DashboardMessage::CompareTo)
                .placeholder("Choisir une période")
                .padding([6, 12])
                .text_size(13)
                .style(style::dropdown(c))
                .menu_style(style::dropdown_menu(c)),
        );
    }
    Some(bar.wrap().vertical_spacing(8).into())
}

fn nav_button<'a>(
    c: &'static Colors,
    label: &'a str,
    on_press: Option<DashboardMessage>,
) -> Element<'a, DashboardMessage> {
    button(text(label).size(13))
        .padding([8, 12])
        .style(style::secondary_button(c))
        .on_press_maybe(on_press)
        .into()
}

// ───────────────────────────── À faire ─────────────────────────────

fn todo<'a>(
    c: &'static Colors,
    s: &'a Stats,
    open: Option<PendingList>,
) -> Element<'a, DashboardMessage> {
    let t = &s.todo;
    // Un bouton qui déplie (▾) ou replie (▴) sa liste.
    // La liste des séances non facturées est une alerte : bouton rouge.
    let toggle = |label: String, list: PendingList, alert: bool| {
        let active = open == Some(list);
        let arrow = if active { "▴" } else { "▾" };
        button(text(format!("{label} {arrow}")).size(13).font(SEMIBOLD))
            .padding([6, 12])
            .style(move |theme: &iced::Theme, status| {
                if alert {
                    style::alert_button(c, active)(theme, status)
                } else {
                    style::choice(c, active)(theme, status)
                }
            })
            .on_press(DashboardMessage::Toggle(list))
    };
    let mut items = Row::new().spacing(8).align_y(Alignment::Center);
    if t.in_progress > 0 {
        let label = plural(
            t.in_progress,
            "consultation en cours",
            "consultations en cours",
        );
        items = items.push(toggle(label, PendingList::InProgress, false));
    }
    if t.unbilled > 0 {
        let label = plural(
            t.unbilled,
            "séance clôturée sans facture",
            "séances clôturées sans facture",
        );
        items = items.push(toggle(label, PendingList::Unbilled, true));
    }
    if t.unpaid > 0 {
        let label = format!(
            "{} · {} — voir",
            plural(t.unpaid, "facture à encaisser", "factures à encaisser"),
            t.unpaid_total
        );
        items = items.push(
            button(text(label).size(13))
                .padding([6, 12])
                .style(style::secondary_button(c))
                .on_press(DashboardMessage::ShowUnpaid),
        );
    }
    if t.in_progress == 0 && t.unbilled == 0 && t.unpaid == 0 {
        items = items.push(pill(
            c,
            "Rien en attente : tout est clôturé, facturé et encaissé.".into(),
            c.accent_soft,
            c.accent_text,
        ));
    }
    let line = row![
        text("À faire").size(13).font(SEMIBOLD).color(c.muted),
        items.wrap().vertical_spacing(8)
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let shown = match open {
        Some(PendingList::InProgress) => Some((&t.in_progress_list, "Consultations en cours")),
        Some(PendingList::Unbilled) => Some((&t.unbilled_list, "Séances clôturées sans facture")),
        None => None,
    };
    match shown {
        Some((list, title)) if !list.is_empty() => column![line, pending_card(c, title, list)]
            .spacing(12)
            .into(),
        _ => line.into(),
    }
}

/// La liste dépliée : un clic ouvre la consultation dans le dossier patient.
fn pending_card<'a>(
    c: &'static Colors,
    title: &'a str,
    list: &'a [Pending],
) -> Element<'a, DashboardMessage> {
    let mut rows = Column::new().spacing(2);
    for p in list.iter().take(SHOWN_PENDING) {
        let reason = if p.visit.reason.trim().is_empty() {
            "Sans motif"
        } else {
            p.visit.reason.as_str()
        };
        rows = rows.push(
            button(
                row![
                    text(p.visit.date.format("%d/%m/%Y").to_string())
                        .color(c.muted)
                        .width(100),
                    text(p.patient.as_str())
                        .font(SEMIBOLD)
                        .color(c.text)
                        .width(Length::FillPortion(2)),
                    text(reason).color(c.muted).width(Length::FillPortion(3)),
                ]
                .spacing(12),
            )
            .width(Length::Fill)
            .padding([8, 10])
            .style(style::list_item(c, false))
            .on_press(DashboardMessage::OpenConsultation {
                patient: p.visit.patient_id,
                consultation: p.visit.id,
            }),
        );
    }
    if list.len() > SHOWN_PENDING {
        rows = rows.push(
            text(format!(
                "… et {} plus ancienne(s).",
                list.len() - SHOWN_PENDING
            ))
            .size(13)
            .color(c.muted),
        );
    }
    card(
        c,
        title,
        Some("Cliquez pour ouvrir la consultation".into()),
        rows.into(),
    )
}

fn pill<'a, M: 'a>(
    c: &'static Colors,
    label: String,
    background: iced::Color,
    color: iced::Color,
) -> Element<'a, M> {
    container(text(label).size(13).font(SEMIBOLD).color(color))
        .padding([6, 12])
        .style(style::tag(c, background))
        .into()
}

// ───────────────────────────── Chiffres clés ─────────────────────────────

fn tiles<'a>(
    c: &'static Colors,
    d: &Dashboard,
    today: NaiveDate,
) -> Vec<Element<'a, DashboardMessage>> {
    let s = &d.stats;
    // Nom de la période comparée, en minuscule : « novembre 2025 ».
    let against = compare_anchor(d.period, d.anchor, d.comparison)
        .map(|anchor| lowercase_first(&d.period.title(anchor, today)));
    let gap =
        |now: i64, before: Option<i64>, format: &dyn Fn(i64) -> String| match (&against, before) {
            (Some(name), Some(before)) => compare(now, before, name, format),
            _ => [String::new(), String::new()],
        };
    let count = |n: i64| n.to_string();
    let money = |n: i64| Amount(n).to_string();

    let [consultations_1, consultations_2] = if against.is_some() {
        gap(
            s.consultations as i64,
            s.compared_consultations.map(|n| n as i64),
            &count,
        )
    } else {
        let days = plural(s.days_worked, "jour travaillé", "jours travaillés");
        [days, String::new()]
    };
    let [revenue_1, revenue_2] = gap(
        s.revenue.cents(),
        s.compared_revenue.map(Amount::cents),
        &money,
    );
    let [cashed_1, cashed_2] = gap(
        s.cashed.cents(),
        s.compared_cashed.map(Amount::cents),
        &money,
    );
    let per_day = if s.days_worked > 1 {
        let avg = s.consultations as f64 / s.days_worked as f64;
        format!("{} par jour travaillé", decimal(avg))
    } else {
        String::new()
    };

    vec![
        tile(
            c,
            "Consultations",
            s.consultations.to_string(),
            [consultations_1, consultations_2, per_day],
        ),
        tile(
            c,
            "Patients vus",
            s.patients_seen.to_string(),
            [
                plural(s.new_patients, "nouveau patient", "nouveaux patients"),
                String::new(),
                String::new(),
            ],
        ),
        tile(
            c,
            "Âge moyen",
            s.average_age
                .map_or("—".into(), |a| format!("{} ans", decimal(a))),
            [sex_summary(s), unknown_sex(s.sex_unknown), String::new()],
        ),
        tile(
            c,
            "Chiffre d'affaires",
            s.revenue.to_string(),
            [
                revenue_1,
                revenue_2,
                plural(s.invoices, "facture émise", "factures émises"),
            ],
        ),
        tile(
            c,
            "Encaissé",
            s.cashed.to_string(),
            [cashed_1, cashed_2, "règlements reçus".into()],
        ),
    ]
}

/// « Novembre 2025 » → « novembre 2025 », pour l'insérer dans une phrase.
fn lowercase_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// « 2 F · 1 H », suivi de « · 1 NB » s'il y a des patients non binaires.
fn sex_summary(s: &Stats) -> String {
    let mut summary = format!("{} F · {} H", s.women, s.men);
    if s.non_binary > 0 {
        summary.push_str(&format!(" · {} NB", s.non_binary));
    }
    summary
}

fn unknown_sex(n: usize) -> String {
    if n == 0 {
        String::new()
    } else {
        format!("{n} non renseigné")
    }
}

/// L'écart avec la période comparée, sur deux lignes courtes pour ne pas
/// déborder d'une tuile étroite : [« +420,00 € (+12 %) », « vs novembre 2025 »],
/// [« autant que », « novembre 2025 »], ou, si la période comparée est vide,
/// [« +1 200,00 € », « vs novembre 2025 (aucune activité) »].
fn compare(now: i64, before: i64, against: &str, format: &dyn Fn(i64) -> String) -> [String; 2] {
    let delta = now - before;
    if delta == 0 {
        return ["autant que".into(), against.into()];
    }
    let sign = if delta > 0 { "+" } else { "−" };
    let value = format!("{sign}{}", format(delta.abs()));
    match delta_percent(now, before) {
        Some(p) => [
            format!("{value} ({sign}{} %)", p.abs()),
            format!("vs {against}"),
        ],
        None => [value, format!("vs {against} (aucune activité)")],
    }
}

fn tile<'a>(
    c: &'static Colors,
    label: &'a str,
    value: String,
    details: [String; 3],
) -> Element<'a, DashboardMessage> {
    let mut col = column![
        text(label).size(12).font(SEMIBOLD).color(c.muted),
        text(value).size(22).font(BOLD).color(c.text),
    ]
    .spacing(4);
    // Toujours trois lignes de détail : les remplies d'abord, puis des lignes
    // vides, pour que toutes les tuiles d'une rangée aient la même hauteur
    // sans trou au milieu (en vue Jour, il n'y a pas d'écart à afficher).
    let (filled, blank): (Vec<String>, Vec<String>) =
        details.into_iter().partition(|d| !d.is_empty());
    for detail in filled.into_iter().chain(blank) {
        let detail = if detail.is_empty() {
            " ".to_string()
        } else {
            detail
        };
        col = col.push(text(detail).size(12).color(c.muted));
    }
    container(col)
        .padding([14, 18])
        .width(Length::Fill)
        .style(style::card(c))
        .into()
}

/// Range des éléments en lignes de `per_row`, de largeurs égales.
fn grid<'a>(
    items: Vec<Element<'a, DashboardMessage>>,
    per_row: usize,
) -> Element<'a, DashboardMessage> {
    let mut rows = Column::new().spacing(16);
    let mut items = items.into_iter().peekable();
    while items.peek().is_some() {
        let mut line = Row::new().spacing(16).height(Length::Shrink);
        for _ in 0..per_row {
            line = match items.next() {
                Some(item) => line.push(item),
                // Case vide pour garder des tuiles de même largeur.
                None => line.push(space().width(Length::Fill)),
            };
        }
        rows = rows.push(line);
    }
    rows.into()
}

// ───────────────────────────── Activité ─────────────────────────────

fn chart_caption(period: Period) -> String {
    match period {
        Period::Day => "Consultations par heure",
        Period::Week | Period::Month => "Consultations par jour",
        Period::Year => "Consultations par mois",
        Period::AllTime => "Consultations par année",
    }
    .into()
}

fn activity<'a>(c: &'static Colors, s: &Stats, period: Period) -> Element<'a, DashboardMessage> {
    if s.consultations == 0 && period != Period::AllTime {
        return empty(c, "Aucune consultation sur cette période.");
    }
    let max = s.chart.iter().map(|b| b.count).max().unwrap_or(0);
    // Avec beaucoup de barres (un mois), on n'écrit qu'un libellé sur cinq.
    let dense = s.chart.len() > 16;
    let bars = s.chart.iter().enumerate().map(|(i, b)| {
        let label = if !dense || i == 0 || (i + 1) % 5 == 0 {
            b.label.clone()
        } else {
            String::new()
        };
        column_bar(c, b, max, label)
    });
    Row::with_children(bars)
        .spacing(if dense { 3 } else { 8 })
        .into()
}

fn column_bar<'a>(
    c: &'static Colors,
    b: &Bar,
    max: usize,
    label: String,
) -> Element<'a, DashboardMessage> {
    let p = portion(b.count, max);
    let mut col = Column::new()
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .height(Length::Fill)
        .spacing(2);
    if p < 100 {
        col = col.push(space().height(Length::FillPortion(100 - p)));
    }
    if b.count > 0 {
        col = col.push(text(b.count.to_string()).size(11).color(c.muted));
    }
    if p > 0 {
        col = col.push(
            container(space())
                .width(Length::Fill)
                .height(Length::FillPortion(p))
                .style(style::bar(c)),
        );
    }
    column![
        container(col).height(150),
        text(label).size(11).color(c.muted)
    ]
    .spacing(6)
    .align_x(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// Part (sur 100) de `count` dans `total` (le total d'une section, ou la plus
/// haute colonne de l'histogramme) ; une valeur non nulle reste toujours
/// visible.
fn portion(count: usize, max: usize) -> u16 {
    if count == 0 || max == 0 {
        0
    } else {
        ((count * 100 / max).max(3)) as u16
    }
}

// ───────────────────────────── Répartitions ─────────────────────────────

fn reasons_card<'a>(c: &'static Colors, s: &Stats) -> Element<'a, DashboardMessage> {
    let content: Element<'a, DashboardMessage> = if s.reasons.is_empty() {
        empty(c, "Aucun motif renseigné sur cette période.")
    } else {
        // Part de chaque motif parmi toutes les séances avec motif.
        let total: usize = s.reasons.iter().map(|r| r.count).sum();
        let mut list = Column::new().spacing(10);
        for r in s.reasons.iter().take(TOP_REASONS) {
            list = list.push(hbar(
                c,
                r.label.clone(),
                r.count,
                total,
                r.count.to_string(),
            ));
        }
        let others: usize = s.reasons.iter().skip(TOP_REASONS).map(|r| r.count).sum();
        if others > 0 {
            let label = plural(
                s.reasons.len() - TOP_REASONS,
                "autre motif",
                "autres motifs",
            );
            list = list.push(hbar(c, label, others, total, others.to_string()));
        }
        if s.without_reason > 0 {
            list = list.push(
                text(plural(
                    s.without_reason,
                    "séance sans motif renseigné",
                    "séances sans motif renseigné",
                ))
                .size(12)
                .color(c.muted),
            );
        }
        list.into()
    };
    card(c, "Motifs de consultation", None, content)
}

fn patients_card<'a>(c: &'static Colors, s: &Stats) -> Element<'a, DashboardMessage> {
    if s.patients_seen == 0 {
        return card(
            c,
            "Patientèle",
            None,
            empty(c, "Aucun patient vu sur cette période."),
        );
    }
    let mut list = Column::new().spacing(10);
    for g in &s.age_groups {
        list = list.push(hbar(
            c,
            g.label.clone(),
            g.count,
            s.patients_seen,
            percent(g.count, s.patients_seen),
        ));
    }
    let sexes = [
        ("Femmes", s.women),
        ("Hommes", s.men),
        ("Non binaire", s.non_binary),
        ("Non renseigné", s.sex_unknown),
    ];
    let mut by_sex = Column::new().spacing(10);
    for (label, n) in sexes.into_iter().filter(|(_, n)| *n > 0) {
        by_sex = by_sex.push(hbar(
            c,
            label.into(),
            n,
            s.patients_seen,
            percent(n, s.patients_seen),
        ));
    }
    let content = column![
        subtitle(c, "Tranches d'âge"),
        list,
        super::hline(c),
        subtitle(c, "Sexe"),
        by_sex,
    ]
    .spacing(12);
    card(
        c,
        "Patientèle",
        Some(plural(s.patients_seen, "patient vu", "patients vus")),
        content.into(),
    )
}

fn kinds_card<'a>(c: &'static Colors, s: &Stats) -> Element<'a, DashboardMessage> {
    if s.consultations == 0 {
        return card(
            c,
            "Types de séance",
            None,
            empty(c, "Aucune consultation sur cette période."),
        );
    }
    let list = Column::with_children(Kind::ALL.iter().zip(s.by_kind).map(|(kind, n)| {
        hbar(
            c,
            kind.label().into(),
            n,
            s.consultations,
            percent(n, s.consultations),
        )
    }))
    .spacing(10);
    card(c, "Types de séance", None, list.into())
}

fn money_card<'a>(c: &'static Colors, s: &Stats) -> Element<'a, DashboardMessage> {
    if s.invoices == 0 {
        return card(
            c,
            "Facturation",
            None,
            empty(c, "Aucune facture émise sur cette période."),
        );
    }
    let shares = |items: &[Share]| -> Column<'a, DashboardMessage> {
        // Les lignes d'une section somment à son total (« Pas encore réglé »
        // compris pour les paiements) : chaque barre en est la part.
        let total = items.iter().map(|i| i.count).sum();
        Column::with_children(items.iter().map(|i| {
            hbar(
                c,
                i.label.clone(),
                i.count,
                total,
                format!("{} · {}", i.count, i.amount),
            )
        }))
        .spacing(10)
    };
    let content = column![
        subtitle(c, "Moyens de paiement"),
        shares(&s.by_payment),
        super::hline(c),
        subtitle(c, "Tarifs"),
        shares(&s.by_rate),
    ]
    .spacing(12);
    card(
        c,
        "Facturation",
        Some(plural(s.invoices, "facture émise", "factures émises")),
        content.into(),
    )
}

/// Une ligne « libellé ▬▬▬▬░░░ valeur ». La barre est la part de `count`
/// dans `total` : à 50 %, elle est à moitié remplie, jamais pleine.
fn hbar<'a>(
    c: &'static Colors,
    label: String,
    count: usize,
    total: usize,
    value: String,
) -> Element<'a, DashboardMessage> {
    let p = portion(count, total);
    let mut fill = Row::new().height(8);
    if p > 0 {
        fill = fill.push(
            container(space())
                .width(Length::FillPortion(p))
                .height(8)
                .style(style::bar(c)),
        );
    }
    if p < 100 {
        fill = fill.push(space().width(Length::FillPortion(100 - p)));
    }
    row![
        text(label)
            .size(13)
            .color(c.text)
            .width(Length::FillPortion(5)),
        container(fill)
            .width(Length::FillPortion(6))
            .style(style::bar_track(c)),
        text(value)
            .size(13)
            .font(SEMIBOLD)
            .color(c.text)
            .width(Length::FillPortion(4))
            .align_x(Alignment::End),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

// ───────────────────────────── Petits outils ─────────────────────────────

fn card<'a>(
    c: &'static Colors,
    title: &'a str,
    caption: Option<String>,
    content: Element<'a, DashboardMessage>,
) -> Element<'a, DashboardMessage> {
    let mut head = Row::new().spacing(8).align_y(Alignment::Center);
    head = head.push(text(title).size(15).font(BOLD).color(c.text));
    if let Some(caption) = caption {
        head = head
            .push(space::horizontal())
            .push(text(caption).size(12).color(c.muted));
    }
    container(column![head, content].spacing(16))
        .padding([18, 22])
        .width(Length::Fill)
        .style(style::card(c))
        .into()
}

/// Deux cartes côte à côte, ou l'une sous l'autre si la place manque.
fn pair<'a>(
    side_by_side: bool,
    a: Element<'a, DashboardMessage>,
    b: Element<'a, DashboardMessage>,
) -> Element<'a, DashboardMessage> {
    if side_by_side {
        row![a, b].spacing(16).into()
    } else {
        column![a, b].spacing(20).into()
    }
}

fn subtitle<'a>(c: &'static Colors, label: &'a str) -> Element<'a, DashboardMessage> {
    text(label).size(12).font(SEMIBOLD).color(c.muted).into()
}

fn empty<'a>(c: &'static Colors, message: &'a str) -> Element<'a, DashboardMessage> {
    text(message).color(c.muted).into()
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n > 1 { many } else { one })
}

/// « 41,3 » : une décimale, virgule à la française.
fn decimal(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}

fn percent(n: usize, total: usize) -> String {
    (n * 100 + total / 2)
        .checked_div(total)
        .map_or("—".into(), |p| format!("{p} %"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_par_sexe() {
        let mut s = Stats {
            women: 2,
            men: 1,
            ..Stats::default()
        };
        assert_eq!(sex_summary(&s), "2 F · 1 H");
        s.non_binary = 1;
        assert_eq!(sex_summary(&s), "2 F · 1 H · 1 NB");
    }

    #[test]
    fn remplissage_en_part_du_total() {
        assert_eq!(portion(5, 10), 50);
        assert_eq!(portion(3, 10), 30);
        assert_eq!(portion(10, 10), 100);
        // Une valeur minuscule reste visible : un trait de 3 %.
        assert_eq!(portion(1, 1000), 3);
        assert_eq!(portion(0, 10), 0);
        assert_eq!(portion(0, 0), 0);
    }

    #[test]
    fn texte_d_ecart() {
        let money = |n: i64| Amount(n).to_string();
        let count = |n: i64| n.to_string();
        assert_eq!(
            compare(112_000, 100_000, "novembre 2025", &money),
            [
                format!("+{} (+12 %)", Amount(12_000)),
                "vs novembre 2025".into()
            ]
        );
        assert_eq!(compare(35, 38, "2025", &count), ["−3 (−8 %)", "vs 2025"]);
        assert_eq!(
            compare(7, 7, "novembre 2025", &count),
            ["autant que", "novembre 2025"]
        );
        assert_eq!(
            compare(120_000, 0, "novembre 2025", &money),
            [
                format!("+{}", Amount(120_000)),
                "vs novembre 2025 (aucune activité)".into()
            ]
        );
    }

    #[test]
    fn navigation_selon_la_vue() {
        assert_eq!(current_label(Period::Day), Some("Aujourd'hui"));
        assert_eq!(current_label(Period::Week), Some("Cette semaine"));
        assert_eq!(current_label(Period::Month), Some("Ce mois-ci"));
        assert_eq!(current_label(Period::Year), Some("Cette année"));
        assert_eq!(current_label(Period::AllTime), None);
    }

    #[test]
    fn minuscule_initiale() {
        assert_eq!(lowercase_first("Novembre 2025"), "novembre 2025");
        assert_eq!(lowercase_first("2025"), "2025");
        assert_eq!(
            lowercase_first("Semaine du 3 au 9 novembre 2025"),
            "semaine du 3 au 9 novembre 2025"
        );
    }
}

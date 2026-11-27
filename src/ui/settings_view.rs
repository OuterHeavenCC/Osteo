//! La page « Paramètres » : praticien, cabinet, tarifs, facturation,
//! sauvegardes.
//!
//! Chaque carte s'enregistre **indépendamment**, avec son propre bouton :
//! enregistrer les tarifs n'enregistre pas une saisie à moitié faite dans la
//! carte « Cabinet ». Pour cela, le formulaire garde un brouillon complet, et
//! l'enregistrement d'une carte (`Section`) ne recopie que ses champs dans
//! les paramètres enregistrés.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use iced::widget::{Column, button, column, container, row, scrollable, space, text, text_input};
use iced::{Alignment, Element, Length};

use super::style;
use crate::db::BackupInfo;
use crate::model::settings::Rate;
use crate::model::{Amount, Settings};
use crate::theme::{BOLD, Colors, SEMIBOLD};

/// Les cartes de la page, chacune enregistrée séparément.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Practitioner,
    Office,
    Rates,
    Invoicing,
    Backups,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    FirstName,
    FamilyName,
    Title,
    ProfessionalIdLabel,
    ProfessionalId,
    Siret,
    OfficeName,
    Street,
    Complement,
    Zipcode,
    City,
    Phone,
    Email,
    Footer,
    StartNumber,
    BackupDir,
    BackupKeep,
}

impl Field {
    /// La carte à laquelle appartient le champ.
    fn section(self) -> Section {
        match self {
            Field::FirstName
            | Field::FamilyName
            | Field::Title
            | Field::ProfessionalIdLabel
            | Field::ProfessionalId
            | Field::Siret => Section::Practitioner,
            Field::OfficeName
            | Field::Street
            | Field::Complement
            | Field::Zipcode
            | Field::City
            | Field::Phone
            | Field::Email => Section::Office,
            Field::Footer | Field::StartNumber => Section::Invoicing,
            Field::BackupDir | Field::BackupKeep => Section::Backups,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateField {
    Name,
    Label,
    Amount,
}

#[derive(Debug, Clone)]
pub enum SettingsMessage {
    Changed(Field, String),
    // Édition de la liste des tarifs (`usize` : position du tarif).
    RateChanged(usize, RateField, String),
    AddRate,
    RemoveRate(usize),
    SetDefaultRate(usize),
    /// Enregistre une carte (traité par l'application).
    Save(Section),
    // Actions de sauvegarde (traitées par l'application, pas par le formulaire).
    BackupNow,
    ExportBackup,
    PickRestore,
    ConfirmRestore,
    AbortRestore,
    PickBackupDir,
    OpenBackupDir,
}

/// Un tarif en cours d'édition : le montant reste du texte jusqu'à la validation.
#[derive(Debug, Clone)]
struct RateInput {
    name: String,
    label: String,
    amount: String,
}

/// L'état des sauvegardes, affiché dans la carte du même nom.
pub struct BackupStatus<'a> {
    /// Possédé (`PathBuf`) et non emprunté (`&Path`) : ce chemin est calculé
    /// à la volée dans `view`, il n'existe nulle part ailleurs à emprunter.
    pub dir: PathBuf,
    pub last: Option<NaiveDateTime>,
    pub count: usize,
    /// Sauvegarde choisie pour être restaurée, en attente de confirmation.
    pub pending_restore: Option<(&'a Path, &'a BackupInfo)>,
}

/// Le formulaire garde des textes ; la conversion (montant, numéro) se fait
/// à l'enregistrement, comme pour la date de naissance du patient.
pub struct SettingsForm {
    /// Brouillon des champs texte simples.
    draft: Settings,
    rates: Vec<RateInput>,
    default_rate: usize,
    start_number: String,
    backup_keep: String,
    /// Cartes modifiées depuis leur dernier enregistrement.
    dirty: HashSet<Section>,
    /// Erreur de validation, rattachée à la carte concernée.
    error: Option<(Section, String)>,
    /// Dernière carte enregistrée avec succès (pour afficher « ✓ Enregistré »).
    saved: Option<Section>,
}

impl SettingsForm {
    pub fn new(settings: &Settings) -> Self {
        Self {
            rates: settings
                .rates
                .iter()
                .map(|r| RateInput { name: r.name.clone(), label: r.label.clone(), amount: r.amount.to_input() })
                .collect(),
            default_rate: settings.default_rate,
            start_number: settings.invoice_start_number.to_string(),
            backup_keep: settings.backup_keep.to_string(),
            draft: settings.clone(),
            dirty: HashSet::new(),
            error: None,
            saved: None,
        }
    }

    /// Des modifications attendent-elles d'être enregistrées ?
    pub fn has_unsaved_changes(&self) -> bool {
        !self.dirty.is_empty()
    }

    /// L'erreur de validation en cours, s'il y en a une (utile aux tests ;
    /// l'interface l'affiche directement dans la carte concernée).
    #[cfg(test)]
    pub fn error(&self) -> Option<&str> {
        self.error.as_ref().map(|(_, message)| message.as_str())
    }

    fn field_mut(&mut self, field: Field) -> &mut String {
        let s = &mut self.draft;
        match field {
            Field::FirstName => &mut s.practitioner_first_name,
            Field::FamilyName => &mut s.practitioner_family_name,
            Field::Title => &mut s.practitioner_title,
            Field::ProfessionalIdLabel => &mut s.professional_id_label,
            Field::ProfessionalId => &mut s.professional_id,
            Field::Siret => &mut s.siret,
            Field::OfficeName => &mut s.office_name,
            Field::Street => &mut s.address_street,
            Field::Complement => &mut s.address_complement,
            Field::Zipcode => &mut s.address_zipcode,
            Field::City => &mut s.address_city,
            Field::Phone => &mut s.phone,
            Field::Email => &mut s.email,
            Field::Footer => &mut s.invoice_footer,
            Field::StartNumber => &mut self.start_number,
            Field::BackupDir => &mut s.backup_dir,
            Field::BackupKeep => &mut self.backup_keep,
        }
    }

    fn value(&self, field: Field) -> &str {
        let s = &self.draft;
        match field {
            Field::FirstName => &s.practitioner_first_name,
            Field::FamilyName => &s.practitioner_family_name,
            Field::Title => &s.practitioner_title,
            Field::ProfessionalIdLabel => &s.professional_id_label,
            Field::ProfessionalId => &s.professional_id,
            Field::Siret => &s.siret,
            Field::OfficeName => &s.office_name,
            Field::Street => &s.address_street,
            Field::Complement => &s.address_complement,
            Field::Zipcode => &s.address_zipcode,
            Field::City => &s.address_city,
            Field::Phone => &s.phone,
            Field::Email => &s.email,
            Field::Footer => &s.invoice_footer,
            Field::StartNumber => &self.start_number,
            Field::BackupDir => &s.backup_dir,
            Field::BackupKeep => &self.backup_keep,
        }
    }

    pub fn update(&mut self, message: SettingsMessage) {
        // Chaque branche renvoie la carte touchée, pour la marquer modifiée.
        let section = match message {
            SettingsMessage::Changed(field, value) => {
                *self.field_mut(field) = value;
                field.section()
            }
            SettingsMessage::RateChanged(index, field, value) => {
                // `get_mut` renvoie `None` si l'index n'existe pas : pas de panique.
                if let Some(rate) = self.rates.get_mut(index) {
                    match field {
                        RateField::Name => rate.name = value,
                        RateField::Label => rate.label = value,
                        RateField::Amount => rate.amount = value,
                    }
                }
                Section::Rates
            }
            SettingsMessage::AddRate => {
                self.rates.push(RateInput { name: String::new(), label: Rate::standard().label, amount: String::new() });
                Section::Rates
            }
            SettingsMessage::RemoveRate(index) => {
                // On garde toujours au moins un tarif.
                if self.rates.len() > 1 && index < self.rates.len() {
                    self.rates.remove(index);
                    // Le tarif par défaut suit son déplacement dans la liste.
                    if self.default_rate > index || self.default_rate >= self.rates.len() {
                        self.default_rate = self.default_rate.saturating_sub(1);
                    }
                }
                Section::Rates
            }
            SettingsMessage::SetDefaultRate(index) => {
                if index < self.rates.len() {
                    self.default_rate = index;
                }
                Section::Rates
            }
            // Les autres messages sont des actions traitées par l'application.
            _ => return,
        };
        self.dirty.insert(section);
        if self.saved == Some(section) {
            self.saved = None;
        }
    }

    /// Prépare l'enregistrement d'une carte : part des paramètres enregistrés
    /// (`current`) et n'y recopie que les champs de cette carte.
    ///
    /// En cas d'erreur, le message est rattaché à la carte et rien ne change.
    pub fn save(&mut self, section: Section, current: &Settings) -> Option<Settings> {
        match self.apply(section, current.clone()) {
            Ok(settings) => Some(settings),
            Err(message) => {
                self.error = Some((section, message));
                None
            }
        }
    }

    /// À appeler une fois l'enregistrement réussi en base.
    pub fn mark_saved(&mut self, section: Section) {
        self.dirty.remove(&section);
        self.error = None;
        self.saved = Some(section);
    }

    /// À appeler si l'écriture en base a échoué.
    pub fn mark_failed(&mut self, section: Section, message: String) {
        self.error = Some((section, message));
    }

    fn apply(&self, section: Section, mut s: Settings) -> Result<Settings, String> {
        let d = &self.draft;
        match section {
            Section::Practitioner => {
                s.practitioner_first_name = d.practitioner_first_name.trim().to_string();
                s.practitioner_family_name = d.practitioner_family_name.trim().to_string();
                s.practitioner_title = d.practitioner_title.trim().to_string();
                s.professional_id_label = d.professional_id_label.trim().to_string();
                s.professional_id = d.professional_id.trim().to_string();
                s.siret = d.siret.trim().to_string();
            }
            Section::Office => {
                s.office_name = d.office_name.trim().to_string();
                s.address_street = d.address_street.trim().to_string();
                s.address_complement = d.address_complement.trim().to_string();
                s.address_zipcode = d.address_zipcode.trim().to_string();
                s.address_city = d.address_city.trim().to_string();
                s.phone = d.phone.trim().to_string();
                s.email = d.email.trim().to_string();
            }
            Section::Rates => {
                s.rates = validate_rates(&self.rates)?;
                s.default_rate = self.default_rate.min(s.rates.len() - 1);
            }
            Section::Invoicing => {
                s.invoice_footer = d.invoice_footer.trim().to_string();
                s.invoice_start_number = parse_at_least_one(&self.start_number)
                    .ok_or("Le numéro de reprise doit être un entier supérieur ou égal à 1.")?;
            }
            Section::Backups => {
                s.backup_dir = d.backup_dir.trim().to_string();
                s.backup_keep = parse_at_least_one(&self.backup_keep)
                    .ok_or("Le nombre de sauvegardes à conserver doit être d'au moins 1.")?;
            }
        }
        Ok(s)
    }
}

fn parse_at_least_one(input: &str) -> Option<i64> {
    input.trim().parse().ok().filter(|n: &i64| *n >= 1)
}

/// Vérifie les tarifs saisis : noms uniques et non vides, montants valides.
fn validate_rates(inputs: &[RateInput]) -> Result<Vec<Rate>, String> {
    let mut rates: Vec<Rate> = Vec::with_capacity(inputs.len());
    for (i, input) in inputs.iter().enumerate() {
        let position = i + 1;
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(format!("Tarif n° {position} : le nom est obligatoire."));
        }
        if rates.iter().any(|r| r.name.to_lowercase() == name.to_lowercase()) {
            return Err(format!("Deux tarifs s'appellent « {name} » : les noms doivent être différents."));
        }
        let label = input.label.trim().to_string();
        if label.is_empty() {
            return Err(format!("Tarif « {name} » : la désignation sur la facture est obligatoire."));
        }
        let amount = Amount::parse(&input.amount)
            .filter(|a| a.cents() > 0)
            .ok_or(format!("Tarif « {name} » : montant invalide (exemple : 60 ou 55,50)."))?;
        rates.push(Rate { name, label, amount });
    }
    if rates.is_empty() {
        return Err("Il faut au moins un tarif.".into());
    }
    Ok(rates)
}

// ───────────────────────────── Affichage ─────────────────────────────

pub fn view<'a>(
    c: &'static Colors,
    form: &'a SettingsForm,
    backups: BackupStatus<'a>,
) -> Element<'a, SettingsMessage> {
    let input = |field: Field, label: &'a str, placeholder: &'a str| -> Element<'a, SettingsMessage> {
        column![
            text(label).size(13).font(SEMIBOLD).color(c.text),
            text_input(placeholder, form.value(field))
                .on_input(move |v| SettingsMessage::Changed(field, v))
                .padding([10, 12])
                .style(style::input(c)),
        ]
        .spacing(6)
        .width(Length::Fill)
        .into()
    };

    let practitioner = card(
        c,
        form,
        Section::Practitioner,
        "Praticien",
        column![
            row![input(Field::FirstName, "Prénom *", ""), input(Field::FamilyName, "Nom *", "")].spacing(16),
            input(Field::Title, "Titre", "Ostéopathe D.O."),
            row![
                input(Field::ProfessionalIdLabel, "Libellé de l'identifiant", "N° ADELI"),
                input(Field::ProfessionalId, "Identifiant professionnel *", ""),
            ]
            .spacing(16),
            input(Field::Siret, "SIRET *", "123 456 789 00012"),
        ]
        .spacing(16),
    );

    let office = card(
        c,
        form,
        Section::Office,
        "Cabinet",
        column![
            input(Field::OfficeName, "Nom du cabinet", "Facultatif"),
            input(Field::Street, "Adresse *", "N° et rue"),
            input(Field::Complement, "Complément d'adresse", ""),
            row![input(Field::Zipcode, "Code postal", ""), input(Field::City, "Ville *", "")].spacing(16),
            row![input(Field::Phone, "Téléphone", ""), input(Field::Email, "E-mail", "")].spacing(16),
        ]
        .spacing(16),
    );

    let invoicing = card(
        c,
        form,
        Section::Invoicing,
        "Facturation",
        column![
            input(Field::Footer, "Mentions en bas de facture", ""),
            input(Field::StartNumber, "Premier numéro de facture de l'année", "1"),
            text("Si vous arrivez d'un autre logiciel en cours d'année, indiquez ici le numéro qui suit votre dernière facture. Il ne s'applique que tant qu'aucune facture n'a été émise cette année.")
                .size(12)
                .color(c.muted),
        ]
        .spacing(16),
    );

    let backups = backup_card(
        c,
        form,
        &backups,
        input(Field::BackupDir, "Dossier des sauvegardes automatiques", "Dossier par défaut"),
        input(Field::BackupKeep, "Nombre à conserver", "30"),
    );

    scrollable(
        container(
            column![
                text("Paramètres").size(22).font(BOLD).color(c.text),
                text("Ces informations figurent sur vos factures. Les champs * sont obligatoires pour facturer.")
                    .color(c.muted),
                practitioner,
                office,
                rates_card(c, form),
                invoicing,
                backups,
            ]
            .spacing(20)
            .max_width(900),
        )
        .padding([24, 32]),
    )
    .height(Length::Fill)
    .into()
}

/// Le pied d'une carte : état de la carte et bouton « Enregistrer ».
fn save_bar<'a>(c: &'static Colors, form: &'a SettingsForm, section: Section) -> Element<'a, SettingsMessage> {
    let dirty = form.dirty.contains(&section);
    let status: Element<'a, SettingsMessage> = match &form.error {
        Some((s, message)) if *s == section => text(message.as_str()).size(13).color(c.danger).into(),
        _ if dirty => text("Modifications non enregistrées").size(13).color(c.muted).into(),
        _ if form.saved == Some(section) => text("✓ Enregistré").size(13).color(c.accent_text).into(),
        _ => space().into(),
    };
    row![
        container(status).width(Length::Fill),
        button(text("Enregistrer").font(SEMIBOLD))
            .padding([8, 16])
            .style(style::primary_button(c))
            // Inactif tant qu'il n'y a rien à enregistrer dans cette carte.
            .on_press_maybe(dirty.then_some(SettingsMessage::Save(section))),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

/// La carte « Tarifs » : une ligne par tarif.
fn rates_card<'a>(c: &'static Colors, form: &'a SettingsForm) -> Element<'a, SettingsMessage> {
    let header = row![
        text("Nom").size(12).font(SEMIBOLD).color(c.muted).width(170),
        text("Désignation sur la facture").size(12).font(SEMIBOLD).color(c.muted).width(Length::Fill),
        text("Montant (€)").size(12).font(SEMIBOLD).color(c.muted).width(100),
        space().width(232),
    ]
    .spacing(10);

    let can_remove = form.rates.len() > 1;
    let rows = Column::with_children(form.rates.iter().enumerate().map(|(index, rate)| {
        // Petite fabrique de champ : chaque champ envoie (position, champ, texte).
        let field = |value: &'a str, placeholder: &'a str, which: RateField| {
            text_input(placeholder, value)
                .on_input(move |v| SettingsMessage::RateChanged(index, which, v))
                .padding([8, 10])
                .style(style::input(c))
        };
        let is_default = index == form.default_rate;
        row![
            field(&rate.name, "Enfant", RateField::Name).width(170),
            field(&rate.label, "Consultation d'ostéopathie", RateField::Label).width(Length::Fill),
            field(&rate.amount, "50", RateField::Amount).width(100),
            button(text(if is_default { "★ Par défaut" } else { "☆ Par défaut" }).size(13))
                .padding([8, 10])
                .width(122)
                .style(style::choice(c, is_default))
                .on_press(SettingsMessage::SetDefaultRate(index)),
            button(text("Supprimer").size(13))
                .padding([8, 10])
                .width(100)
                .style(style::secondary_button(c))
                .on_press_maybe(can_remove.then_some(SettingsMessage::RemoveRate(index))),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    }))
    .spacing(8);

    card(
        c,
        form,
        Section::Rates,
        "Tarifs",
        column![
            text("Proposés à la facturation d'une consultation. Le montant et la désignation restent modifiables au cas par cas.")
                .size(12)
                .color(c.muted),
            header,
            rows,
            button(text("+ Ajouter un tarif").font(SEMIBOLD))
                .padding([8, 14])
                .style(style::secondary_button(c))
                .on_press(SettingsMessage::AddRate),
        ]
        .spacing(12),
    )
}

fn backup_card<'a>(
    c: &'static Colors,
    form: &'a SettingsForm,
    status: &BackupStatus<'a>,
    dir_input: Element<'a, SettingsMessage>,
    keep_input: Element<'a, SettingsMessage>,
) -> Element<'a, SettingsMessage> {
    let button_ = |label: &'a str, message: SettingsMessage| {
        button(text(label).font(SEMIBOLD))
            .padding([8, 14])
            .style(style::secondary_button(c))
            .on_press(message)
    };

    let last = match status.last {
        Some(date) => format!(
            "Dernière sauvegarde automatique : {} · {} conservée(s)",
            date.format("%d/%m/%Y à %H:%M"),
            status.count
        ),
        None => "Aucune sauvegarde automatique pour l'instant.".to_string(),
    };

    let mut content = column![
        text(last).color(c.text),
        text(format!("Dossier : {}", status.dir.display())).size(12).color(c.muted),
        // Les actions immédiates d'abord…
        row![
            button_("Sauvegarder maintenant", SettingsMessage::BackupNow),
            button_("Exporter…", SettingsMessage::ExportBackup),
            button_("Restaurer…", SettingsMessage::PickRestore),
            space::horizontal(),
            button_("Ouvrir le dossier", SettingsMessage::OpenBackupDir),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(14);

    if let Some((path, info)) = status.pending_restore {
        content = content.push(
            container(
                column![
                    text("Restaurer cette sauvegarde ?").font(BOLD).color(c.danger),
                    text(path.display().to_string()).size(12).color(c.text),
                    text(format!(
                        "{} patient(s) · {} consultation(s) · {} facture(s)",
                        info.patients, info.consultations, info.invoices
                    ))
                    .color(c.text),
                    text("Toutes les données actuelles seront remplacées. Une copie de sécurité de vos données actuelles est faite juste avant, dans le dossier des sauvegardes.")
                        .size(12)
                        .color(c.text),
                    row![
                        space::horizontal(),
                        button_("Annuler", SettingsMessage::AbortRestore),
                        button(text("Remplacer mes données").font(SEMIBOLD))
                            .padding([8, 14])
                            .style(style::primary_button(c))
                            .on_press(SettingsMessage::ConfirmRestore),
                    ]
                    .spacing(8),
                ]
                .spacing(8),
            )
            .padding([14, 16])
            .width(Length::Fill)
            .style(style::danger_banner(c)),
        );
    }

    // … puis les réglages, enregistrés par le bouton de la carte.
    let content = content
        .push(super::hline(c))
        .push(
            row![
                container(dir_input).width(Length::FillPortion(3)),
                container(keep_input).width(Length::FillPortion(1)),
            ]
            .spacing(16)
            .align_y(Alignment::End),
        )
        .push(row![button_("Choisir le dossier…", SettingsMessage::PickBackupDir)])
        .push(
            text("Une sauvegarde est faite à l'ouverture si la dernière a plus de 20 h, et à la fermeture si des données ont changé. Pour vous protéger d'une panne de disque, choisissez un dossier sur une clé USB ou un dossier synchronisé.")
                .size(12)
                .color(c.muted),
        );

    card(c, form, Section::Backups, "Sauvegardes", content)
}

/// Une carte : titre, contenu, puis sa barre d'enregistrement.
fn card<'a>(
    c: &'static Colors,
    form: &'a SettingsForm,
    section: Section,
    title: &'a str,
    content: impl Into<Element<'a, SettingsMessage>>,
) -> Element<'a, SettingsMessage> {
    container(
        column![
            text(title).size(16).font(BOLD).color(c.text),
            content.into(),
            super::hline(c),
            save_bar(c, form, section),
        ]
        .spacing(16),
    )
    .padding([18, 22])
    .width(Length::Fill)
    .style(style::card(c))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ajoute un tarif complet au formulaire.
    fn add(f: &mut SettingsForm, name: &str, amount: &str) {
        f.update(SettingsMessage::AddRate);
        let i = f.rates.len() - 1;
        f.update(SettingsMessage::RateChanged(i, RateField::Name, name.into()));
        f.update(SettingsMessage::RateChanged(i, RateField::Amount, amount.into()));
    }

    fn save_rates(f: &SettingsForm) -> Result<Settings, String> {
        f.apply(Section::Rates, Settings::default())
    }

    #[test]
    fn ajouter_des_tarifs_et_changer_le_defaut() {
        let mut f = SettingsForm::new(&Settings::default());
        add(&mut f, "Enfant", "50");
        add(&mut f, "Be Good Fitness", "50");
        f.update(SettingsMessage::SetDefaultRate(1));

        let s = save_rates(&f).unwrap();
        let names: Vec<&str> = s.rates.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Consultation", "Enfant", "Be Good Fitness"]);
        assert_eq!(s.default_rate().name, "Enfant");
        assert_eq!(s.rates[2].amount, Amount(5000));
    }

    #[test]
    fn supprimer_un_tarif_garde_le_bon_defaut() {
        let mut f = SettingsForm::new(&Settings::default());
        add(&mut f, "Enfant", "50");
        add(&mut f, "Sport", "50");
        f.update(SettingsMessage::SetDefaultRate(2)); // « Sport »
        f.update(SettingsMessage::RemoveRate(0)); // on retire « Consultation »
        assert_eq!(save_rates(&f).unwrap().default_rate().name, "Sport");

        f.update(SettingsMessage::RemoveRate(1)); // on retire le tarif par défaut
        f.update(SettingsMessage::RemoveRate(0)); // refusé : c'est le dernier
        let s = save_rates(&f).unwrap();
        assert_eq!(s.rates.len(), 1);
        assert_eq!(s.default_rate().name, "Enfant");
    }

    #[test]
    fn tarifs_invalides_refuses() {
        let mut f = SettingsForm::new(&Settings::default());
        add(&mut f, "consultation", "50"); // même nom, casse différente
        assert!(save_rates(&f).unwrap_err().contains("différents"));

        let mut f = SettingsForm::new(&Settings::default());
        add(&mut f, "Enfant", "0");
        assert!(save_rates(&f).is_err());

        let mut f = SettingsForm::new(&Settings::default());
        add(&mut f, "", "50");
        assert!(save_rates(&f).is_err());
    }

    #[test]
    fn chaque_carte_s_enregistre_independamment() {
        let current = Settings::default();
        let mut f = SettingsForm::new(&current);
        f.update(SettingsMessage::Changed(Field::Siret, "123".into()));
        f.update(SettingsMessage::Changed(Field::City, "Lyon".into()));
        assert!(f.dirty.contains(&Section::Practitioner) && f.dirty.contains(&Section::Office));

        // On n'enregistre que la carte « Praticien »…
        let saved = f.save(Section::Practitioner, &current).unwrap();
        f.mark_saved(Section::Practitioner);
        assert_eq!(saved.siret, "123");
        assert_eq!(saved.address_city, "", "la carte Cabinet n'est pas enregistrée");

        // … la carte « Cabinet » reste en attente, avec sa saisie.
        assert!(f.has_unsaved_changes());
        assert_eq!(f.value(Field::City), "Lyon");
    }

    #[test]
    fn l_erreur_est_rattachee_a_sa_carte() {
        let current = Settings::default();
        let mut f = SettingsForm::new(&current);
        f.update(SettingsMessage::Changed(Field::StartNumber, "0".into()));
        assert!(f.save(Section::Invoicing, &current).is_none());
        assert!(matches!(&f.error, Some((Section::Invoicing, _))));
        assert!(f.dirty.contains(&Section::Invoicing), "toujours à enregistrer");
    }
}

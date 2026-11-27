//! La page « Paramètres » : praticien, cabinet, facturation.

use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use iced::widget::{button, column, container, row, scrollable, space, text, text_input};
use iced::{Alignment, Element, Length};

use super::style;
use crate::db::BackupInfo;
use crate::model::{Amount, Settings};
use crate::theme::{BOLD, Colors, SEMIBOLD};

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
    DefaultAmount,
    DefaultLabel,
    Footer,
    StartNumber,
    BackupDir,
    BackupKeep,
}

#[derive(Debug, Clone)]
pub enum SettingsMessage {
    Changed(Field, String),
    Save,
    // Actions de sauvegarde (traitées par l'application, pas par le formulaire).
    BackupNow,
    ExportBackup,
    PickRestore,
    ConfirmRestore,
    AbortRestore,
    PickBackupDir,
    OpenBackupDir,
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
    settings: Settings,
    default_amount: String,
    start_number: String,
    backup_keep: String,
    pub error: Option<String>,
    pub saved: bool,
}

impl SettingsForm {
    pub fn new(settings: &Settings) -> Self {
        Self {
            default_amount: settings.default_amount.to_input(),
            start_number: settings.invoice_start_number.to_string(),
            backup_keep: settings.backup_keep.to_string(),
            settings: settings.clone(),
            error: None,
            saved: false,
        }
    }

    fn field_mut(&mut self, field: Field) -> &mut String {
        let s = &mut self.settings;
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
            Field::DefaultAmount => &mut self.default_amount,
            Field::DefaultLabel => &mut s.default_label,
            Field::Footer => &mut s.invoice_footer,
            Field::StartNumber => &mut self.start_number,
            Field::BackupDir => &mut s.backup_dir,
            Field::BackupKeep => &mut self.backup_keep,
        }
    }

    pub fn update(&mut self, message: SettingsMessage) {
        if let SettingsMessage::Changed(field, value) = message {
            *self.field_mut(field) = value;
            self.saved = false;
        }
    }

    pub fn validate(&self) -> Result<Settings, String> {
        let mut s = self.settings.clone();
        s.default_amount = Amount::parse(&self.default_amount)
            .filter(|a| a.cents() > 0)
            .ok_or("Tarif par défaut invalide (exemple : 60 ou 55,50).")?;
        s.invoice_start_number = self
            .start_number
            .trim()
            .parse()
            .ok()
            .filter(|n: &i64| *n >= 1)
            .ok_or("Le numéro de reprise doit être un entier supérieur ou égal à 1.")?;
        s.backup_keep = self
            .backup_keep
            .trim()
            .parse()
            .ok()
            .filter(|n: &i64| *n >= 1)
            .ok_or("Le nombre de sauvegardes à conserver doit être d'au moins 1.")?;
        s.backup_dir = s.backup_dir.trim().to_string();
        Ok(s)
    }
}

pub fn view<'a>(
    c: &'static Colors,
    form: &'a SettingsForm,
    backups: BackupStatus<'a>,
) -> Element<'a, SettingsMessage> {
    let input = |field: Field, label: &'a str, placeholder: &'a str| -> Element<'a, SettingsMessage> {
        let value = match field {
            Field::DefaultAmount => form.default_amount.as_str(),
            Field::StartNumber => form.start_number.as_str(),
            Field::BackupKeep => form.backup_keep.as_str(),
            // `field_mut` demande `&mut self` : ici on lit via une copie
            // immuable de la même logique.
            _ => value_of(&form.settings, field),
        };
        column![
            text(label).size(13).font(SEMIBOLD).color(c.text),
            text_input(placeholder, value)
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
        "Facturation",
        column![
            row![
                input(Field::DefaultAmount, "Tarif par défaut (€)", "60"),
                input(Field::DefaultLabel, "Désignation de l'acte", "Consultation d'ostéopathie"),
            ]
            .spacing(16),
            input(Field::Footer, "Mentions en bas de facture", ""),
            input(Field::StartNumber, "Premier numéro de facture de l'année", "1"),
            text("Si vous arrivez d'un autre logiciel en cours d'année, indiquez ici le numéro qui suit votre dernière facture. Il ne s'applique que tant qu'aucune facture n'a été émise cette année.")
                .size(12)
                .color(c.muted),
        ]
        .spacing(16),
    );

    let backup_card = backup_card(c, &backups, input(Field::BackupDir, "Dossier des sauvegardes automatiques", "Dossier par défaut"), input(Field::BackupKeep, "Nombre à conserver", "30"));

    let mut status = row![].spacing(12).align_y(Alignment::Center);
    if let Some(error) = &form.error {
        status = status.push(text(error.as_str()).color(c.danger));
    } else if form.saved {
        status = status.push(text("✓ Paramètres enregistrés").color(c.accent_text));
    }

    let footer = container(
        row![
            status,
            space::horizontal(),
            button(text("Enregistrer").font(SEMIBOLD))
                .padding([10, 18])
                .style(style::primary_button(c))
                .on_press(SettingsMessage::Save),
        ]
        .align_y(Alignment::Center),
    )
    .padding([14, 32])
    .width(Length::Fill)
    .style(style::filled(c.surface));

    column![
        scrollable(
            container(
                column![
                    text("Paramètres").size(22).font(BOLD).color(c.text),
                    text("Ces informations figurent sur vos factures. Les champs * sont obligatoires pour facturer.")
                        .color(c.muted),
                    practitioner,
                    office,
                    invoicing,
                    backup_card,
                ]
                .spacing(20)
                .max_width(900),
            )
            .padding([24, 32]),
        )
        .height(Length::Fill),
        super::hline(c),
        footer,
    ]
    .into()
}

fn value_of(s: &Settings, field: Field) -> &str {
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
        Field::DefaultLabel => &s.default_label,
        Field::Footer => &s.invoice_footer,
        Field::BackupDir => &s.backup_dir,
        // Gérés à part (ce sont des textes du formulaire, pas des Settings).
        Field::DefaultAmount | Field::StartNumber | Field::BackupKeep => "",
    }
}

fn backup_card<'a>(
    c: &'static Colors,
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
        row![
            container(dir_input).width(Length::FillPortion(3)),
            container(keep_input).width(Length::FillPortion(1)),
        ]
        .spacing(16)
        .align_y(Alignment::End),
        row![
            button_("Choisir le dossier…", SettingsMessage::PickBackupDir),
            button_("Ouvrir le dossier", SettingsMessage::OpenBackupDir),
            space::horizontal(),
            button_("Sauvegarder maintenant", SettingsMessage::BackupNow),
            button_("Exporter…", SettingsMessage::ExportBackup),
            button_("Restaurer…", SettingsMessage::PickRestore),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        text("Une sauvegarde est faite à l'ouverture si la dernière a plus de 20 h, et à la fermeture si des données ont changé. Pour vous protéger d'une panne de disque, choisissez un dossier sur une clé USB ou un dossier synchronisé.")
            .size(12)
            .color(c.muted),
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

    card(c, "Sauvegardes", content)
}

fn card<'a>(
    c: &'static Colors,
    title: &'a str,
    content: impl Into<Element<'a, SettingsMessage>>,
) -> Element<'a, SettingsMessage> {
    container(column![text(title).size(16).font(BOLD).color(c.text), content.into()].spacing(16))
        .padding([18, 22])
        .width(Length::Fill)
        .style(style::card(c))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn montant_et_numero_valides() {
        let mut f = SettingsForm::new(&Settings::default());
        f.update(SettingsMessage::Changed(Field::DefaultAmount, "55,5".into()));
        f.update(SettingsMessage::Changed(Field::StartNumber, "143".into()));
        let s = f.validate().unwrap();
        assert_eq!(s.default_amount, Amount(5550));
        assert_eq!(s.invoice_start_number, 143);
    }

    #[test]
    fn valeurs_invalides_refusees() {
        let mut f = SettingsForm::new(&Settings::default());
        f.update(SettingsMessage::Changed(Field::DefaultAmount, "0".into()));
        assert!(f.validate().is_err());
        let mut f = SettingsForm::new(&Settings::default());
        f.update(SettingsMessage::Changed(Field::StartNumber, "0".into()));
        assert!(f.validate().is_err());
    }
}

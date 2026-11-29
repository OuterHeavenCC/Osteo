//! La page « Paramètres » : ce qui est commun à tous les praticiens.
//! Les cabinets, la liste des praticiens et les sauvegardes. Les réglages
//! personnels sont dans « Mon profil » (menu sous le nom du praticien).

use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use iced::widget::{
    Column, button, checkbox, column, container, row, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Length};

use super::admin::AdminMessage;
use super::{avatar, style};
use crate::auth;
use crate::db::BackupInfo;
use crate::model::{Cabinet, Practitioner, Settings};
use crate::theme::{BOLD, Colors, SEMIBOLD};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CabinetField {
    Name,
    Street,
    Complement,
    Zipcode,
    City,
    Phone,
    Email,
    /// Le SIRET du praticien connecté pour ce cabinet.
    Siret,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewPractitionerField {
    FirstName,
    FamilyName,
    Password,
    Confirm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupField {
    Dir,
    Keep,
}

#[derive(Debug, Clone)]
pub enum SettingsMessage {
    // Cabinets.
    EditCabinet(i64),
    NewCabinet,
    CabinetChanged(CabinetField, String),
    SaveCabinet,
    CloseCabinet,
    // Praticiens.
    NewPractitionerChanged(NewPractitionerField, String),
    /// Case « Administrateur » du formulaire d'ajout.
    NewPractitionerAdmin(bool),
    AddPractitioner,
    // Administration (statut, retrait, suppression de cabinet) : traitée par
    // l'application.
    Admin(AdminMessage),
    // Réglages des sauvegardes.
    BackupChanged(BackupField, String),
    SaveBackupSettings,
    // Actions de sauvegarde (traitées par l'application).
    BackupNow,
    ExportBackup,
    PickRestore,
    ConfirmRestore,
    AbortRestore,
    PickBackupDir,
    OpenBackupDir,
    // Import d'une base d'un autre logiciel (traité par l'application).
    StartImport,
}

impl SettingsMessage {
    /// Ce message est-il réservé aux administrateurs ? Pas de `_` : chaque
    /// nouvelle variante oblige à trancher. Ouvert à tous : consulter la
    /// fiche d'un cabinet et y enregistrer son propre SIRET.
    pub fn requires_admin(&self) -> bool {
        match self {
            SettingsMessage::EditCabinet(_)
            | SettingsMessage::CabinetChanged(CabinetField::Siret, _)
            | SettingsMessage::SaveCabinet
            | SettingsMessage::CloseCabinet => false,
            SettingsMessage::NewCabinet
            | SettingsMessage::CabinetChanged(_, _)
            | SettingsMessage::NewPractitionerChanged(_, _)
            | SettingsMessage::NewPractitionerAdmin(_)
            | SettingsMessage::AddPractitioner
            | SettingsMessage::Admin(_)
            | SettingsMessage::BackupChanged(_, _)
            | SettingsMessage::SaveBackupSettings
            | SettingsMessage::BackupNow
            | SettingsMessage::ExportBackup
            | SettingsMessage::PickRestore
            | SettingsMessage::ConfirmRestore
            | SettingsMessage::AbortRestore
            | SettingsMessage::PickBackupDir
            | SettingsMessage::OpenBackupDir
            | SettingsMessage::StartImport => true,
        }
    }
}

/// Le cabinet en cours de modification (ou de création si `id` est `None`).
pub struct CabinetEditor {
    pub draft: Cabinet,
    pub siret: String,
    pub dirty: bool,
    pub error: Option<String>,
}

impl CabinetEditor {
    pub fn new(cabinet: Cabinet, siret: String) -> Self {
        Self {
            draft: cabinet,
            siret,
            dirty: false,
            error: None,
        }
    }

    fn field_mut(&mut self, field: CabinetField) -> &mut String {
        let c = &mut self.draft;
        match field {
            CabinetField::Name => &mut c.name,
            CabinetField::Street => &mut c.address_street,
            CabinetField::Complement => &mut c.address_complement,
            CabinetField::Zipcode => &mut c.address_zipcode,
            CabinetField::City => &mut c.address_city,
            CabinetField::Phone => &mut c.phone,
            CabinetField::Email => &mut c.email,
            CabinetField::Siret => &mut self.siret,
        }
    }

    fn value(&self, field: CabinetField) -> &str {
        let c = &self.draft;
        match field {
            CabinetField::Name => &c.name,
            CabinetField::Street => &c.address_street,
            CabinetField::Complement => &c.address_complement,
            CabinetField::Zipcode => &c.address_zipcode,
            CabinetField::City => &c.address_city,
            CabinetField::Phone => &c.phone,
            CabinetField::Email => &c.email,
            CabinetField::Siret => &self.siret,
        }
    }

    /// Le cabinet nettoyé, prêt à enregistrer, et le SIRET.
    pub fn validate(&self) -> Result<(Cabinet, String), String> {
        let trim = |s: &str| s.trim().to_string();
        let c = &self.draft;
        let cabinet = Cabinet {
            id: c.id,
            name: trim(&c.name),
            address_street: trim(&c.address_street),
            address_complement: trim(&c.address_complement),
            address_zipcode: trim(&c.address_zipcode),
            address_city: trim(&c.address_city),
            phone: trim(&c.phone),
            email: trim(&c.email),
            deleted_at: c.deleted_at,
        };
        if cabinet.name.is_empty() && cabinet.address_city.is_empty() {
            return Err("Donnez au moins un nom ou une ville au cabinet.".into());
        }
        Ok((cabinet, trim(&self.siret)))
    }
}

/// Ajout d'un praticien (un collègue, un remplaçant…).
#[derive(Debug, Clone, Default)]
pub struct NewPractitionerForm {
    first_name: String,
    family_name: String,
    password: String,
    confirm: String,
    /// Case « Administrateur » (décochée par défaut).
    admin: bool,
    pub error: Option<String>,
    /// Nom du dernier praticien ajouté, pour le confirmer à l'écran.
    pub added: Option<String>,
}

impl NewPractitionerForm {
    pub fn validate(&self) -> Result<(Practitioner, String), String> {
        if self.family_name.trim().is_empty() {
            return Err("Le nom est obligatoire.".into());
        }
        auth::validate_new(&self.password, &self.confirm)?;
        let mut practitioner = Practitioner::new(&self.first_name, &self.family_name);
        practitioner.is_admin = self.admin;
        Ok((practitioner, self.password.clone()))
    }
}

/// L'état de la page : éditeurs et réglages des sauvegardes.
pub struct SettingsForm {
    pub cabinet: Option<CabinetEditor>,
    pub new_practitioner: NewPractitionerForm,
    backup_dir: String,
    backup_keep: String,
    backups_dirty: bool,
    backups_error: Option<String>,
}

impl SettingsForm {
    pub fn new(settings: &Settings) -> Self {
        Self {
            cabinet: None,
            new_practitioner: NewPractitionerForm::default(),
            backup_dir: settings.backup_dir.clone(),
            backup_keep: settings.backup_keep.to_string(),
            backups_dirty: false,
            backups_error: None,
        }
    }

    /// Des modifications attendent-elles d'être enregistrées ?
    pub fn has_unsaved_changes(&self) -> bool {
        self.backups_dirty || self.cabinet.as_ref().is_some_and(|e| e.dirty)
    }

    pub fn update(&mut self, message: SettingsMessage) {
        match message {
            SettingsMessage::CabinetChanged(field, value) => {
                if let Some(editor) = &mut self.cabinet {
                    *editor.field_mut(field) = value;
                    editor.dirty = true;
                }
            }
            SettingsMessage::CloseCabinet => self.cabinet = None,
            SettingsMessage::NewPractitionerChanged(field, value) => {
                let f = &mut self.new_practitioner;
                let target = match field {
                    NewPractitionerField::FirstName => &mut f.first_name,
                    NewPractitionerField::FamilyName => &mut f.family_name,
                    NewPractitionerField::Password => &mut f.password,
                    NewPractitionerField::Confirm => &mut f.confirm,
                };
                *target = value;
                f.added = None;
            }
            SettingsMessage::NewPractitionerAdmin(admin) => {
                self.new_practitioner.admin = admin;
                self.new_practitioner.added = None;
            }
            SettingsMessage::BackupChanged(field, value) => {
                match field {
                    BackupField::Dir => self.backup_dir = value,
                    BackupField::Keep => self.backup_keep = value,
                }
                self.backups_dirty = true;
            }
            _ => {}
        }
    }

    /// Les paramètres globaux avec les réglages de sauvegarde saisis.
    pub fn save_backups(&mut self, current: &Settings) -> Option<Settings> {
        let keep = self
            .backup_keep
            .trim()
            .parse()
            .ok()
            .filter(|n: &i64| *n >= 1);
        match keep {
            Some(keep) => Some(Settings {
                backup_dir: self.backup_dir.trim().to_string(),
                backup_keep: keep,
                ..current.clone()
            }),
            None => {
                self.backups_error =
                    Some("Le nombre de sauvegardes à conserver doit être d'au moins 1.".into());
                None
            }
        }
    }

    pub fn mark_backups_saved(&mut self) {
        self.backups_dirty = false;
        self.backups_error = None;
    }

    /// Le dossier choisi dans la boîte de dialogue.
    pub fn set_backup_dir(&mut self, dir: String) {
        self.backup_dir = dir;
        self.backups_dirty = true;
    }
}

/// L'état des sauvegardes, affiché dans la carte du même nom.
pub struct BackupStatus<'a> {
    pub dir: PathBuf,
    pub last: Option<NaiveDateTime>,
    pub count: usize,
    pub pending_restore: Option<(&'a Path, &'a BackupInfo)>,
}

/// Les données affichées par la page.
pub struct SettingsData<'a> {
    pub cabinets: &'a [Cabinet],
    pub current_cabinet: Option<i64>,
    pub practitioners: &'a [Practitioner],
    pub backups: BackupStatus<'a>,
    /// Le praticien connecté (pour « Vous » et pour ne pas se retirer soi-même).
    pub me: Option<i64>,
    /// Le praticien connecté est-il administrateur ? Sinon, la page se
    /// réduit à la consultation des cabinets et à son SIRET.
    pub is_admin: bool,
}

// ───────────────────────────── Affichage ─────────────────────────────

pub fn view<'a>(
    c: &'static Colors,
    form: &'a SettingsForm,
    data: SettingsData<'a>,
) -> Element<'a, SettingsMessage> {
    scrollable(
        container(
            column![
                text("Paramètres").size(22).font(BOLD).color(c.text),
                text("Réglages communs à tous les praticiens. Vos réglages personnels (tarifs, tampon, mot de passe…) sont dans « Mon profil », en cliquant sur votre nom en bas à gauche.")
                    .color(c.muted),
                restricted_banner(c, &data),
                cabinets_card(c, form, &data),
                reserved_cards(c, form, &data),
            ]
            .spacing(20)
            .max_width(super::layout::FORM_MAX),
        )
        .padding([24, 32]),
    )
    .height(Length::Fill)
    .into()
}

/// Les cartes de l'administrateur seulement : praticiens, sauvegardes, import.
fn reserved_cards<'a>(
    c: &'static Colors,
    form: &'a SettingsForm,
    data: &SettingsData<'a>,
) -> Element<'a, SettingsMessage> {
    if !data.is_admin {
        return space().into();
    }
    column![
        practitioners_card(c, form, data.practitioners, data.me),
        backups_card(c, form, &data.backups),
        import_card(c),
    ]
    .spacing(20)
    .into()
}

/// Pour un non-administrateur : qui administre, et ce qui lui reste ouvert.
fn restricted_banner<'a>(
    c: &'static Colors,
    data: &SettingsData<'a>,
) -> Element<'a, SettingsMessage> {
    if data.is_admin {
        return space().into();
    }
    let admins: Vec<String> = data
        .practitioners
        .iter()
        .filter(|p| p.is_admin && p.is_active())
        .map(|p| p.full_name())
        .collect();
    container(
        text(format!(
            "Les réglages du cabinet sont réservés à l'administrateur ({}). Vous pouvez \
             consulter les cabinets et y enregistrer votre SIRET.",
            admins.join(", ")
        ))
        .size(13)
        .color(c.text),
    )
    .padding([10, 14])
    .width(Length::Fill)
    .style(style::filled(c.surface_alt))
    .into()
}

fn cabinets_card<'a>(
    c: &'static Colors,
    form: &'a SettingsForm,
    data: &SettingsData<'a>,
) -> Element<'a, SettingsMessage> {
    let list = Column::with_children(data.cabinets.iter().filter(|c| c.is_active()).filter_map(
        |cabinet| {
            let id = cabinet.id?;
            let editing = form
                .cabinet
                .as_ref()
                .is_some_and(|e| e.draft.id == Some(id));
            let mut label = column![text(cabinet.display_name()).font(SEMIBOLD).color(c.text)];
            let address = format!(
                "{} {} {}",
                cabinet.address_street, cabinet.address_zipcode, cabinet.address_city
            );
            if !address.trim().is_empty() {
                label = label.push(text(address.trim().to_string()).size(12).color(c.muted));
            }
            let mut line = row![label.width(Length::Fill)]
                .spacing(10)
                .align_y(Alignment::Center);
            if data.current_cabinet == Some(id) {
                line = line.push(
                    container(
                        text("Cabinet actuel")
                            .size(12)
                            .font(SEMIBOLD)
                            .color(c.accent_text),
                    )
                    .padding([3, 8])
                    .style(style::tag(c, c.accent_soft)),
                );
            }
            Some(
                button(line)
                    .width(Length::Fill)
                    .padding([10, 12])
                    .style(style::list_item(c, editing))
                    .on_press(SettingsMessage::EditCabinet(id))
                    .into(),
            )
        },
    ))
    .spacing(4);

    let mut content = column![
        text("Cliquez sur un cabinet pour le modifier. Pour travailler dans un autre cabinet, utilisez le menu sous votre nom.")
            .size(12)
            .color(c.muted),
        list,
    ]
    .spacing(12);

    match &form.cabinet {
        Some(editor) => {
            // On ne supprime pas le cabinet où l'on travaille.
            let deletable = data.is_admin
                && editor.draft.id.is_some()
                && editor.draft.id != data.current_cabinet;
            content = content.push(cabinet_editor(c, editor, data.is_admin, deletable))
        }
        None if data.is_admin => {
            content = content.push(
                button(text("+ Ajouter un cabinet").font(SEMIBOLD))
                    .padding([8, 14])
                    .style(style::secondary_button(c))
                    .on_press(SettingsMessage::NewCabinet),
            )
        }
        None => {}
    }

    // Les cabinets supprimés, que l'administrateur peut rétablir.
    let deleted: Vec<&Cabinet> = data.cabinets.iter().filter(|c| !c.is_active()).collect();
    if data.is_admin && !deleted.is_empty() {
        let rows = Column::with_children(deleted.into_iter().filter_map(|cabinet| {
            let id = cabinet.id?;
            let since = cabinet
                .deleted_at
                .map(|d| format!(" · supprimé le {}", d.format("%d/%m/%Y")))
                .unwrap_or_default();
            Some(
                row![
                    text(format!("{}{since}", cabinet.display_name()))
                        .color(c.muted)
                        .width(Length::Fill),
                    button(text("Rétablir").size(13))
                        .padding([5, 10])
                        .style(style::secondary_button(c))
                        .on_press(SettingsMessage::Admin(AdminMessage::RestoreCabinet(id))),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .into(),
            )
        }))
        .spacing(6);
        content = content.push(super::hline(c)).push(
            column![
                text("Cabinets supprimés").font(SEMIBOLD).color(c.text),
                text("Ils ne sont plus proposés ; leurs consultations et factures les gardent.")
                    .size(12)
                    .color(c.muted),
                rows,
            ]
            .spacing(8),
        );
    }

    card(c, "Cabinets", content)
}

/// « Supprimer… » dans la fiche d'un cabinet, si c'est permis.
fn delete_button<'a>(
    c: &'static Colors,
    editor: &CabinetEditor,
    deletable: bool,
) -> Element<'a, SettingsMessage> {
    match editor.draft.id.filter(|_| deletable) {
        Some(id) => button(text("Supprimer…").font(SEMIBOLD))
            .padding([8, 14])
            .style(style::alert_button(c, false))
            .on_press(SettingsMessage::Admin(AdminMessage::AskDeleteCabinet(id)))
            .into(),
        None => space().width(0).into(),
    }
}

/// La fiche d'un cabinet. Un non-administrateur (`is_admin` faux) ne peut y
/// modifier que son SIRET ; `deletable` affiche « Supprimer… ».
fn cabinet_editor<'a>(
    c: &'static Colors,
    editor: &'a CabinetEditor,
    is_admin: bool,
    deletable: bool,
) -> Element<'a, SettingsMessage> {
    let input = |field: CabinetField,
                 label: &'a str,
                 placeholder: &'a str|
     -> Element<'a, SettingsMessage> {
        let editable = is_admin || field == CabinetField::Siret;
        column![
            text(label).size(13).font(SEMIBOLD).color(c.text),
            text_input(placeholder, editor.value(field))
                .on_input_maybe(
                    editable.then_some(move |v| SettingsMessage::CabinetChanged(field, v))
                )
                .padding([10, 12])
                .style(style::input(c)),
        ]
        .spacing(6)
        .width(Length::Fill)
        .into()
    };
    let title = if editor.draft.id.is_some() {
        "Modifier le cabinet"
    } else {
        "Nouveau cabinet"
    };

    let status: Element<'a, SettingsMessage> = match (&editor.error, editor.dirty) {
        (Some(error), _) => text(error.as_str()).size(13).color(c.danger).into(),
        (None, true) => text("Modifications non enregistrées")
            .size(13)
            .color(c.muted)
            .into(),
        (None, false) => space().into(),
    };

    container(
        column![
            text(title).font(BOLD).color(c.text),
            input(CabinetField::Name, "Nom du cabinet", "Cabinet Bellecour"),
            input(CabinetField::Street, "Adresse *", "N° et rue"),
            input(CabinetField::Complement, "Complément d'adresse", ""),
            row![
                input(CabinetField::Zipcode, "Code postal", ""),
                input(CabinetField::City, "Ville *", "")
            ]
            .spacing(16),
            row![
                input(CabinetField::Phone, "Téléphone", ""),
                input(CabinetField::Email, "E-mail", "")
            ]
            .spacing(16),
            input(
                CabinetField::Siret,
                "Votre SIRET pour ce cabinet *",
                "Chaque lieu d'exercice a son SIRET"
            ),
            text("Les champs * sont obligatoires pour facturer depuis ce cabinet.")
                .size(12)
                .color(c.muted),
            row![
                container(status).width(Length::Fill),
                delete_button(c, editor, deletable),
            ]
            .push(
                button(text("Fermer").font(SEMIBOLD))
                    .padding([8, 14])
                    .style(style::secondary_button(c))
                    .on_press(SettingsMessage::CloseCabinet),
            )
            .push(
                button(text("Enregistrer").font(SEMIBOLD))
                    .padding([8, 16])
                    .style(style::primary_button(c))
                    .on_press_maybe(editor.dirty.then_some(SettingsMessage::SaveCabinet)),
            )
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(14),
    )
    .padding([16, 18])
    .width(Length::Fill)
    .style(style::filled(c.surface_alt))
    .into()
}

fn practitioners_card<'a>(
    c: &'static Colors,
    form: &'a SettingsForm,
    practitioners: &'a [Practitioner],
    me: Option<i64>,
) -> Element<'a, SettingsMessage> {
    // Les actifs d'abord, puis les retirés.
    let ordered = practitioners
        .iter()
        .filter(|p| p.is_active())
        .chain(practitioners.iter().filter(|p| !p.is_active()));
    let list = Column::with_children(ordered.filter_map(|p| {
        let id = p.id?;
        let admin = |message| SettingsMessage::Admin(message);
        let mut line = row![avatar(c, p.initials(), 32.0)]
            .spacing(12)
            .align_y(Alignment::Center);
        let mut name =
            row![text(p.full_name()).color(if p.is_active() { c.text } else { c.muted })]
                .spacing(8)
                .align_y(Alignment::Center);
        if Some(id) == me {
            name = name.push(text("Vous").size(12).color(c.muted));
        }
        if p.is_admin {
            name = name.push(
                container(
                    text("Administrateur")
                        .size(12)
                        .font(SEMIBOLD)
                        .color(c.accent_text),
                )
                .padding([3, 8])
                .style(style::tag(c, c.accent_soft)),
            );
        }
        line = line.push(name.width(Length::Fill));
        match p.retired_at {
            None => {
                line = line.push(
                    checkbox(p.is_admin)
                        .label("Administrateur")
                        .on_toggle(move |on| admin(AdminMessage::ToggleAdmin(id, on)))
                        .size(16)
                        .text_size(13),
                );
                if Some(id) != me {
                    line = line.push(
                        button(text("Retirer…").size(13))
                            .padding([5, 10])
                            .style(style::alert_button(c, false))
                            .on_press(admin(AdminMessage::AskRetire(id))),
                    );
                }
            }
            Some(at) => {
                line = line
                    .push(
                        text(format!("Accès retiré le {}", at.format("%d/%m/%Y")))
                            .size(12)
                            .color(c.muted),
                    )
                    .push(
                        button(text("Réintégrer").size(13))
                            .padding([5, 10])
                            .style(style::secondary_button(c))
                            .on_press(admin(AdminMessage::Reinstate(id))),
                    );
            }
        }
        Some(line.into())
    }))
    .spacing(8);

    let f = &form.new_practitioner;
    let input = |field: NewPractitionerField,
                 label: &'a str,
                 value: &'a str,
                 secure: bool|
     -> Element<'a, SettingsMessage> {
        column![
            text(label).size(13).font(SEMIBOLD).color(c.text),
            text_input("", value)
                .secure(secure)
                .on_input(move |v| SettingsMessage::NewPractitionerChanged(field, v))
                .padding([10, 12])
                .style(style::input(c)),
        ]
        .spacing(6)
        .width(Length::Fill)
        .into()
    };

    let status: Element<'a, SettingsMessage> = match (&f.error, &f.added) {
        (Some(error), _) => text(error.as_str()).size(13).color(c.danger).into(),
        (None, Some(name)) => text(format!(
            "✓ {name} peut maintenant se connecter et compléter son profil."
        ))
        .size(13)
        .color(c.accent_text)
        .into(),
        (None, None) => space().into(),
    };

    card(
        c,
        "Praticiens",
        column![
            list,
            super::hline(c),
            text("Ajouter un praticien").font(BOLD).color(c.text),
            row![
                input(NewPractitionerField::FirstName, "Prénom", &f.first_name, false),
                input(NewPractitionerField::FamilyName, "Nom *", &f.family_name, false),
            ]
            .spacing(16),
            row![
                input(NewPractitionerField::Password, "Mot de passe provisoire *", &f.password, true),
                input(NewPractitionerField::Confirm, "Confirmation *", &f.confirm, true),
            ]
            .spacing(16),
            checkbox(f.admin)
                .label("Administrateur (réglages du cabinet, praticiens, sauvegardes)")
                .on_toggle(SettingsMessage::NewPractitionerAdmin)
                .size(16)
                .text_size(13),
            text("Les dossiers patients sont communs à tous les praticiens ; les factures et tarifs restent propres à chacun.")
                .size(12)
                .color(c.muted),
            row![
                container(status).width(Length::Fill),
                button(text("Ajouter").font(SEMIBOLD))
                    .padding([8, 16])
                    .style(style::primary_button(c))
                    .on_press(SettingsMessage::AddPractitioner),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(14),
    )
}

fn backups_card<'a>(
    c: &'static Colors,
    form: &'a SettingsForm,
    status: &BackupStatus<'a>,
) -> Element<'a, SettingsMessage> {
    let button_ = |label: &'a str, message: SettingsMessage| {
        button(text(label).font(SEMIBOLD))
            .padding([8, 14])
            .style(style::secondary_button(c))
            .on_press(message)
    };
    let input = |field: BackupField, label: &'a str, placeholder: &'a str, value: &'a str| {
        column![
            text(label).size(13).font(SEMIBOLD).color(c.text),
            text_input(placeholder, value)
                .on_input(move |v| SettingsMessage::BackupChanged(field, v))
                .padding([10, 12])
                .style(style::input(c)),
        ]
        .spacing(6)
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
        text(format!("Dossier : {}", status.dir.display()))
            .size(12)
            .color(c.muted),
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
                    text("Toutes les données actuelles seront remplacées (une copie de sécurité est faite juste avant). Vous serez ensuite invité à vous reconnecter.")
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

    let save_status: Element<'a, SettingsMessage> = match (&form.backups_error, form.backups_dirty)
    {
        (Some(error), _) => text(error.as_str()).size(13).color(c.danger).into(),
        (None, true) => text("Modifications non enregistrées")
            .size(13)
            .color(c.muted)
            .into(),
        (None, false) => space().into(),
    };

    let content = content
        .push(super::hline(c))
        .push(
            row![
                container(input(BackupField::Dir, "Dossier des sauvegardes automatiques", "Dossier par défaut", &form.backup_dir))
                    .width(Length::FillPortion(3)),
                container(input(BackupField::Keep, "Nombre à conserver", "30", &form.backup_keep)).width(Length::FillPortion(1)),
            ]
            .spacing(16)
            .align_y(Alignment::End),
        )
        .push(row![button_("Choisir le dossier…", SettingsMessage::PickBackupDir)])
        .push(
            text("Une sauvegarde est faite à l'ouverture si la dernière a plus de 20 h, et à la fermeture si des données ont changé. Pour vous protéger d'une panne de disque, choisissez un dossier sur une clé USB ou un dossier synchronisé.")
                .size(12)
                .color(c.muted),
        )
        .push(
            row![
                container(save_status).width(Length::Fill),
                button(text("Enregistrer").font(SEMIBOLD))
                    .padding([8, 16])
                    .style(style::primary_button(c))
                    .on_press_maybe(form.backups_dirty.then_some(SettingsMessage::SaveBackupSettings)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );

    card(c, "Sauvegardes", content)
}

fn import_card<'a>(c: &'static Colors) -> Element<'a, SettingsMessage> {
    let content = column![
        text("Vous changez de logiciel ? Reprenez vos patients, consultations, factures et documents. Pour l'instant : LibreOsteo.")
            .color(c.text),
        text("Possible uniquement tant qu'Osteo ne contient ni patient ni facture.")
            .size(12)
            .color(c.muted),
        row![
            button(text("Importer une base de données…").font(SEMIBOLD))
                .padding([8, 14])
                .style(style::secondary_button(c))
                .on_press(SettingsMessage::StartImport),
        ],
    ]
    .spacing(10);
    card(
        c,
        "Importer une base de données depuis un autre logiciel",
        content,
    )
}

fn card<'a>(
    c: &'static Colors,
    title: &'a str,
    content: impl Into<Element<'a, SettingsMessage>>,
) -> Element<'a, SettingsMessage> {
    container(
        column![
            text(title).size(16).font(BOLD).color(c.text),
            content.into()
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

    #[test]
    fn cabinet_sans_nom_ni_ville_refuse() {
        let mut e = CabinetEditor::new(Cabinet::default(), String::new());
        assert!(e.validate().is_err());
        *e.field_mut(CabinetField::City) = " Lyon ".into();
        *e.field_mut(CabinetField::Siret) = " 123 ".into();
        let (cabinet, siret) = e.validate().unwrap();
        assert_eq!(cabinet.address_city, "Lyon");
        assert_eq!(siret, "123");
    }

    #[test]
    fn reglages_de_sauvegarde() {
        let mut f = SettingsForm::new(&Settings::default());
        f.update(SettingsMessage::BackupChanged(
            BackupField::Keep,
            "0".into(),
        ));
        assert!(f.save_backups(&Settings::default()).is_none());
        f.update(SettingsMessage::BackupChanged(
            BackupField::Keep,
            "12".into(),
        ));
        assert_eq!(
            f.save_backups(&Settings::default()).unwrap().backup_keep,
            12
        );
    }
}

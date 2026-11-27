//! Le « cerveau » de l'application, selon l'architecture Elm utilisée par Iced :
//!
//!   État (`Osteo`) ──view──▶ Interface ──clic/saisie──▶ `Message`
//!        ▲                                                  │
//!        └──────────────────────update──────────────────────┘
//!
//! L'interface ne modifie jamais l'état directement : elle émet des
//! `Message`, et seule `update` a le droit de changer l'état.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use chrono::{Local, NaiveDate, NaiveDateTime};
use iced::widget::{button, column, container, row, space, text};
use iced::{Alignment, Element, Length, Subscription, Task, Theme};

use crate::backup;
use crate::db::{self, BackupInfo, Db, NewInvoice};
use crate::model::consultation::Kind;
use crate::model::invoice::{PatientSnapshot, Snapshot};
use crate::model::{Consultation, Invoice, Patient, Settings};
use crate::pdf;
use crate::theme::ThemeName;
use crate::ui;
use crate::ui::billing::{Billing, BillingMessage, InvoiceDraft};
use crate::ui::consultation_editor::{ConsultationEditor, EditorMessage};
use crate::ui::invoices_view::Filter;
use crate::ui::settings_view::{BackupStatus, Field as SettingsField, Section, SettingsForm, SettingsMessage};
use crate::ui::history_form::{HistoryForm, HistoryMessage};
use crate::ui::patient_form::{FormMessage, PatientForm};
use crate::ui::patient_view::{Dossier, Tab};

/// Délai entre deux enregistrements automatiques d'une consultation.
const AUTOSAVE_EVERY: Duration = Duration::from_secs(2);

/// Les grandes sections accessibles depuis le menu latéral.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    Patients,
    Invoices,
    Templates,
    Settings,
}

impl Page {
    /// Toutes les pages, dans l'ordre du menu.
    pub const ALL: [Page; 5] = [
        Page::Dashboard,
        Page::Patients,
        Page::Invoices,
        Page::Templates,
        Page::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Page::Dashboard => "Tableau de bord",
            Page::Patients => "Patients",
            Page::Invoices => "Factures",
            Page::Templates => "Modèles de consultation",
            Page::Settings => "Paramètres",
        }
    }
}

/// Tout ce qui peut « arriver » dans l'application.
#[derive(Debug, Clone)]
pub enum Message {
    Navigate(Page),
    SearchChanged(String),
    PatientSelected(i64),
    TabSelected(Tab),
    NewPatient,
    EditPatient,
    /// Messages internes au formulaire patient.
    Form(FormMessage),
    EditHistory,
    History(HistoryMessage),
    NewConsultation,
    ConsultationSelected(i64),
    Editor(EditorMessage),
    /// Tic de la minuterie d'enregistrement automatique.
    Autosave,
    /// Panneau de facturation sous la consultation.
    Billing(BillingMessage),
    /// Page « Paramètres ».
    Settings(SettingsMessage),
    // Page « Factures ».
    InvoiceFilter(Filter),
    OpenInvoicePdf(i64),
    MarkInvoicePaid(i64),
    AskCancelInvoice(i64),
    ConfirmCancelInvoice(i64),
    AbortCancelInvoice,
    // Résultats des boîtes de dialogue de fichiers (asynchrones).
    ExportTo(Option<PathBuf>),
    RestoreChosen(Option<PathBuf>),
    BackupDirChosen(Option<PathBuf>),
    LoadDemo,
    DismissError,
    /// L'utilisateur ferme la fenêtre.
    CloseRequested,
}

/// Les dossiers où l'application écrit des fichiers.
pub struct Dirs {
    /// PDF des factures.
    pub invoices: PathBuf,
    /// Sauvegardes automatiques (si aucun dossier n'est choisi dans les paramètres).
    pub backups: PathBuf,
}

/// L'état complet de l'application.
pub struct Osteo {
    db: Db,
    theme: ThemeName,
    page: Page,
    /// Copie en mémoire de la table `patients`, rechargée après chaque écriture.
    patients: Vec<Patient>,
    /// Date de dernière consultation par patient (affichée dans la liste).
    last_visits: HashMap<i64, NaiveDate>,
    search: String,
    /// Identifiant du patient ouvert, s'il y en a un.
    selected: Option<i64>,
    tab: Tab,
    /// Consultations du patient ouvert, de la plus récente à la plus ancienne.
    consultations: Vec<Consultation>,
    /// Consultation ouverte dans l'éditeur.
    editor: Option<ConsultationEditor>,
    /// Formulaire patient ouvert (création ou modification), s'il y en a un.
    form: Option<PatientForm>,
    /// Antécédents en cours de modification.
    history_form: Option<HistoryForm>,
    /// Paramètres du cabinet (tels qu'enregistrés).
    settings: Settings,
    /// Formulaire de la page « Paramètres », créé en ouvrant la page.
    settings_form: Option<SettingsForm>,
    /// Toutes les factures et avoirs, du plus récent au plus ancien.
    invoices: Vec<Invoice>,
    /// Facture en préparation pour la consultation ouverte.
    invoice_draft: Option<InvoiceDraft>,
    invoice_filter: Filter,
    /// Facture dont on demande confirmation de l'annulation.
    confirm_cancel: Option<i64>,
    dirs: Dirs,
    /// Date de la dernière sauvegarde automatique et nombre conservé.
    last_backup: Option<NaiveDateTime>,
    backup_count: usize,
    /// `total_changes()` de la base au moment de la dernière sauvegarde.
    changes_at_backup: u64,
    /// Sauvegarde choisie pour être restaurée, en attente de confirmation.
    restore_candidate: Option<(PathBuf, BackupInfo)>,
    /// Erreur à afficher dans un bandeau (ex. : écriture en base impossible).
    error: Option<String>,
    /// Information à afficher dans un bandeau (ex. : facture émise).
    notice: Option<String>,
}

impl Osteo {
    pub fn new() -> Self {
        // Sans base de données, l'application ne peut rien faire : on
        // s'arrête avec un message explicite.
        let db = Db::open_default().unwrap_or_else(|e| {
            panic!("Impossible d'ouvrir la base {:?} : {e}", db::default_path())
        });
        Self::with_db(db, Dirs { invoices: pdf::default_dir(), backups: backup::default_dir() })
    }

    /// Construit l'application sur une base donnée (une base en mémoire
    /// pour les tests, par exemple).
    fn with_db(db: Db, dirs: Dirs) -> Self {
        let settings = db.settings().unwrap_or_default();
        let mut app = Self {
            db,
            theme: ThemeName::default(),
            page: Page::Patients,
            patients: Vec::new(),
            last_visits: HashMap::new(),
            search: String::new(),
            selected: None,
            tab: Tab::default(),
            consultations: Vec::new(),
            editor: None,
            form: None,
            history_form: None,
            settings,
            settings_form: None,
            invoices: Vec::new(),
            invoice_draft: None,
            invoice_filter: Filter::default(),
            confirm_cancel: None,
            dirs,
            last_backup: None,
            backup_count: 0,
            changes_at_backup: 0,
            restore_candidate: None,
            error: None,
            notice: None,
        };
        app.reload_patients();
        app.reload_invoices();
        app.refresh_backup_status();
        app.changes_at_backup = app.db.total_changes();
        // Sauvegarde de démarrage si la dernière est trop ancienne (et s'il y
        // a quelque chose à sauvegarder).
        if !app.patients.is_empty()
            && backup::is_due(app.last_backup, Local::now().naive_local())
            && let Err(e) = app.auto_backup()
        {
            app.error = Some(format!("Sauvegarde automatique impossible : {e}"));
        }
        if let Some(id) = app.patients.first().and_then(|p| p.id) {
            app.open_patient(id);
        }
        app
    }

    /// Les sources d'événements extérieurs, recalculées après chaque `update`.
    ///
    /// La minuterie n'existe que lorsqu'il y a quelque chose à enregistrer :
    /// pas de réveil inutile du programme le reste du temps.
    pub fn subscription(&self) -> Subscription<Message> {
        let dirty = self.editor.as_ref().is_some_and(|e| e.dirty);
        let autosave = if dirty {
            iced::time::every(AUTOSAVE_EVERY).map(|_| Message::Autosave)
        } else {
            Subscription::none()
        };
        let close = iced::window::close_requests().map(|_| Message::CloseRequested);
        Subscription::batch([autosave, close])
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(page) => {
                self.save_editor();
                self.confirm_cancel = None;
                // On repart des paramètres enregistrés, sauf s'il reste des
                // modifications en attente : on ne les jette pas en silence.
                let keep_form = self.settings_form.as_ref().is_some_and(|f| f.has_unsaved_changes());
                if page == Page::Settings && !keep_form {
                    self.settings_form = Some(SettingsForm::new(&self.settings));
                }
                self.page = page;
            }
            Message::SearchChanged(query) => self.search = query,
            Message::PatientSelected(id) => {
                if self.selected != Some(id) {
                    self.open_patient(id);
                }
            }
            Message::TabSelected(tab) => {
                self.save_editor();
                self.tab = tab;
            }

            Message::NewPatient => self.form = Some(PatientForm::new_patient()),
            Message::EditPatient => {
                if let Some(patient) = self.selected_patient() {
                    self.form = Some(PatientForm::edit(patient));
                }
            }
            Message::Form(FormMessage::Cancel) => self.form = None,
            Message::Form(FormMessage::Save) => self.save_form(),
            Message::Form(other) => {
                if let Some(form) = &mut self.form {
                    form.update(other);
                }
            }

            Message::EditHistory => {
                if let Some(patient) = self.selected_patient() {
                    self.history_form = Some(HistoryForm::new(patient));
                }
            }
            Message::History(HistoryMessage::Cancel) => self.history_form = None,
            Message::History(HistoryMessage::Save) => self.save_history(),
            Message::History(other) => {
                if let Some(form) = &mut self.history_form {
                    form.update(other);
                }
            }

            Message::NewConsultation => self.new_consultation(),
            Message::ConsultationSelected(id) => {
                if self.editor.as_ref().and_then(|e| e.id()) != Some(id) {
                    self.close_editor();
                    self.open_consultation(id);
                }
            }
            Message::Editor(message) => {
                // Clôturer / rouvrir : on enregistre tout de suite.
                let save_now = matches!(message, EditorMessage::Close | EditorMessage::Reopen);
                if let Some(editor) = &mut self.editor {
                    editor.update(message);
                }
                if save_now {
                    self.save_editor();
                }
            }
            Message::Autosave => self.save_editor(),

            Message::Billing(message) => match message {
                BillingMessage::Start => self.invoice_draft = Some(InvoiceDraft::new(&self.settings)),
                BillingMessage::Abort => self.invoice_draft = None,
                BillingMessage::Issue => self.issue_invoice(),
                BillingMessage::OpenPdf(id) => self.open_invoice_pdf(id),
                BillingMessage::GoToSettings => return self.update(Message::Navigate(Page::Settings)),
                other => {
                    if let Some(draft) = &mut self.invoice_draft {
                        draft.update(other, &self.settings.rates);
                    }
                }
            },

            Message::Settings(SettingsMessage::Save(section)) => self.save_settings(section),
            Message::Settings(SettingsMessage::BackupNow) => match self.auto_backup() {
                Ok(path) => self.notice = Some(format!("Sauvegarde enregistrée : {}", path.display())),
                Err(e) => self.error = Some(format!("Sauvegarde impossible : {e}")),
            },
            Message::Settings(SettingsMessage::ExportBackup) => {
                let dialog = rfd::AsyncFileDialog::new()
                    .set_title("Exporter une sauvegarde")
                    .set_file_name(backup::export_file_name(Local::now().naive_local()))
                    .add_filter("Sauvegarde Osteo", &[backup::EXTENSION]);
                // `Task::perform` lance le dialogue sans bloquer l'interface ;
                // son résultat reviendra sous forme de message.
                return Task::perform(dialog.save_file(), |file| {
                    Message::ExportTo(file.map(|f| f.path().to_path_buf()))
                });
            }
            Message::Settings(SettingsMessage::PickRestore) => {
                let dialog = rfd::AsyncFileDialog::new()
                    .set_title("Restaurer une sauvegarde")
                    .set_directory(self.backup_dir())
                    .add_filter("Sauvegarde Osteo", &[backup::EXTENSION]);
                return Task::perform(dialog.pick_file(), |file| {
                    Message::RestoreChosen(file.map(|f| f.path().to_path_buf()))
                });
            }
            Message::Settings(SettingsMessage::PickBackupDir) => {
                let dialog = rfd::AsyncFileDialog::new().set_title("Dossier des sauvegardes");
                return Task::perform(dialog.pick_folder(), |folder| {
                    Message::BackupDirChosen(folder.map(|f| f.path().to_path_buf()))
                });
            }
            Message::Settings(SettingsMessage::OpenBackupDir) => {
                let dir = self.backup_dir();
                let _ = std::fs::create_dir_all(&dir);
                if let Err(e) = open::that_detached(&dir) {
                    self.error = Some(format!("Impossible d'ouvrir {} : {e}", dir.display()));
                }
            }
            Message::Settings(SettingsMessage::ConfirmRestore) => self.restore(),
            Message::Settings(SettingsMessage::AbortRestore) => self.restore_candidate = None,

            // `None` : l'utilisateur a fermé le dialogue sans choisir.
            Message::ExportTo(None) | Message::RestoreChosen(None) | Message::BackupDirChosen(None) => {}
            Message::ExportTo(Some(mut path)) => {
                if path.extension().is_none() {
                    path.set_extension(backup::EXTENSION);
                }
                match self.db.backup_to(&path) {
                    Ok(()) => self.notice = Some(format!("Sauvegarde exportée : {}", path.display())),
                    Err(e) => self.error = Some(format!("Export impossible : {e}")),
                }
            }
            Message::RestoreChosen(Some(path)) => match db::inspect_backup(&path) {
                Ok(info) => self.restore_candidate = Some((path, info)),
                Err(e) => self.error = Some(format!("Restauration impossible : {e}")),
            },
            Message::BackupDirChosen(Some(dir)) => {
                if let Some(form) = &mut self.settings_form {
                    form.update(SettingsMessage::Changed(SettingsField::BackupDir, dir.display().to_string()));
                }
                // Un dossier choisi dans la boîte de dialogue est enregistré tout de suite.
                self.save_settings(Section::Backups);
            }
            Message::Settings(other) => {
                if let Some(form) = &mut self.settings_form {
                    form.update(other);
                }
            }

            Message::InvoiceFilter(filter) => self.invoice_filter = filter,
            Message::OpenInvoicePdf(id) => self.open_invoice_pdf(id),
            Message::MarkInvoicePaid(id) => {
                let method = self.invoice(id).map(|i| i.payment_method);
                if let Some(method) = method {
                    let today = Local::now().date_naive();
                    if let Err(e) = self.db.set_payment(id, method, Some(today)) {
                        self.error = Some(format!("Enregistrement du règlement impossible : {e}"));
                    }
                    self.reload_invoices();
                }
            }
            Message::AskCancelInvoice(id) => self.confirm_cancel = Some(id),
            Message::AbortCancelInvoice => self.confirm_cancel = None,
            Message::ConfirmCancelInvoice(id) => self.cancel_invoice(id),

            Message::LoadDemo => {
                if let Err(e) = self.db.insert_demo_patients() {
                    self.error = Some(format!("Chargement impossible : {e}"));
                }
                self.reload_patients();
                if let Some(id) = self.patients.first().and_then(|p| p.id) {
                    self.open_patient(id);
                }
            }
            Message::DismissError => {
                self.error = None;
                self.notice = None;
            }
            Message::CloseRequested => {
                // Dernière chance d'enregistrer avant de quitter.
                self.close_editor();
                // Sauvegarde de fin de séance, si quelque chose a changé.
                if self.db.total_changes() > self.changes_at_backup
                    && let Err(e) = self.auto_backup()
                {
                    // Plus d'interface pour l'afficher : on l'écrit dans le terminal.
                    eprintln!("Sauvegarde de fermeture impossible : {e}");
                }
                return iced::exit();
            }
        }
        Task::none()
    }

    // ───────────────────────── Patients ─────────────────────────

    fn open_patient(&mut self, id: i64) {
        self.close_editor();
        self.history_form = None;
        self.selected = Some(id);
        self.consultations = self.db.consultations_of(id).unwrap_or_else(|e| {
            self.error = Some(format!("Lecture des consultations impossible : {e}"));
            Vec::new()
        });
        // On rouvre la consultation la plus récente, s'il y en a une.
        if let Some(latest) = self.consultations.first() {
            self.editor = Some(ConsultationEditor::open(latest.clone()));
        }
    }

    /// Valide le formulaire, puis crée ou met à jour le patient en base.
    fn save_form(&mut self) {
        let Some(form) = &mut self.form else { return };

        let patient = match form.validate() {
            Ok(patient) => patient,
            Err(message) => {
                form.error = Some(message);
                return;
            }
        };

        // `match` sur un `Option<i64>` : nouveau patient ou modification ?
        let result = match patient.id {
            None => self.db.insert_patient(&patient),
            Some(id) => self.db.update_patient(&patient).map(|()| id),
        };

        match result {
            Ok(id) => {
                let is_new = patient.id.is_none();
                self.form = None;
                self.reload_patients();
                if is_new {
                    self.open_patient(id);
                    self.tab = Tab::Informations;
                }
            }
            Err(e) => form.error = Some(format!("Enregistrement impossible : {e}")),
        }
    }

    fn save_history(&mut self) {
        let Some(form) = &self.history_form else { return };
        match self.db.update_patient(&form.patient()) {
            Ok(()) => {
                self.history_form = None;
                self.reload_patients();
            }
            Err(e) => self.error = Some(format!("Enregistrement des antécédents impossible : {e}")),
        }
    }

    fn reload_patients(&mut self) {
        match self.db.patients() {
            Ok(patients) => self.patients = patients,
            Err(e) => self.error = Some(format!("Lecture des patients impossible : {e}")),
        }
        self.reload_last_visits();
    }

    fn reload_last_visits(&mut self) {
        if let Ok(visits) = self.db.last_visits() {
            self.last_visits = visits;
        }
    }

    fn selected_patient(&self) -> Option<&Patient> {
        let id = self.selected?; // `?` sur une Option : renvoie None si vide.
        self.patients.iter().find(|p| p.id == Some(id))
    }

    // ─────────────────────── Consultations ───────────────────────

    fn new_consultation(&mut self) {
        let Some(patient_id) = self.selected else { return };
        self.close_editor();

        let mut consultation = Consultation::new(patient_id);
        // Le patient est déjà venu ? C'est a priori une séance de suivi.
        if !self.consultations.is_empty() {
            consultation.kind = Kind::Continuation;
        }

        // On crée la ligne en base tout de suite : l'enregistrement
        // automatique n'a plus ensuite qu'à la mettre à jour.
        match self.db.insert_consultation(&consultation) {
            Ok(id) => {
                consultation.id = Some(id);
                self.consultations.insert(0, consultation.clone());
                self.editor = Some(ConsultationEditor::open(consultation));
                self.reload_last_visits();
            }
            Err(e) => self.error = Some(format!("Création de la consultation impossible : {e}")),
        }
    }

    fn open_consultation(&mut self, id: i64) {
        if let Some(c) = self.consultations.iter().find(|c| c.id == Some(id)) {
            self.editor = Some(ConsultationEditor::open(c.clone()));
        }
    }

    /// Enregistre la consultation ouverte si elle a été modifiée.
    fn save_editor(&mut self) {
        let Some(editor) = &mut self.editor else { return };
        if !editor.dirty {
            return;
        }
        let consultation = editor.consultation();
        match self.db.update_consultation(&consultation) {
            Ok(()) => {
                editor.mark_saved();
                // On met à jour la copie affichée dans la chronologie.
                if let Some(slot) = self.consultations.iter_mut().find(|c| c.id == consultation.id) {
                    *slot = consultation;
                }
            }
            Err(e) => self.error = Some(format!("Enregistrement de la consultation impossible : {e}")),
        }
    }

    /// Enregistre puis ferme l'éditeur. Une consultation restée vide (ouverte
    /// par erreur) est supprimée pour ne pas encombrer l'historique.
    fn close_editor(&mut self) {
        self.invoice_draft = None;
        self.save_editor();
        let Some(editor) = self.editor.take() else { return };
        let consultation = editor.consultation();
        // « let chains » (Rust 2024) : plusieurs conditions enchaînées avec
        // `&&`, dont un `let` qui extrait l'identifiant au passage.
        if let Some(id) = consultation.id
            && consultation.is_blank()
            && !consultation.is_closed()
            && self.db.delete_consultation(id).is_ok()
        {
            self.consultations.retain(|c| c.id != Some(id));
            self.reload_last_visits();
        }
    }

    // ───────────────────── Paramètres et factures ─────────────────────

    /// Enregistre une carte de la page « Paramètres ».
    fn save_settings(&mut self, section: Section) {
        // Premier temps : le formulaire prépare les nouveaux paramètres.
        // (L'emprunt de `self.settings_form` se termine à la fin du bloc, ce
        // qui libère `self` pour écrire en base juste après.)
        let prepared = match &mut self.settings_form {
            Some(form) => form.save(section, &self.settings),
            None => return,
        };
        let Some(settings) = prepared else { return }; // erreur affichée dans la carte

        // Second temps : écriture en base, puis retour au formulaire.
        let result = self.db.save_settings(&settings);
        let Some(form) = &mut self.settings_form else { return };
        match result {
            Ok(()) => {
                form.mark_saved(section);
                self.settings = settings;
                self.refresh_backup_status(); // le dossier a pu changer
            }
            Err(e) => form.mark_failed(section, format!("Enregistrement impossible : {e}")),
        }
    }

    fn reload_invoices(&mut self) {
        match self.db.invoices() {
            Ok(invoices) => self.invoices = invoices,
            Err(e) => self.error = Some(format!("Lecture des factures impossible : {e}")),
        }
    }

    fn invoice(&self, id: i64) -> Option<&Invoice> {
        self.invoices.iter().find(|i| i.id == Some(id))
    }

    /// La facture en vigueur d'une consultation (ni avoir, ni annulée).
    fn active_invoice(&self, consultation_id: i64) -> Option<&Invoice> {
        self.invoices.iter().find(|i| {
            i.consultation_id == Some(consultation_id) && !i.is_credit_note() && !i.is_cancelled()
        })
    }

    /// Émet la facture de la consultation ouverte (et la clôture au passage).
    fn issue_invoice(&mut self) {
        if !self.settings.missing_for_invoicing().is_empty() {
            return; // l'interface ne propose pas de facturer dans ce cas
        }
        let Some(draft) = &mut self.invoice_draft else { return };
        // `and_then` enchaîne les deux vérifications : la première erreur gagne.
        let checked = draft.label().and_then(|label| Ok((label, draft.amount()?)));
        let (label, amount) = match checked {
            Ok(values) => values,
            Err(message) => {
                draft.error = Some(message);
                return;
            }
        };
        let (method, paid, rate) = (draft.method, draft.paid, draft.rate.clone());
        // `.cloned()` : on copie le patient pour ne plus emprunter `self`.
        let Some(patient) = self.selected_patient().cloned() else { return };
        let Some(patient_id) = patient.id else { return };

        // Une consultation facturée est clôturée.
        if let Some(editor) = &mut self.editor
            && !editor.consultation().is_closed()
        {
            editor.update(EditorMessage::Close);
        }
        self.save_editor();
        let Some(consultation) = self.editor.as_ref().map(|e| e.consultation()) else { return };
        if consultation.id.is_some_and(|id| self.active_invoice(id).is_some()) {
            return; // déjà facturée
        }

        let now = Local::now();
        let new = NewInvoice {
            patient_id,
            consultation_id: consultation.id,
            amount,
            payment_method: method,
            // `bool::then` : Some(date) si réglée, None sinon.
            paid_on: paid.then(|| now.date_naive()),
            snapshot: Snapshot {
                issuer: self.settings.clone(),
                patient: PatientSnapshot::from(&patient),
                label,
                service_date: consultation.date.date(),
                rate,
            },
        };

        match self.db.issue_invoice(&new, now.naive_local(), self.settings.invoice_start_number) {
            Ok(invoice) => {
                self.invoice_draft = None;
                self.reload_invoices();
                self.export_pdf(&invoice, None, "Facture");
            }
            Err(e) => {
                if let Some(draft) = &mut self.invoice_draft {
                    draft.error = Some(format!("Émission impossible : {e}"));
                }
            }
        }
    }

    fn cancel_invoice(&mut self, id: i64) {
        self.confirm_cancel = None;
        match self.db.cancel_invoice(id, Local::now().naive_local()) {
            Ok(credit_note) => {
                self.reload_invoices();
                let cancels = self.invoice(id).map(|i| i.number());
                self.export_pdf(&credit_note, cancels, "Avoir");
            }
            Err(e) => self.error = Some(format!("Annulation impossible : {e}")),
        }
    }

    /// Écrit le PDF dans le dossier des factures et l'annonce dans le bandeau.
    fn export_pdf(&mut self, invoice: &Invoice, cancels: Option<String>, what: &str) -> Option<PathBuf> {
        match pdf::export(invoice, cancels, &self.dirs.invoices) {
            Ok(path) => {
                self.notice = Some(format!("{what} {} émis(e) · {}", invoice.number(), path.display()));
                Some(path)
            }
            Err(e) => {
                self.error = Some(format!(
                    "{what} {} émis(e), mais le PDF n'a pas pu être créé : {e}",
                    invoice.number()
                ));
                None
            }
        }
    }

    /// (Ré)génère le PDF d'une facture et l'ouvre dans la visionneuse du système.
    fn open_invoice_pdf(&mut self, id: i64) {
        let Some(invoice) = self.invoice(id).cloned() else { return };
        // Pour un avoir, on rappelle le numéro de la facture annulée.
        let cancels = invoice.cancels.and_then(|c| self.invoice(c)).map(|i| i.number());
        match pdf::export(&invoice, cancels, &self.dirs.invoices) {
            Ok(path) => {
                if let Err(e) = open::that_detached(&path) {
                    self.error = Some(format!("Impossible d'ouvrir {} : {e}", path.display()));
                }
            }
            Err(e) => self.error = Some(format!("PDF impossible : {e}")),
        }
    }

    // ───────────────────────── Sauvegardes ─────────────────────────

    /// Le dossier des sauvegardes automatiques en vigueur.
    fn backup_dir(&self) -> PathBuf {
        if self.settings.backup_dir.is_empty() {
            self.dirs.backups.clone()
        } else {
            PathBuf::from(&self.settings.backup_dir)
        }
    }

    fn refresh_backup_status(&mut self) {
        let list = backup::list_auto(&self.backup_dir());
        self.last_backup = list.first().map(|(_, date)| *date);
        self.backup_count = list.len();
    }

    /// Écrit une sauvegarde automatique, puis supprime les plus anciennes.
    fn auto_backup(&mut self) -> Result<PathBuf, String> {
        let dir = self.backup_dir();
        let path = dir.join(backup::auto_file_name(Local::now().naive_local()));
        self.db.backup_to(&path).map_err(|e| e.to_string())?;
        backup::rotate(&dir, self.settings.backup_keep.max(1) as usize);
        self.changes_at_backup = self.db.total_changes();
        self.refresh_backup_status();
        Ok(path)
    }

    /// Remplace les données par la sauvegarde choisie, après une copie de
    /// sécurité des données actuelles.
    fn restore(&mut self) {
        let Some((path, _)) = self.restore_candidate.take() else { return };
        self.close_editor();
        self.form = None;
        self.history_form = None;

        let safety = self.backup_dir().join(backup::safety_file_name(Local::now().naive_local()));
        if let Err(e) = self.db.backup_to(&safety) {
            self.error = Some(format!("Restauration annulée : la copie de sécurité a échoué ({e})"));
            return;
        }

        match self.db.restore_from(&path) {
            Ok(_) => {
                self.settings = self.db.settings().unwrap_or_default();
                self.settings_form = Some(SettingsForm::new(&self.settings));
                self.reload_patients();
                self.reload_invoices();
                self.selected = None;
                self.consultations.clear();
                if let Some(id) = self.patients.first().and_then(|p| p.id) {
                    self.open_patient(id);
                }
                self.changes_at_backup = self.db.total_changes();
                self.refresh_backup_status();
                self.notice = Some(format!(
                    "Données restaurées depuis {}. Copie de sécurité des données précédentes : {}",
                    path.display(),
                    safety.display()
                ));
            }
            Err(e) => self.error = Some(format!("Restauration impossible : {e}")),
        }
    }

    // ───────────────────────── Affichage ─────────────────────────

    pub fn view(&self) -> Element<'_, Message> {
        let colors = self.theme.colors();

        let content: Element<'_, Message> = match self.page {
            Page::Patients => {
                let visible: Vec<&Patient> =
                    self.patients.iter().filter(|p| p.matches(&self.search)).collect();

                // Le formulaire remplace le dossier quand il est ouvert.
                // `.map(Message::Form)` emballe chaque `FormMessage` émis par
                // le formulaire dans un `Message` de l'application.
                let main = match &self.form {
                    Some(form) => ui::patient_form::view(colors, form).map(Message::Form),
                    None => ui::patient_view::view(
                        colors,
                        self.selected_patient().map(|patient| Dossier {
                            patient,
                            tab: self.tab,
                            consultations: &self.consultations,
                            editor: self.editor.as_ref(),
                            history_form: self.history_form.as_ref(),
                            billing: self.billing(),
                        }),
                    ),
                };

                row![
                    ui::patient_list::view(
                        colors,
                        &visible,
                        self.selected,
                        &self.search,
                        &self.last_visits,
                        self.form.is_some(),
                        self.patients.is_empty(),
                    ),
                    ui::vline(colors),
                    container(main).width(Length::Fill).style(ui::style::filled(colors.background)),
                ]
                .into()
            }
            Page::Invoices => ui::invoices_view::view(
                colors,
                &self.invoices,
                self.invoice_filter,
                self.confirm_cancel,
            ),
            Page::Settings => match &self.settings_form {
                Some(form) => {
                    let status = BackupStatus {
                        dir: self.backup_dir(),
                        last: self.last_backup,
                        count: self.backup_count,
                        pending_restore: self.restore_candidate.as_ref().map(|(p, i)| (p.as_path(), i)),
                    };
                    ui::settings_view::view(colors, form, status).map(Message::Settings)
                }
                None => ui::placeholder(colors, Page::Settings.label()),
            },
            other => ui::placeholder(colors, other.label()),
        };

        // Bandeau éventuel au-dessus du contenu : erreur en priorité, sinon
        // information.
        let banner = match (&self.error, &self.notice) {
            (Some(error), _) => Some((error, colors.danger, colors.danger_soft)),
            (None, Some(notice)) => Some((notice, colors.accent_text, colors.accent_soft)),
            (None, None) => None,
        };
        let content: Element<'_, Message> = match banner {
            Some((message, fg, bg)) => column![
                container(
                    row![
                        text(message.as_str()).color(fg),
                        space::horizontal(),
                        button(text("Fermer"))
                            .style(ui::style::secondary_button(colors))
                            .on_press(Message::DismissError),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding([10, 16])
                .width(Length::Fill)
                .style(ui::style::filled(bg)),
                content,
            ]
            .into(),
            None => content,
        };

        row![ui::sidebar::view(colors, self.page), ui::vline(colors), content].into()
    }

    /// Ce que le panneau de facturation doit afficher pour la consultation ouverte.
    fn billing(&self) -> Option<Billing<'_>> {
        let consultation_id = self.editor.as_ref()?.id()?;
        Some(if let Some(invoice) = self.active_invoice(consultation_id) {
            Billing::Invoiced(invoice)
        } else if let Some(draft) = &self.invoice_draft {
            Billing::Draft(draft, &self.settings.rates)
        } else {
            let missing = self.settings.missing_for_invoicing();
            if missing.is_empty() { Billing::Ready } else { Billing::MissingSettings(missing) }
        })
    }

    pub fn theme(&self) -> Theme {
        self.theme.iced_theme()
    }
}

/// Tests de comportement : on pilote l'application en lui envoyant des
/// messages, exactement comme le ferait l'interface, puis on vérifie la base.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::consultation::TextField;
    use iced::widget::text_editor::{Action, Edit};

    /// Une application sur une base en mémoire, avec les patients fictifs.
    /// Les PDF vont dans un dossier temporaire propre à chaque test.
    fn app() -> Osteo {
        let mut app = Osteo::with_db(Db::open_in_memory().unwrap(), test_dirs());
        let _ = app.update(Message::LoadDemo);
        app
    }

    /// Des dossiers temporaires vides, propres à chaque test.
    fn test_dirs() -> Dirs {
        let base = std::env::temp_dir().join(format!(
            "osteo-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        Dirs { invoices: base.join("factures"), backups: base.join("sauvegardes") }
    }

    /// Remplit les paramètres obligatoires, via la page « Paramètres ».
    fn configure(app: &mut Osteo) {
        use crate::ui::settings_view::Field;
        let _ = app.update(Message::Navigate(Page::Settings));
        for (field, value) in [
            (Field::FamilyName, "Dupont"),
            (Field::ProfessionalId, "123456789"),
            (Field::Siret, "12345678900012"),
            (Field::Street, "12 rue des Lilas"),
            (Field::City, "Lyon"),
        ] {
            let _ = app.update(Message::Settings(SettingsMessage::Changed(field, value.into())));
        }
        let _ = app.update(Message::Settings(SettingsMessage::Save(Section::Practitioner)));
        let _ = app.update(Message::Settings(SettingsMessage::Save(Section::Office)));
        let _ = app.update(Message::Navigate(Page::Patients));
    }

    /// Ouvre une consultation et la facture.
    fn bill_new_consultation(app: &mut Osteo) {
        let _ = app.update(Message::NewConsultation);
        let _ = app.update(Message::Editor(EditorMessage::ReasonChanged("Lombalgie".into())));
        let _ = app.update(Message::Billing(BillingMessage::Start));
        let _ = app.update(Message::Billing(BillingMessage::Issue));
    }

    fn type_text(app: &mut Osteo, field: TextField, value: &str) {
        for ch in value.chars() {
            let _ = app.update(Message::Editor(EditorMessage::Edit(field, Action::Edit(Edit::Insert(ch)))));
        }
    }

    fn stored(app: &Osteo) -> Vec<Consultation> {
        app.db.consultations_of(app.selected.unwrap()).unwrap()
    }

    #[test]
    fn la_saisie_est_enregistree_par_l_autosave() {
        let mut app = app();
        let _ = app.update(Message::NewConsultation);
        type_text(&mut app, TextField::Anamnesis, "Douleur lombaire");
        assert!(app.editor.as_ref().unwrap().dirty);

        let _ = app.update(Message::Autosave);
        assert!(!app.editor.as_ref().unwrap().dirty);
        assert_eq!(stored(&app)[0].text(TextField::Anamnesis), "Douleur lombaire");
    }

    #[test]
    fn changer_de_patient_enregistre_la_saisie() {
        let mut app = app();
        let first = app.selected.unwrap();
        let _ = app.update(Message::NewConsultation);
        let _ = app.update(Message::Editor(EditorMessage::ReasonChanged("Cervicalgie".into())));

        let other = app.patients.iter().filter_map(|p| p.id).find(|&id| id != first).unwrap();
        let _ = app.update(Message::PatientSelected(other));

        let saved = app.db.consultations_of(first).unwrap();
        assert_eq!(saved[0].reason, "Cervicalgie");
    }

    #[test]
    fn une_consultation_laissee_vide_est_supprimee() {
        let mut app = app();
        let _ = app.update(Message::NewConsultation);
        assert_eq!(stored(&app).len(), 1);

        let _ = app.update(Message::NewConsultation); // ferme la première, vide
        assert_eq!(stored(&app).len(), 1, "la consultation vide a disparu");
    }

    #[test]
    fn la_fermeture_de_la_fenetre_enregistre() {
        let mut app = app();
        let _ = app.update(Message::NewConsultation);
        type_text(&mut app, TextField::Treatment, "HVLA");
        let _ = app.update(Message::CloseRequested);
        assert_eq!(stored(&app)[0].text(TextField::Treatment), "HVLA");
    }

    #[test]
    fn une_consultation_cloturee_est_verrouillee() {
        let mut app = app();
        let _ = app.update(Message::NewConsultation);
        type_text(&mut app, TextField::Conclusion, "OK");
        let _ = app.update(Message::Editor(EditorMessage::Close));
        assert!(stored(&app)[0].is_closed());

        type_text(&mut app, TextField::Conclusion, " modifié");
        let _ = app.update(Message::Autosave);
        assert_eq!(stored(&app)[0].text(TextField::Conclusion), "OK");
    }

    #[test]
    fn deuxieme_consultation_est_un_suivi() {
        let mut app = app();
        let _ = app.update(Message::NewConsultation);
        let _ = app.update(Message::Editor(EditorMessage::ReasonChanged("Lombalgie".into())));
        let _ = app.update(Message::NewConsultation);
        assert_eq!(stored(&app)[0].kind, Kind::Continuation);
    }

    #[test]
    fn facturer_sans_parametres_est_impossible() {
        let mut app = app();
        let _ = app.update(Message::NewConsultation);
        assert!(matches!(app.billing(), Some(Billing::MissingSettings(_))));
    }

    #[test]
    fn facturer_une_consultation() {
        let mut app = app();
        configure(&mut app);
        bill_new_consultation(&mut app);

        assert_eq!(app.invoices.len(), 1, "{:?}", app.error);
        let invoice = &app.invoices[0];
        assert_eq!(invoice.amount, app.settings.default_rate().amount);
        assert_eq!(invoice.snapshot.rate.as_deref(), Some("Consultation"));
        assert!(invoice.paid_on.is_some(), "réglée par défaut");
        assert!(stored(&app)[0].is_closed(), "la consultation facturée est clôturée");
        assert!(matches!(app.billing(), Some(Billing::Invoiced(_))));

        // Le PDF a bien été écrit dans le dossier des factures.
        let pdf = app.dirs.invoices.join(invoice.year.to_string());
        assert!(std::fs::read_dir(pdf).unwrap().count() >= 1);
    }

    #[test]
    fn montant_invalide_refuse() {
        let mut app = app();
        configure(&mut app);
        let _ = app.update(Message::NewConsultation);
        let _ = app.update(Message::Billing(BillingMessage::Start));
        let _ = app.update(Message::Billing(BillingMessage::AmountChanged("abc".into())));
        let _ = app.update(Message::Billing(BillingMessage::Issue));
        assert!(app.invoices.is_empty());
        assert!(app.invoice_draft.as_ref().unwrap().error.is_some());
    }

    #[test]
    fn annuler_puis_refacturer() {
        let mut app = app();
        configure(&mut app);
        bill_new_consultation(&mut app);
        let first = app.invoices[0].id.unwrap();

        let _ = app.update(Message::AskCancelInvoice(first));
        let _ = app.update(Message::ConfirmCancelInvoice(first));
        assert_eq!(app.invoices.len(), 2, "un avoir a été émis");
        assert!(matches!(app.billing(), Some(Billing::Ready)), "on peut refacturer");

        let _ = app.update(Message::Billing(BillingMessage::Start));
        let _ = app.update(Message::Billing(BillingMessage::Issue));
        let numbers: Vec<i64> = app.invoices.iter().map(|i| i.sequence).collect();
        assert_eq!(numbers, vec![3, 2, 1], "numérotation continue, avoir compris");
    }

    #[test]
    fn encaisser_une_facture_impayee() {
        let mut app = app();
        configure(&mut app);
        let _ = app.update(Message::NewConsultation);
        let _ = app.update(Message::Billing(BillingMessage::Start));
        let _ = app.update(Message::Billing(BillingMessage::PaidToggled(false)));
        let _ = app.update(Message::Billing(BillingMessage::Issue));
        let id = app.invoices[0].id.unwrap();
        assert!(app.invoices[0].paid_on.is_none());

        let _ = app.update(Message::MarkInvoicePaid(id));
        assert!(app.invoices[0].paid_on.is_some());
    }

    #[test]
    fn sauvegarde_au_demarrage_si_des_donnees_existent() {
        let mut db = Db::open_in_memory().unwrap();
        db.insert_demo_patients().unwrap();
        let app = Osteo::with_db(db, test_dirs());
        assert_eq!(backup::list_auto(&app.dirs.backups).len(), 1);
        assert!(app.last_backup.is_some());
    }

    #[test]
    fn pas_de_sauvegarde_au_demarrage_d_une_base_vide() {
        let app = Osteo::with_db(Db::open_in_memory().unwrap(), test_dirs());
        assert!(backup::list_auto(&app.dirs.backups).is_empty());
    }

    #[test]
    fn sauvegarde_a_la_fermeture_seulement_si_changements() {
        let mut app = app();
        let _ = app.update(Message::Settings(SettingsMessage::BackupNow));
        let before = backup::list_auto(&app.dirs.backups).len();

        let _ = app.update(Message::CloseRequested);
        assert_eq!(backup::list_auto(&app.dirs.backups).len(), before, "rien n'a changé");

        // Une seconde plus tard (les noms de fichiers sont à la seconde).
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let _ = app.update(Message::NewConsultation);
        let _ = app.update(Message::Editor(EditorMessage::ReasonChanged("Lombalgie".into())));
        let _ = app.update(Message::CloseRequested);
        assert_eq!(backup::list_auto(&app.dirs.backups).len(), before + 1);
    }

    #[test]
    fn exporter_puis_restaurer() {
        let mut app = app();
        let file = app.dirs.backups.join("export-manuel");
        let _ = app.update(Message::ExportTo(Some(file.clone())));
        let file = file.with_extension(backup::EXTENSION);
        assert!(file.exists(), "l'extension .osteo est ajoutée : {:?}", app.error);
        let count = app.patients.len();

        // On ajoute un patient après l'export…
        let _ = app.update(Message::NewPatient);
        for (field, value) in [
            (crate::ui::patient_form::Field::FamilyName, "Nouveau"),
            (crate::ui::patient_form::Field::FirstName, "Patient"),
            (crate::ui::patient_form::Field::BirthDate, "01/01/2000"),
        ] {
            let _ = app.update(Message::Form(FormMessage::Changed(field, value.into())));
        }
        let _ = app.update(Message::Form(FormMessage::Save));
        assert_eq!(app.patients.len(), count + 1);

        // … puis on restaure : il disparaît, et une copie de sécurité existe.
        let _ = app.update(Message::RestoreChosen(Some(file)));
        assert!(app.restore_candidate.is_some(), "{:?}", app.error);
        let _ = app.update(Message::Settings(SettingsMessage::ConfirmRestore));
        assert_eq!(app.patients.len(), count, "{:?}", app.error);
        let safety = std::fs::read_dir(&app.dirs.backups)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().starts_with("avant-restauration"));
        assert!(safety);
    }

    #[test]
    fn restaurer_un_mauvais_fichier_ne_change_rien() {
        let mut app = app();
        let file = app.dirs.backups.join("faux.osteo");
        std::fs::create_dir_all(&app.dirs.backups).unwrap();
        std::fs::write(&file, "pas une base de données, mais un texte suffisamment long").unwrap();
        let _ = app.update(Message::RestoreChosen(Some(file)));
        assert!(app.restore_candidate.is_none());
        assert!(app.error.as_deref().unwrap_or("").contains("pas une sauvegarde"));
    }

    #[test]
    fn facturer_avec_un_tarif_partenaire() {
        use crate::ui::settings_view::RateField;
        let mut app = app();
        configure(&mut app);

        // Paramètres : ajout du tarif partenaire.
        let _ = app.update(Message::Navigate(Page::Settings));
        let _ = app.update(Message::Settings(SettingsMessage::AddRate));
        for (field, value) in [
            (RateField::Name, "Be Good Fitness"),
            (RateField::Label, "Consultation d'ostéopathie (partenariat Be Good Fitness)"),
            (RateField::Amount, "50"),
        ] {
            let _ = app.update(Message::Settings(SettingsMessage::RateChanged(1, field, value.into())));
        }
        let _ = app.update(Message::Settings(SettingsMessage::Save(Section::Rates)));
        assert_eq!(app.settings.rates.len(), 2, "{:?}", app.settings_form.as_ref().unwrap().error());

        // Facturation : on choisit ce tarif.
        let _ = app.update(Message::Navigate(Page::Patients));
        let _ = app.update(Message::NewConsultation);
        let _ = app.update(Message::Billing(BillingMessage::Start));
        let _ = app.update(Message::Billing(BillingMessage::RatePicked(1)));
        let _ = app.update(Message::Billing(BillingMessage::Issue));

        let invoice = &app.invoices[0];
        assert_eq!(invoice.amount, crate::model::Amount(5000));
        assert_eq!(invoice.snapshot.label, "Consultation d'ostéopathie (partenariat Be Good Fitness)");
        assert_eq!(invoice.snapshot.rate.as_deref(), Some("Be Good Fitness"));
    }

    #[test]
    fn les_modifications_en_attente_survivent_a_un_changement_de_page() {
        let mut app = app();
        let _ = app.update(Message::Navigate(Page::Settings));
        let _ = app.update(Message::Settings(SettingsMessage::Changed(SettingsField::Siret, "123".into())));
        let _ = app.update(Message::Navigate(Page::Patients));
        let _ = app.update(Message::Navigate(Page::Settings));
        let form = app.settings_form.as_ref().unwrap();
        assert!(form.has_unsaved_changes(), "la saisie n'est pas perdue");
        assert_eq!(app.settings.siret, "", "mais elle n'est pas enregistrée pour autant");

        let _ = app.update(Message::Settings(SettingsMessage::Save(Section::Practitioner)));
        assert_eq!(app.settings.siret, "123");
        assert_eq!(app.db.settings().unwrap().siret, "123");
    }
}

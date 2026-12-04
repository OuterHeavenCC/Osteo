//! Écrans d'accès : premier démarrage (création du premier praticien et du
//! premier cabinet) et connexion d'un praticien par mot de passe.

use iced::widget::{
    Column, button, column, container, pick_list, row, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Length};

use super::{avatar, style};
use crate::auth;
use crate::model::{Cabinet, Practitioner};
use crate::theme::{BOLD, Colors, SEMIBOLD};

// ───────────────────────── Premier démarrage ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupField {
    FirstName,
    FamilyName,
    Password,
    Confirm,
    CabinetName,
    Street,
    Zipcode,
    City,
    Siret,
}

#[derive(Debug, Clone, Default)]
pub struct SetupForm {
    first_name: String,
    family_name: String,
    password: String,
    confirm: String,
    cabinet_name: String,
    street: String,
    zipcode: String,
    city: String,
    siret: String,
    pub error: Option<String>,
}

/// Ce que le premier démarrage crée.
#[derive(Debug)]
pub struct SetupResult {
    pub practitioner: Practitioner,
    pub password: String,
    pub cabinet: Cabinet,
    pub siret: String,
}

impl SetupForm {
    fn field_mut(&mut self, field: SetupField) -> &mut String {
        match field {
            SetupField::FirstName => &mut self.first_name,
            SetupField::FamilyName => &mut self.family_name,
            SetupField::Password => &mut self.password,
            SetupField::Confirm => &mut self.confirm,
            SetupField::CabinetName => &mut self.cabinet_name,
            SetupField::Street => &mut self.street,
            SetupField::Zipcode => &mut self.zipcode,
            SetupField::City => &mut self.city,
            SetupField::Siret => &mut self.siret,
        }
    }

    pub fn set(&mut self, field: SetupField, value: String) {
        *self.field_mut(field) = value;
    }

    pub fn validate(&self) -> Result<SetupResult, String> {
        if self.family_name.trim().is_empty() {
            return Err("Votre nom est obligatoire.".into());
        }
        auth::validate_new(&self.password, &self.confirm)?;
        if self.cabinet_name.trim().is_empty() && self.city.trim().is_empty() {
            return Err("Donnez au moins un nom ou une ville à votre cabinet.".into());
        }
        Ok(SetupResult {
            practitioner: Practitioner::new(&self.first_name, &self.family_name),
            password: self.password.clone(),
            cabinet: Cabinet {
                id: None,
                name: self.cabinet_name.trim().into(),
                address_street: self.street.trim().into(),
                address_complement: String::new(),
                address_zipcode: self.zipcode.trim().into(),
                address_city: self.city.trim().into(),
                phone: String::new(),
                email: String::new(),
                deleted_at: None,
            },
            siret: self.siret.trim().into(),
        })
    }
}

#[derive(Debug, Clone)]
pub enum AuthMessage {
    SetupChanged(SetupField, String),
    SetupSubmit,
    LoginSelect(i64),
    LoginPassword(String),
    LoginConfirm(String),
    LoginCabinet(CabinetChoice),
    LoginSubmit,
}

pub fn setup_view<'a>(c: &'static Colors, form: &'a SetupForm) -> Element<'a, AuthMessage> {
    let input =
        |field: SetupField, label: &'a str, placeholder: &'a str, value: &'a str, secure: bool| {
            column![
                text(label).size(13).font(SEMIBOLD).color(c.text),
                text_input(placeholder, value)
                    .secure(secure)
                    .on_input(move |v| AuthMessage::SetupChanged(field, v))
                    .on_submit(AuthMessage::SetupSubmit)
                    .padding([10, 12])
                    .style(style::input(c)),
            ]
            .spacing(6)
            .width(Length::Fill)
        };
    let f = form;

    let you = card(
        c,
        "Vous",
        column![
            row![
                input(SetupField::FirstName, "Prénom", "", &f.first_name, false),
                input(SetupField::FamilyName, "Nom *", "", &f.family_name, false),
            ]
            .spacing(16),
            row![
                input(SetupField::Password, "Mot de passe *", "8 caractères minimum", &f.password, true),
                input(SetupField::Confirm, "Confirmation *", "", &f.confirm, true),
            ]
            .spacing(16),
            text("Ce mot de passe protège l'accès à vos dossiers dans Osteo. Notez-le : il ne peut pas être récupéré.")
                .size(12)
                .color(c.muted),
        ]
        .spacing(14),
    );

    let cabinet = card(
        c,
        "Votre cabinet",
        column![
            input(SetupField::CabinetName, "Nom du cabinet", "Cabinet Bellecour", &f.cabinet_name, false),
            input(SetupField::Street, "Adresse", "N° et rue", &f.street, false),
            row![
                container(input(SetupField::Zipcode, "Code postal", "", &f.zipcode, false)).width(Length::FillPortion(1)),
                container(input(SetupField::City, "Ville", "", &f.city, false)).width(Length::FillPortion(2)),
            ]
            .spacing(16),
            input(SetupField::Siret, "Votre SIRET pour ce cabinet", "Facultatif pour l'instant", &f.siret, false),
            text("Tout cela reste modifiable ensuite. D'autres cabinets et praticiens pourront être ajoutés dans les paramètres.")
                .size(12)
                .color(c.muted),
        ]
        .spacing(14),
    );

    let mut body = column![
        text("Bienvenue dans Osteo")
            .size(26)
            .font(BOLD)
            .color(c.text),
        text("Deux minutes pour créer votre compte et votre premier cabinet.").color(c.muted),
        you,
        cabinet,
    ]
    .spacing(20)
    .max_width(720);
    if let Some(error) = &form.error {
        body = body.push(text(error.as_str()).color(c.danger));
    }
    body = body.push(row![
        space::horizontal(),
        button(text("Commencer").font(SEMIBOLD))
            .padding([12, 24])
            .style(style::primary_button(c))
            .on_press(AuthMessage::SetupSubmit),
    ]);

    page(c, body)
}

// ───────────────────────────── Connexion ─────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct LoginForm {
    pub selected: Option<i64>,
    pub password: String,
    /// Confirmation, quand le praticien choisit son premier mot de passe.
    pub confirm: String,
    pub cabinet: Option<i64>,
    pub error: Option<String>,
    /// Une information, pas une erreur : « Déverrouillage automatique
    /// impossible : … ». Effacée à la première saisie.
    pub notice: Option<String>,
}

impl LoginForm {
    pub fn new(selected: Option<i64>, cabinet: Option<i64>) -> Self {
        Self {
            selected,
            cabinet,
            ..Self::default()
        }
    }
}

/// Une entrée du menu des cabinets (`pick_list` a besoin de `Display`).
#[derive(Debug, Clone, PartialEq)]
pub struct CabinetChoice {
    pub id: i64,
    pub name: String,
}

impl std::fmt::Display for CabinetChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

/// Les cabinets proposés (connexion, cabinet par défaut) : les actifs seulement.
pub fn cabinet_choices(cabinets: &[Cabinet]) -> Vec<CabinetChoice> {
    cabinets
        .iter()
        .filter(|c| c.is_active())
        .filter_map(|c| {
            Some(CabinetChoice {
                id: c.id?,
                name: c.display_name(),
            })
        })
        .collect()
}

/// « Ouverture… » : le trousseau est lu au démarrage (connexion sans
/// saisie). Le praticien peut ne pas attendre et taper son mot de passe.
pub fn unlocking_view<'a, M: Clone + 'a>(c: &'static Colors, skip: M) -> Element<'a, M> {
    container(
        column![
            text("Osteo").size(26).font(BOLD).color(c.text),
            text("Ouverture…").color(c.muted),
            button(text("Saisir mon mot de passe").size(13))
                .padding([6, 12])
                .style(style::secondary_button(c))
                .on_press(skip),
        ]
        .spacing(14)
        .align_x(Alignment::Center),
    )
    .center(Length::Fill)
    .into()
}

/// Le premier champ de mot de passe de l'écran de connexion : il a le
/// focus à l'ouverture, après « Verrouiller » et au choix d'un praticien.
pub const LOGIN_PASSWORD_ID: &str = "connexion-mot-de-passe";

pub fn login_view<'a>(
    c: &'static Colors,
    form: &'a LoginForm,
    practitioners: &'a [Practitioner],
    cabinets: &'a [Cabinet],
) -> Element<'a, AuthMessage> {
    // Un praticien retiré n'est plus proposé.
    let people = Column::with_children(practitioners.iter().filter(|p| p.is_active()).filter_map(
        |p| {
            let id = p.id?;
            Some(
                button(
                    row![
                        avatar(c, p.initials(), 40.0),
                        text(p.full_name()).size(16).font(SEMIBOLD).color(c.text)
                    ]
                    .spacing(14)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([10, 12])
                .style(style::list_item(c, form.selected == Some(id)))
                .on_press(AuthMessage::LoginSelect(id))
                .into(),
            )
        },
    ))
    .spacing(6);

    let mut body = column![
        text("Osteo").size(26).font(BOLD).color(c.text),
        text("Qui êtes-vous ?").color(c.muted),
        people,
    ]
    .spacing(16)
    .max_width(460);

    let selected = form.selected.and_then(|id| {
        practitioners
            .iter()
            .find(|p| p.id == Some(id) && p.is_active())
    });
    if let Some(p) = selected {
        let password =
            |placeholder: &'a str, value: &'a str, on_input: fn(String) -> AuthMessage| {
                text_input(placeholder, value)
                    .secure(true)
                    .on_input(on_input)
                    .on_submit(AuthMessage::LoginSubmit)
                    .padding([10, 12])
                    .style(style::input(c))
            };
        let mut credentials = column![].spacing(10);
        if p.has_password {
            credentials = credentials.push(
                password("Mot de passe", &form.password, AuthMessage::LoginPassword)
                    .id(LOGIN_PASSWORD_ID),
            );
        } else {
            // Praticien repris d'une ancienne version : il choisit son mot de passe.
            credentials = credentials
                .push(
                    text("Choisissez votre mot de passe (8 caractères minimum).")
                        .size(13)
                        .color(c.text),
                )
                .push(
                    password(
                        "Nouveau mot de passe",
                        &form.password,
                        AuthMessage::LoginPassword,
                    )
                    .id(LOGIN_PASSWORD_ID),
                )
                .push(password(
                    "Confirmation",
                    &form.confirm,
                    AuthMessage::LoginConfirm,
                ));
        }

        let choices = cabinet_choices(cabinets);
        let current = choices
            .iter()
            .find(|ch| Some(ch.id) == form.cabinet)
            .cloned();
        credentials = credentials.push(
            row![
                text("Cabinet").font(SEMIBOLD).color(c.text).width(80),
                pick_list(choices, current, AuthMessage::LoginCabinet)
                    .placeholder("Choisir un cabinet")
                    .padding([10, 12])
                    .width(Length::Fill)
                    .style(style::dropdown(c))
                    .menu_style(style::dropdown_menu(c)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );
        if let Some(error) = &form.error {
            credentials = credentials.push(text(error.as_str()).color(c.danger));
        }
        if let Some(notice) = &form.notice {
            credentials = credentials.push(text(notice.as_str()).size(13).color(c.muted));
        }
        credentials = credentials.push(
            button(text("Se connecter").font(SEMIBOLD))
                .width(Length::Fill)
                .padding([12, 18])
                .style(style::primary_button(c))
                .on_press(AuthMessage::LoginSubmit),
        );
        body = body.push(card(c, "Connexion", credentials));
    }

    page(c, body)
}

// ───────────────────────────── Communs ─────────────────────────────

fn card<'a>(
    c: &'static Colors,
    title: &'a str,
    content: impl Into<Element<'a, AuthMessage>>,
) -> Element<'a, AuthMessage> {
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

/// Fond de page, contenu centré et défilant.
fn page<'a>(
    c: &'static Colors,
    body: impl Into<Element<'a, AuthMessage>>,
) -> Element<'a, AuthMessage> {
    container(
        scrollable(container(body).center_x(Length::Fill).padding([48, 24])).height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(style::filled(c.background))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled() -> SetupForm {
        let mut f = SetupForm::default();
        for (field, value) in [
            (SetupField::FamilyName, "Dupont"),
            (SetupField::Password, "motdepasse"),
            (SetupField::Confirm, "motdepasse"),
            (SetupField::City, "Lyon"),
        ] {
            f.set(field, value.into());
        }
        f
    }

    #[test]
    fn premier_demarrage_valide() {
        let result = filled().validate().unwrap();
        assert_eq!(result.practitioner.family_name, "Dupont");
        assert_eq!(result.cabinet.display_name(), "Lyon");
    }

    #[test]
    fn premier_demarrage_incomplet() {
        let mut f = filled();
        f.set(SetupField::Confirm, "autre chose".into());
        assert!(f.validate().is_err());
        let mut f = filled();
        f.set(SetupField::City, String::new());
        assert!(f.validate().unwrap_err().contains("cabinet"));
    }
}

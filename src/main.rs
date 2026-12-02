//! Point d'entrée d'Osteo.
//!
//! Ce fichier se contente de déclarer les modules et de lancer l'application.
//! Toute la logique vit dans `app.rs` (l'état et les messages) et dans `ui/`
//! (l'affichage).

// Sous Windows, une version de production ne doit pas ouvrir de console à
// côté de la fenêtre. `cfg_attr` n'applique l'attribut que si la condition est
// vraie : en mode debug (`cargo run`), la console reste pour lire les erreurs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod auth;
mod backup;
mod db;
mod import;
mod invoicing;
mod mail;
mod model;
mod pdf;
mod stats;
mod theme;
mod ui;
mod vim;
mod window_state;

use app::Osteo;

fn main() -> iced::Result {
    // `iced::application` prend trois fonctions :
    //   - comment créer l'état initial  (Osteo::new)
    //   - comment réagir à un message   (Osteo::update)
    //   - comment dessiner l'état       (Osteo::view)
    iced::application(Osteo::new, Osteo::update, Osteo::view)
        .title("Osteo")
        .theme(Osteo::theme)
        .subscription(Osteo::subscription)
        .window(window_settings())
        .run()
}

/// Identifiant de l'application pour le bureau Linux : doit correspondre au
/// nom du fichier `packaging/linux/osteo.desktop`.
#[cfg(target_os = "linux")]
const APP_ID: &str = "osteo";

/// La fenêtre : taille retenue au dernier lancement, taille minimale.
fn window_settings() -> iced::window::Settings {
    let state = window_state::WindowState::load(&window_state::path_next_to(&db::default_path()));
    iced::window::Settings {
        size: iced::Size::new(state.width, state.height),
        maximized: state.maximized,
        min_size: Some(iced::Size::new(
            window_state::MIN_WIDTH,
            window_state::MIN_HEIGHT,
        )),
        // On gère nous-mêmes la fermeture pour enregistrer avant de quitter.
        exit_on_close_request: false,
        // Icône de la fenêtre (Windows, X11). Sous Wayland, le bureau prend
        // l'icône du fichier `.desktop` dont le nom correspond à l'identifiant
        // ci-dessous (voir `packaging/linux/`).
        icon: iced::window::icon::from_file_data(include_bytes!("../assets/osteo.png"), None).ok(),
        #[cfg(target_os = "linux")]
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id: APP_ID.to_string(),
            ..Default::default()
        },
        ..Default::default()
    }
}

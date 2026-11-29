//! Point d'entrée d'Osteo.
//!
//! Ce fichier se contente de déclarer les modules et de lancer l'application.
//! Toute la logique vit dans `app.rs` (l'état et les messages) et dans `ui/`
//! (l'affichage).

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
        // On gère nous-mêmes la fermeture pour enregistrer avant de quitter.
        .exit_on_close_request(false)
        .window_size((1280.0, 800.0))
        // Police du thème « Néobrutaliste arrondi », intégrée au programme.
        .font(theme::FONTS[0])
        .font(theme::FONTS[1])
        .font(theme::FONTS[2])
        .run()
}

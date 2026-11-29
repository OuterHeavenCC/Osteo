//! Les notifications (« toasts ») affichées en haut à droite.
//!
//! Elles remplacent l'ancien bandeau pleine largeur. Une information
//! disparaît seule après `TOAST_LIFETIME` ; une erreur reste jusqu'à ce qu'on
//! clique sur sa croix.
//!
//! L'état (`Toasts`) ne lit jamais l'horloge : chaque opération reçoit
//! l'instant (`now`) en paramètre. L'application le prend avec
//! `Instant::now()` quand elle ajoute un message, et l'abonnement `ToastTick`
//! le fournit pour l'expiration. Les tests peuvent ainsi « avancer le temps »
//! en passant un instant futur, sans jamais attendre.

use std::time::{Duration, Instant};

use iced::widget::{Column, button, column, container, row, text};
use iced::{Alignment, Element, Length};

use super::style;
use crate::theme::Colors;

/// Durée d'affichage d'une information.
pub const TOAST_LIFETIME: Duration = Duration::from_secs(5);
/// Intervalle de la minuterie qui retire les informations expirées : une
/// information disparaît donc entre 5 et 5,5 secondes après son apparition.
pub const TOAST_TICK: Duration = Duration::from_millis(500);
/// Nombre maximal de notifications visibles à la fois.
pub const MAX_TOASTS: usize = 5;

/// Nature d'une notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    /// Confirmation d'une action : disparaît seule.
    Info,
    /// Échec ou refus : reste jusqu'à sa fermeture.
    Error,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub id: u64,
    pub kind: ToastKind,
    pub text: String,
    /// Moment d'apparition (remis à jour quand une information est répétée).
    pub shown_at: Instant,
}

/// La pile des notifications, de la plus ancienne à la plus récente.
#[derive(Debug, Default)]
pub struct Toasts {
    items: Vec<Toast>,
    next_id: u64,
}

impl Toasts {
    /// Ajoute un message. Un message identique (même nature, même texte) déjà
    /// affiché n'est pas répété : une information voit seulement son délai
    /// repartir de zéro. Au-delà de `MAX_TOASTS`, on retire d'abord la plus
    /// ancienne information, à défaut la plus ancienne erreur.
    pub fn push(&mut self, kind: ToastKind, text: impl Into<String>, now: Instant) {
        let text = text.into();
        if let Some(existing) = self
            .items
            .iter_mut()
            .find(|t| t.kind == kind && t.text == text)
        {
            if kind == ToastKind::Info {
                existing.shown_at = now;
            }
            return;
        }
        self.items.push(Toast {
            id: self.next_id,
            kind,
            text,
            shown_at: now,
        });
        self.next_id += 1;
        while self.items.len() > MAX_TOASTS {
            let oldest = self
                .items
                .iter()
                .position(|t| t.kind == ToastKind::Info)
                .unwrap_or(0);
            self.items.remove(oldest);
        }
    }

    /// Retire les informations affichées depuis au moins `TOAST_LIFETIME`.
    /// Les erreurs ne sont jamais retirées ici.
    pub fn expire(&mut self, now: Instant) {
        self.items.retain(|t| {
            t.kind == ToastKind::Error || now.saturating_duration_since(t.shown_at) < TOAST_LIFETIME
        });
    }

    /// Ferme une notification (sans effet si elle a déjà disparu).
    pub fn dismiss(&mut self, id: u64) {
        self.items.retain(|t| t.id != id);
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Vrai s'il y a au moins une information à faire expirer : c'est ce qui
    /// décide si la minuterie tourne.
    pub fn has_expiring(&self) -> bool {
        self.items.iter().any(|t| t.kind == ToastKind::Info)
    }

    pub fn items(&self) -> &[Toast] {
        &self.items
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Le calque des notifications, à poser par-dessus l'écran avec `stack!`.
/// Le conteneur n'a pas de fond : seules les cartes reçoivent les clics, le
/// reste de l'écran reste utilisable.
pub fn view<'a, M: Clone + 'a>(
    c: &'static Colors,
    toasts: &'a Toasts,
    on_close: impl Fn(u64) -> M,
) -> Element<'a, M> {
    let cards: Column<'a, M> = column(toasts.items().iter().map(|toast| {
        let color = match toast.kind {
            ToastKind::Info => c.accent_text,
            ToastKind::Error => c.danger,
        };
        container(
            row![
                text(toast.text.as_str()).color(color).width(Length::Fill),
                button(text("×").color(color))
                    .padding([0, 6])
                    .style(style::toast_close(c, toast.kind))
                    .on_press(on_close(toast.id)),
            ]
            .spacing(8)
            .align_y(Alignment::Start),
        )
        .padding([10, 12])
        .width(Length::Fill)
        .style(style::toast(c, toast.kind))
        .into()
    }))
    .spacing(8)
    .max_width(360);

    container(cards)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_right(Length::Fill)
        .align_top(Length::Fill)
        .padding(16)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn texts(toasts: &Toasts) -> Vec<&str> {
        toasts.items().iter().map(|t| t.text.as_str()).collect()
    }

    #[test]
    fn une_information_expire_apres_cinq_secondes() {
        let t0 = Instant::now();
        let mut toasts = Toasts::default();
        toasts.push(ToastKind::Info, "Cabinet enregistré.", t0);
        toasts.expire(t0 + secs(4));
        assert_eq!(texts(&toasts), ["Cabinet enregistré."]);
        toasts.expire(t0 + secs(5));
        assert!(toasts.is_empty());
    }

    #[test]
    fn expire_avec_un_instant_anterieur_ne_retire_rien() {
        let t0 = Instant::now() + secs(10);
        let mut toasts = Toasts::default();
        toasts.push(ToastKind::Info, "a", t0);
        toasts.expire(t0 - secs(3));
        assert_eq!(toasts.items().len(), 1);
    }

    #[test]
    fn has_expiring_seulement_avec_une_information() {
        let t0 = Instant::now();
        let mut toasts = Toasts::default();
        assert!(!toasts.has_expiring());
        toasts.push(ToastKind::Error, "e", t0);
        assert!(!toasts.has_expiring());
        toasts.push(ToastKind::Info, "i", t0);
        assert!(toasts.has_expiring());
    }

    #[test]
    fn une_erreur_ne_disparait_jamais_seule() {
        let t0 = Instant::now();
        let mut toasts = Toasts::default();
        toasts.push(ToastKind::Error, "Export impossible.", t0);
        toasts.expire(t0 + secs(3600));
        assert_eq!(texts(&toasts), ["Export impossible."]);
    }

    #[test]
    fn dismiss_ne_ferme_que_la_notification_visee() {
        let t0 = Instant::now();
        let mut toasts = Toasts::default();
        toasts.push(ToastKind::Error, "e", t0);
        toasts.push(ToastKind::Info, "i", t0);
        let error_id = toasts.items()[0].id;
        toasts.dismiss(999);
        assert_eq!(toasts.items().len(), 2);
        toasts.dismiss(error_id);
        assert_eq!(texts(&toasts), ["i"]);
    }

    #[test]
    fn les_messages_s_empilent_dans_l_ordre() {
        let t0 = Instant::now();
        let mut toasts = Toasts::default();
        toasts.push(ToastKind::Info, "premier", t0);
        toasts.push(ToastKind::Info, "second", t0 + secs(2));
        assert_eq!(texts(&toasts), ["premier", "second"]);
        toasts.expire(t0 + secs(5));
        assert_eq!(texts(&toasts), ["second"]);
        toasts.expire(t0 + secs(7));
        assert!(toasts.is_empty());
    }

    #[test]
    fn un_doublon_relance_le_delai_d_une_information() {
        let t0 = Instant::now();
        let mut toasts = Toasts::default();
        toasts.push(ToastKind::Info, "a", t0);
        toasts.push(ToastKind::Info, "a", t0 + secs(3));
        assert_eq!(toasts.items().len(), 1);
        toasts.expire(t0 + secs(7));
        assert_eq!(toasts.items().len(), 1);
        toasts.expire(t0 + secs(8));
        assert!(toasts.is_empty());
    }

    #[test]
    fn un_doublon_d_erreur_n_est_pas_repete() {
        let t0 = Instant::now();
        let mut toasts = Toasts::default();
        let id = {
            toasts.push(ToastKind::Error, "e", t0);
            toasts.items()[0].id
        };
        toasts.push(ToastKind::Error, "e", t0 + secs(2));
        assert_eq!(toasts.items().len(), 1);
        assert_eq!(toasts.items()[0].id, id);
    }

    #[test]
    fn meme_texte_de_nature_differente_n_est_pas_un_doublon() {
        let t0 = Instant::now();
        let mut toasts = Toasts::default();
        toasts.push(ToastKind::Info, "x", t0);
        toasts.push(ToastKind::Error, "x", t0);
        assert_eq!(toasts.items().len(), 2);
    }

    #[test]
    fn au_plus_cinq_notifications_les_informations_partent_d_abord() {
        let t0 = Instant::now();
        let mut toasts = Toasts::default();
        toasts.push(ToastKind::Info, "i1", t0);
        for n in 1..=4 {
            toasts.push(ToastKind::Error, format!("e{n}"), t0);
        }
        toasts.push(ToastKind::Info, "i2", t0);
        assert_eq!(texts(&toasts), ["e1", "e2", "e3", "e4", "i2"]);
    }

    #[test]
    fn au_plus_cinq_erreurs_la_plus_ancienne_part() {
        let t0 = Instant::now();
        let mut toasts = Toasts::default();
        for n in 1..=6 {
            toasts.push(ToastKind::Error, format!("e{n}"), t0);
        }
        assert_eq!(texts(&toasts), ["e2", "e3", "e4", "e5", "e6"]);
    }
}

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
//!
//! Animations (si `set_animated(true)`) : une notification entre en glissant
//! depuis la droite en apparaissant en fondu ; une notification qui expire ou
//! qu'on ferme n'est pas retirée tout de suite : elle reste dessinée le temps
//! de s'effacer et de se replier (`motion::TOAST`), et celles d'en dessous
//! remontent en douceur. Elle ne compte déjà plus (`items`, doublons,
//! maximum) : seul son dessin dure.

use std::time::{Duration, Instant};

use iced::widget::{Column, button, column, container, row, text};
use iced::{Alignment, Element, Length};

use super::motion::{self, ease_out};
use super::reveal::{Anchor, reveal};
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
    /// Moment de la première apparition (pour l'animation d'entrée).
    born: Instant,
    /// Moment où elle a commencé à s'effacer (expirée ou fermée).
    leaving: Option<Instant>,
}

impl Toast {
    fn is_live(&self) -> bool {
        self.leaving.is_none()
    }
}

/// La pile des notifications, de la plus ancienne à la plus récente.
#[derive(Debug, Default)]
pub struct Toasts {
    /// Toutes les notifications dessinées, y compris celles qui s'effacent.
    items: Vec<Toast>,
    next_id: u64,
    /// Animations actives (réglage du praticien) ; faux par défaut.
    animated: bool,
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
            .find(|t| t.is_live() && t.kind == kind && t.text == text)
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
            born: now,
            leaving: None,
        });
        self.next_id += 1;
        // Le maximum ne compte que les notifications vivantes ; celle qui
        // part en trop disparaît sans animation.
        while self.items.iter().filter(|t| t.is_live()).count() > MAX_TOASTS {
            let oldest = self
                .items
                .iter()
                .position(|t| t.is_live() && t.kind == ToastKind::Info)
                .or_else(|| self.items.iter().position(Toast::is_live))
                .unwrap_or(0);
            self.items.remove(oldest);
        }
    }

    /// Active ou coupe les animations. Couper retire tout de suite les
    /// notifications en train de s'effacer.
    pub fn set_animated(&mut self, on: bool) {
        self.animated = on;
        if !on {
            self.items.retain(Toast::is_live);
        }
    }

    /// Retire `t` : il commence à s'effacer (renvoie vrai : on le garde
    /// encore), ou disparaît tout de suite sans animation (faux).
    fn retire(animated: bool, t: &mut Toast, now: Instant) -> bool {
        if animated {
            t.leaving.get_or_insert(now);
        }
        animated
    }

    /// Oublie les notifications qui ont fini de s'effacer.
    pub fn purge(&mut self, now: Instant) {
        self.items.retain(|t| {
            t.leaving
                .is_none_or(|at| now.saturating_duration_since(at) < motion::TOAST)
        });
    }

    /// Une notification est-elle en train d'entrer ou de s'effacer ?
    pub fn is_animating(&self, now: Instant) -> bool {
        self.animated
            && self.items.iter().any(|t| {
                t.leaving.is_some() || now.saturating_duration_since(t.born) < motion::TOAST
            })
    }

    /// Retire les informations affichées depuis au moins `TOAST_LIFETIME`.
    /// Les erreurs ne sont jamais retirées ici.
    pub fn expire(&mut self, now: Instant) {
        let animated = self.animated;
        self.items.retain_mut(|t| {
            let expired = t.is_live()
                && t.kind == ToastKind::Info
                && now.saturating_duration_since(t.shown_at) >= TOAST_LIFETIME;
            !expired || Self::retire(animated, t, now)
        });
        self.purge(now);
    }

    /// Ferme une notification (sans effet si elle a déjà disparu).
    pub fn dismiss(&mut self, id: u64, now: Instant) {
        let animated = self.animated;
        self.items
            .retain_mut(|t| t.id != id || Self::retire(animated, t, now));
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Vrai s'il y a au moins une information à faire expirer : c'est ce qui
    /// décide si la minuterie tourne.
    pub fn has_expiring(&self) -> bool {
        self.items
            .iter()
            .any(|t| t.is_live() && t.kind == ToastKind::Info)
    }

    /// Les notifications affichées (sans celles qui s'effacent).
    #[cfg(test)]
    pub fn items(&self) -> Vec<&Toast> {
        self.items.iter().filter(|t| t.is_live()).collect()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.items.iter().all(|t| !t.is_live())
    }
}

/// Le calque des notifications, à poser par-dessus l'écran avec `stack!`.
/// Le conteneur n'a pas de fond : seules les cartes reçoivent les clics, le
/// reste de l'écran reste utilisable.
pub fn view<'a, M: Clone + 'a>(
    c: &'static Colors,
    toasts: &'a Toasts,
    on_close: impl Fn(u64) -> M,
    now: Instant,
) -> Element<'a, M> {
    let progress = |since: Instant| {
        let elapsed = now.saturating_duration_since(since).as_secs_f32();
        ease_out(elapsed / motion::TOAST.as_secs_f32())
    };
    let cards: Column<'a, M> = column(toasts.items.iter().map(|toast| {
        // Entrée : 0 → 1 ; sortie : 1 → 0. Sans animation, toujours 1.
        let (enter, stay) = if toasts.animated {
            (
                progress(toast.born),
                toast.leaving.map_or(1.0, |at| 1.0 - progress(at)),
            )
        } else {
            (1.0, 1.0)
        };
        let color = match toast.kind {
            ToastKind::Info => c.accent_text,
            ToastKind::Error => c.danger,
        };
        let card = container(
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
        .style(style::toast(c, toast.kind));
        // Fondu (entrée et sortie confondues) et glissement depuis la droite.
        let card = motion::fade(
            card,
            style::toast_colors(c, toast.kind).1,
            c.shape.radius_small,
            enter.min(stay),
        );
        let card = container(card).padding(iced::Padding {
            left: (1.0 - enter) * 24.0,
            // L'écart entre deux cartes est dans le dévoilement : il se
            // replie avec la carte qui part.
            bottom: 8.0,
            ..iced::Padding::ZERO
        });
        reveal(card, stay, Anchor::Top).into()
    }))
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

    fn animated() -> Toasts {
        let mut toasts = Toasts::default();
        toasts.set_animated(true);
        toasts
    }

    #[test]
    fn animee_une_information_expire_toujours_apres_cinq_secondes() {
        let t0 = Instant::now();
        let mut toasts = animated();
        toasts.push(ToastKind::Info, "Fiche enregistrée.", t0);
        assert!(toasts.is_animating(t0), "elle entre");
        toasts.expire(t0 + secs(4));
        assert_eq!(texts(&toasts), ["Fiche enregistrée."]);
        assert!(!toasts.is_animating(t0 + secs(4)));
        toasts.expire(t0 + secs(5));
        // Elle ne compte plus, mais s'efface encore un instant.
        assert!(toasts.is_empty());
        assert!(!toasts.has_expiring());
        assert!(toasts.is_animating(t0 + secs(5)));
        toasts.purge(t0 + secs(5) + motion::TOAST);
        assert!(!toasts.is_animating(t0 + secs(6)));
        assert!(toasts.items.is_empty(), "retirée pour de bon");
    }

    #[test]
    fn animee_la_croix_marche_des_l_entree() {
        let t0 = Instant::now();
        let mut toasts = animated();
        toasts.push(ToastKind::Error, "Échec.", t0);
        let id = toasts.items()[0].id;
        toasts.dismiss(id, t0 + Duration::from_millis(50));
        assert!(toasts.is_empty());
        // Une erreur ne s'efface jamais seule.
        toasts.push(ToastKind::Error, "Autre échec.", t0);
        toasts.expire(t0 + secs(60));
        assert_eq!(texts(&toasts), ["Autre échec."]);
    }

    #[test]
    fn animee_un_meme_message_peut_revenir_pendant_que_l_ancien_s_efface() {
        let t0 = Instant::now();
        let mut toasts = animated();
        toasts.push(ToastKind::Info, "a", t0);
        toasts.expire(t0 + secs(5));
        toasts.push(ToastKind::Info, "a", t0 + secs(5));
        assert_eq!(texts(&toasts), ["a"]);
    }

    #[test]
    fn couper_les_animations_retire_celles_qui_s_effacent() {
        let t0 = Instant::now();
        let mut toasts = animated();
        toasts.push(ToastKind::Info, "a", t0);
        toasts.expire(t0 + secs(5));
        toasts.set_animated(false);
        assert!(toasts.items.is_empty());
        assert!(!toasts.is_animating(t0 + secs(5)));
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
        toasts.dismiss(999, Instant::now());
        assert_eq!(toasts.items().len(), 2);
        toasts.dismiss(error_id, Instant::now());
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

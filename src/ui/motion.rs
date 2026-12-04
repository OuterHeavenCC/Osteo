//! Les animations de l'interface : courtes, interruptibles, désactivables.
//!
//! Tout le « temps » des animations vit ici. Les vues ne reçoivent que des
//! nombres déjà calculés (une progression `t` entre 0 et 1, une position) ;
//! elles ne savent rien des horloges.
//!
//! Comme pour les notifications (`ui::toast`), rien ici ne lit l'horloge :
//! chaque opération reçoit l'instant `now` en paramètre. Les tests peuvent
//! donc « avancer le temps » en passant un instant futur, sans attendre.
//!
//! La brique de base est le [`Tween`] : un nombre qui va d'une valeur à une
//! autre en un temps donné. Le relancer en cours de route le fait repartir
//! *de la valeur affichée*, jamais d'un saut : c'est ce qui rend toutes les
//! animations interruptibles (un clic pendant une animation la remplace).
//!
//! Avec le réglage « Animations : aucune », chaque changement est appliqué
//! avec une durée nulle : l'état final est atteint tout de suite et
//! [`Motion::is_animating`] reste toujours faux.

use std::time::{Duration, Instant};

use iced::{Color, Element};

use crate::app::Page;
use crate::theme::{self, Colors, Look};

/// Survol, surlignage : très court.
pub const QUICK: Duration = Duration::from_millis(160);
/// Pastille du rail, menu du praticien, fenêtres, groupes de drapeaux.
pub const NORMAL: Duration = Duration::from_millis(200);
/// Entrée et sortie des notifications.
pub const TOAST: Duration = Duration::from_millis(220);
/// Fondu d'un thème à l'autre.
pub const THEME: Duration = Duration::from_millis(300);

/// Courbe de décélération (« ease out cubic ») : départ vif, arrivée douce,
/// sans rebond. `t` et le résultat sont entre 0 et 1.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Interpolation linéaire entre `a` et `b`.
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

// ───────────────────────────── Tween ─────────────────────────────

/// Un nombre animé : de `from` à `to`, à partir de `start`, en `duration`.
#[derive(Debug, Clone, Copy)]
pub struct Tween {
    from: f32,
    to: f32,
    start: Instant,
    duration: Duration,
}

impl Tween {
    /// Un nombre immobile, déjà à sa valeur.
    pub fn new(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: Instant::now(),
            duration: Duration::ZERO,
        }
    }

    /// La valeur visée (celle qui restera à la fin).
    pub fn target(&self) -> f32 {
        self.to
    }

    /// Progression brute (0 → 1) à l'instant `now`.
    fn progress(&self, now: Instant) -> f32 {
        if self.duration.is_zero() {
            return 1.0;
        }
        let elapsed = now.saturating_duration_since(self.start);
        (elapsed.as_secs_f32() / self.duration.as_secs_f32()).min(1.0)
    }

    /// La valeur affichée à l'instant `now`.
    pub fn value(&self, now: Instant) -> f32 {
        lerp(self.from, self.to, ease_out(self.progress(now)))
    }

    /// En mouvement à l'instant `now` ?
    pub fn is_animating(&self, now: Instant) -> bool {
        self.from != self.to && self.progress(now) < 1.0
    }

    /// Part vers `to` depuis la valeur affichée. Viser la valeur déjà visée
    /// ne relance rien (l'animation en cours continue).
    pub fn go(&mut self, to: f32, now: Instant, duration: Duration) {
        if to == self.to {
            return;
        }
        self.from = self.value(now);
        self.to = to;
        self.start = now;
        self.duration = duration;
    }

    /// Saute directement à `value`, sans animation.
    pub fn snap(&mut self, value: f32) {
        self.from = value;
        self.to = value;
        self.duration = Duration::ZERO;
    }
}

impl Default for Tween {
    fn default() -> Self {
        Self::new(0.0)
    }
}

/// Booléen → valeur visée (1 = ouvert / visible, 0 = fermé / caché).
fn one_if(on: bool) -> f32 {
    if on { 1.0 } else { 0.0 }
}

// ───────────────────────────── Thème ─────────────────────────────

/// Un fondu en cours d'une palette (celle qui était affichée) vers un thème.
#[derive(Debug, Clone, Copy)]
struct ThemeFade {
    from: &'static Colors,
    to: Look,
    progress: Tween,
}

// ───────────────────────────── Motion ─────────────────────────────

/// L'état de toutes les animations de l'application.
#[derive(Debug, Clone)]
pub struct Motion {
    enabled: bool,
    /// Pastille du rail : position (index de la page dans `Page::ALL`).
    rail: Tween,
    /// Fond de survol de chaque icône du rail (même ordre que `Page::ALL`).
    rail_hover: Vec<Tween>,
    /// Menu du praticien : 0 fermé, 1 ouvert.
    user_menu: Tween,
    /// Surlignage de la recherche : index de la ligne surlignée.
    search: Tween,
    /// Fenêtre modale : 0 à l'ouverture, 1 une fois entrée.
    dialog: Tween,
    theme: Option<ThemeFade>,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            enabled: true,
            rail: Tween::new(0.0),
            rail_hover: vec![Tween::new(0.0); Page::ALL.len()],
            user_menu: Tween::new(0.0),
            search: Tween::new(0.0),
            dialog: Tween::new(1.0),
            theme: None,
        }
    }
}

impl Motion {
    /// Les animations sont-elles actives (réglage du praticien) ?
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Applique le réglage du praticien. Couper termine tout de suite les
    /// animations en cours.
    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
        if !on {
            self.reset();
        }
    }

    /// La durée à utiliser : nulle quand les animations sont coupées.
    fn duration(&self, normal: Duration) -> Duration {
        if self.enabled { normal } else { Duration::ZERO }
    }

    /// Une animation est-elle en cours ? (pilote l'horloge des images : au
    /// repos, l'application ne redessine rien.)
    pub fn is_animating(&self, now: Instant) -> bool {
        self.rail.is_animating(now)
            || self.rail_hover.iter().any(|t| t.is_animating(now))
            || self.user_menu.is_animating(now)
            || self.search.is_animating(now)
            || self.dialog.is_animating(now)
            || self.theme.is_some()
    }

    /// Termine tout : chaque élément saute à son état final (verrouillage,
    /// animations coupées).
    pub fn reset(&mut self) {
        for t in std::iter::once(&mut self.rail)
            .chain(self.rail_hover.iter_mut())
            .chain([&mut self.user_menu, &mut self.search, &mut self.dialog])
        {
            let target = t.target();
            t.snap(target);
        }
        self.theme = None;
    }

    // ── Rail ──

    fn page_index(page: Page) -> usize {
        Page::ALL.iter().position(|p| *p == page).unwrap_or(0)
    }

    /// La page active change : la pastille glisse vers elle.
    pub fn navigate(&mut self, to: Page, now: Instant) {
        let d = self.duration(NORMAL);
        self.rail.go(Self::page_index(to) as f32, now, d);
    }

    /// Place la pastille sans animation (ouverture de session).
    pub fn place_rail(&mut self, page: Page) {
        self.rail.snap(Self::page_index(page) as f32);
    }

    /// Position de la pastille, en nombre d'éléments depuis le haut.
    pub fn rail_position(&self, now: Instant) -> f32 {
        self.rail.value(now)
    }

    /// Le pointeur entre sur une icône (`Some`) ou quitte le rail (`None`).
    pub fn rail_hover(&mut self, page: Option<Page>, now: Instant) {
        let d = self.duration(QUICK);
        let hovered = page.map(Self::page_index);
        for (i, t) in self.rail_hover.iter_mut().enumerate() {
            t.go(one_if(hovered == Some(i)), now, d);
        }
    }

    /// Intensité du survol de chaque icône (même ordre que `Page::ALL`).
    pub fn rail_hover_levels(&self, now: Instant) -> Vec<f32> {
        self.rail_hover.iter().map(|t| t.value(now)).collect()
    }

    // ── Menu du praticien ──

    pub fn user_menu(&mut self, open: bool, now: Instant) {
        let d = self.duration(NORMAL);
        self.user_menu.go(one_if(open), now, d);
    }

    /// Ouverture du menu (0 → 1).
    pub fn user_menu_progress(&self, now: Instant) -> f32 {
        self.user_menu.value(now)
    }

    /// Le menu doit-il être dessiné ? Oui s'il est ouvert, et aussi pendant
    /// qu'il se referme.
    pub fn user_menu_visible(&self, open: bool, now: Instant) -> bool {
        open || self.user_menu.value(now) > 0.0
    }

    // ── Recherche ──

    /// La ligne surlignée change (flèches ↑/↓).
    pub fn search_highlight(&mut self, index: usize, now: Instant) {
        let d = self.duration(QUICK);
        self.search.go(index as f32, now, d);
    }

    /// Place le surlignage sans animation (nouvelle recherche).
    pub fn place_search(&mut self, index: usize) {
        self.search.snap(index as f32);
    }

    /// Position affichée du surlignage, en lignes.
    pub fn search_position(&self, now: Instant) -> f32 {
        self.search.value(now)
    }

    // ── Fenêtres modales ──

    /// Une fenêtre vient de s'ouvrir.
    pub fn dialog_opened(&mut self, now: Instant) {
        let d = self.duration(NORMAL);
        self.dialog.snap(0.0);
        self.dialog.go(1.0, now, d);
    }

    pub fn dialog_progress(&self, now: Instant) -> f32 {
        self.dialog.value(now)
    }

    // ── Thème ──

    /// Lance un fondu de la palette `displayed` (celle à l'écran) vers `to`.
    pub fn theme(&mut self, displayed: &'static Colors, to: Look, now: Instant) {
        if !self.enabled || std::ptr::eq(displayed, to.colors()) {
            self.theme = None;
            return;
        }
        let mut progress = Tween::new(0.0);
        progress.go(1.0, now, THEME);
        self.theme = Some(ThemeFade {
            from: displayed,
            to,
            progress,
        });
    }

    /// Les couleurs à afficher : celles du fondu en cours, sinon celles du
    /// thème `settled`.
    pub fn palette(&self, settled: Look, now: Instant) -> &'static Colors {
        let Some(fade) = &self.theme else {
            return settled.colors();
        };
        let t = fade.progress.value(now);
        let step = (t * f32::from(theme::THEME_STEPS)).round() as u8;
        if step >= theme::THEME_STEPS {
            return fade.to.colors();
        }
        theme::blended(fade.from, fade.to, step).unwrap_or_else(|| fade.to.colors())
    }

    /// Termine le fondu de thème s'il est arrivé au bout. Renvoie vrai si un
    /// fondu vient de se terminer.
    pub fn finish_theme(&mut self, now: Instant) -> bool {
        if self
            .theme
            .is_some_and(|fade| !fade.progress.is_animating(now))
        {
            self.theme = None;
            return true;
        }
        false
    }
}

// ───────────────────────────── Vues ─────────────────────────────

/// Fondu d'apparition : pose sur `content` un voile de la couleur `cover`
/// (sa couleur de fond) dont l'opacité vaut `1 − t`. À `t = 1` le voile est
/// transparent.
///
/// Iced 0.14 ne sait pas rendre un conteneur semi-transparent : ce voile en
/// tient lieu (voir `ui::reveal::Veil`). Il recouvre exactement le contenu,
/// ne change pas sa taille, et laisse passer clics et survol. La structure
/// est la même quelle que soit `t`, pour qu'Iced garde l'état du contenu
/// (focus, défilement) d'une image à l'autre.
pub fn fade<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    cover: Color,
    radius: f32,
    t: f32,
) -> Element<'a, M> {
    let alpha = (1.0 - t).clamp(0.0, 1.0) * cover.a;
    super::reveal::veil(content, Color { a: alpha, ..cover }, radius).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeName;

    fn look(theme: ThemeName) -> Look {
        Look::new(theme, None)
    }

    fn later(now: Instant, ms: u64) -> Instant {
        now + Duration::from_millis(ms)
    }

    #[test]
    fn un_tween_arrive_a_sa_cible_et_s_arrete() {
        let now = Instant::now();
        let mut t = Tween::new(0.0);
        t.go(1.0, now, NORMAL);
        assert!(t.is_animating(now));
        let mid = t.value(later(now, 100));
        assert!(mid > 0.0 && mid < 1.0);
        assert_eq!(t.value(later(now, 200)), 1.0);
        assert!(!t.is_animating(later(now, 200)));
    }

    #[test]
    fn une_interruption_repart_de_la_valeur_affichee() {
        let now = Instant::now();
        let mut t = Tween::new(0.0);
        t.go(4.0, now, NORMAL);
        let then = later(now, 80);
        let shown = t.value(then);
        t.go(1.0, then, NORMAL);
        assert!((t.value(then) - shown).abs() < 1e-5, "pas de saut");
        assert_eq!(t.value(later(then, 200)), 1.0);
    }

    #[test]
    fn viser_la_meme_cible_ne_relance_rien() {
        let now = Instant::now();
        let mut t = Tween::new(0.0);
        t.go(1.0, now, NORMAL);
        t.go(1.0, later(now, 150), NORMAL);
        assert!(!t.is_animating(later(now, 200)));
    }

    #[test]
    fn les_durees_restent_courtes() {
        for d in [QUICK, NORMAL, TOAST] {
            assert!(d >= Duration::from_millis(120) && d <= Duration::from_millis(250));
        }
        assert!(THEME <= Duration::from_millis(400));
    }

    #[test]
    fn navigation_animee_puis_au_repos() {
        let now = Instant::now();
        let mut m = Motion::default();
        m.navigate(Page::ALL[2], now);
        assert!(m.is_animating(now));
        let p = m.rail_position(later(now, 50));
        assert!(p > 0.0 && p < 2.0);
        assert!(!m.is_animating(later(now, 250)));
        assert_eq!(m.rail_position(later(now, 250)), 2.0);
    }

    #[test]
    fn sans_animation_tout_est_immediat() {
        let now = Instant::now();
        let mut m = Motion::default();
        m.set_enabled(false);
        m.navigate(Page::ALL[3], now);
        m.user_menu(true, now);
        m.rail_hover(Some(Page::ALL[1]), now);
        m.search_highlight(5, now);
        m.dialog_opened(now);
        m.theme(ThemeName::Clair.colors(), look(ThemeName::Sombre), now);
        assert!(!m.is_animating(now));
        assert_eq!(m.rail_position(now), 3.0);
        assert_eq!(m.user_menu_progress(now), 1.0);
        assert_eq!(m.search_position(now), 5.0);
        assert_eq!(m.dialog_progress(now), 1.0);
        assert!(std::ptr::eq(
            m.palette(look(ThemeName::Sombre), now),
            ThemeName::Sombre.colors()
        ));
    }

    #[test]
    fn reset_termine_tout() {
        let now = Instant::now();
        let mut m = Motion::default();
        m.navigate(Page::ALL[2], now);
        m.user_menu(true, now);
        m.theme(ThemeName::Clair.colors(), look(ThemeName::Sombre), now);
        m.reset();
        assert!(!m.is_animating(now));
        assert_eq!(m.rail_position(now), 2.0);
        assert_eq!(m.user_menu_progress(now), 1.0);
    }

    #[test]
    fn le_menu_reste_dessine_pendant_sa_fermeture() {
        let now = Instant::now();
        let mut m = Motion::default();
        m.user_menu(true, now);
        let closing = later(now, 300);
        m.user_menu(false, closing);
        assert!(m.user_menu_visible(false, later(closing, 50)));
        assert!(!m.user_menu_visible(false, later(closing, 300)));
    }

    #[test]
    fn fermer_le_menu_pendant_son_ouverture_repart_sans_saut() {
        let now = Instant::now();
        let mut m = Motion::default();
        m.user_menu(true, now);
        let click = later(now, 60);
        let shown = m.user_menu_progress(click);
        m.user_menu(false, click);
        assert!((m.user_menu_progress(click) - shown).abs() < 1e-5);
    }

    #[test]
    fn le_fondu_de_theme_finit_sur_la_palette_exacte() {
        let now = Instant::now();
        let mut m = Motion::default();
        m.theme(ThemeName::Clair.colors(), look(ThemeName::Sombre), now);
        let mid = m.palette(look(ThemeName::Sombre), later(now, 100));
        assert!(!std::ptr::eq(mid, ThemeName::Sombre.colors()));
        assert!(!std::ptr::eq(mid, ThemeName::Clair.colors()));
        let end = later(now, 400);
        assert!(m.finish_theme(end));
        assert!(std::ptr::eq(
            m.palette(look(ThemeName::Sombre), end),
            ThemeName::Sombre.colors()
        ));
        assert!(!m.is_animating(end));
    }

    #[test]
    fn un_fondu_interrompu_repart_des_couleurs_affichees() {
        let now = Instant::now();
        let mut m = Motion::default();
        m.theme(ThemeName::Clair.colors(), look(ThemeName::Sombre), now);
        let then = later(now, 120);
        let shown = m.palette(look(ThemeName::Sombre), then);
        m.theme(shown, look(ThemeName::Dracula), then);
        assert!(std::ptr::eq(
            m.palette(look(ThemeName::Dracula), then),
            shown
        ));
    }
}

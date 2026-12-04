//! Le pont entre le moteur Vim (`crate::vim`, pur) et le `text_editor`
//! d'Iced : traduction des touches, application d'un `Effect` au contenu,
//! construction des zones de texte et indicateur de mode.
//!
//! Quand l'option est active, **toutes** les touches d'une zone qui a le
//! focus passent par `update` (`Binding::Custom`), même en Insertion : la
//! closure `key_binding` est construite par la vue, et si elle choisissait
//! selon le mode, deux touches tapées dans la même image seraient lues avec
//! un mode périmé (research.md R1). Tab et Échap ne sont pas pris : ils
//! gardent leur rôle global (`ui::focus`, `Message::Escape`).

use std::ops::Range;
use std::sync::Arc;

use iced::advanced::layout::{self, Layout};
use iced::advanced::text::Highlighter;
use iced::advanced::text::highlighter::Format;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, renderer};
use iced::keyboard::{Key, key::Named};
use iced::widget::text_editor::{
    self as te, Action, Binding, Content, Cursor, Edit, KeyPress, Motion, Position, Status,
    TextEditor,
};
use iced::widget::{text, text_editor as editor};
use iced::{
    Color, Element, Event, Font, Length, Padding, Pixels, Rectangle, Renderer, Size, Theme,
};

use super::style;
use crate::theme::{Colors, SEMIBOLD};
use crate::vim::{Effect, Mode, VimKey, VimTarget, VimView};

/// Traduit une touche du clavier. `None` : la touche n'est pas pour Vim
/// (Tab, Échap, touche morte seule, modificateur…).
pub fn key_from_press(press: &KeyPress) -> Option<VimKey> {
    let modifiers = press.modifiers;
    // Ctrl seul (AltGr peut se présenter comme Ctrl+Alt : c'est un caractère).
    if modifiers.control() && !modifiers.alt() {
        // Ctrl K est le raccourci de la recherche de patients, pas de Vim.
        if press.key.to_latin(press.physical_key) == Some('k') {
            return None;
        }
        return press
            .key
            .to_latin(press.physical_key)
            .map(|c| VimKey::Ctrl(c.to_ascii_lowercase()));
    }
    if let Key::Named(named) = press.key.as_ref() {
        let key = match named {
            Named::Escape | Named::Tab => return None,
            Named::Enter => Some(VimKey::Enter),
            Named::Backspace => Some(VimKey::Backspace),
            Named::Delete => Some(VimKey::Delete),
            Named::ArrowLeft => Some(VimKey::Left),
            Named::ArrowRight => Some(VimKey::Right),
            Named::ArrowUp => Some(VimKey::Up),
            Named::ArrowDown => Some(VimKey::Down),
            Named::Home => Some(VimKey::Home),
            Named::End => Some(VimKey::End),
            _ => None,
        };
        if key.is_some() {
            return key;
        }
    }
    // Le caractère réellement produit : AZERTY, Maj, AltGr et touches
    // mortes déjà appliqués (« ^ » arrive après la touche morte + espace).
    let c = press.text.as_deref()?.chars().find(|c| !c.is_control())?;
    Some(VimKey::Char(c))
}

/// Le texte d'un contenu, lignes jointes par `\n` (même si le texte venait
/// avec des `\r\n`) : c'est sur lui que travaille le moteur.
pub fn content_text(content: &Content) -> String {
    let lines: Vec<String> = content.lines().map(|l| l.text.into_owned()).collect();
    lines.join("\n")
}

/// Position d'Iced (ligne, colonne en octets) → décalage dans le texte.
fn offset(s: &str, p: Position) -> usize {
    crate::vim::offset(s, p.line, p.column)
}

/// Décalage → position d'Iced.
fn position(s: &str, i: usize) -> Position {
    let (line, column) = crate::vim::position(s, i);
    Position { line, column }
}

/// Le curseur et la sélection du contenu, en décalages.
pub fn cursor_of(content: &Content, s: &str) -> (usize, Option<usize>) {
    let cursor = content.cursor();
    let at = offset(s, cursor.position);
    let selection = cursor.selection.map(|p| offset(s, p)).filter(|&p| p != at);
    (at, selection)
}

/// Place le curseur, sans sélection ou avec l'ancre donnée.
fn place(content: &mut Content, s: &str, cursor: usize, selection: Option<usize>) {
    let at = position(s, cursor);
    let anchor = selection.map_or(at, |a| position(s, a));
    // `move_to` sans sélection garderait l'ancienne : on en pose toujours une,
    // vide au besoin.
    content.move_to(Cursor {
        position: at,
        selection: Some(anchor),
    });
    // Mais une sélection vide n'est pas « aucune sélection » : Iced dessine
    // alors un surlignage vide au lieu de la barre du curseur, qui
    // disparaît (défaut de la spec 018, corrigé par la 019). Un déplacement
    // avec une sélection l'efface et laisse le curseur à son début, ici `at`.
    if anchor == at {
        content.perform(Action::Move(Motion::Left));
    }
}

/// Applique un `Effect` du moteur au contenu d'Iced.
pub fn apply(effect: &Effect, content: &mut Content) {
    if let Some((range, with)) = &effect.edit {
        let s = content_text(content);
        let start = range.start.min(s.len());
        let end = range.end.min(s.len());
        // On sélectionne la plage puis on la remplace d'un coup.
        place(content, &s, end, Some(start));
        if with.is_empty() {
            if start != end {
                content.perform(Action::Edit(Edit::Delete));
            }
        } else {
            content.perform(Action::Edit(Edit::Paste(Arc::new(with.clone()))));
        }
    }
    let s = content_text(content);
    place(
        content,
        &s,
        effect.cursor.min(s.len()),
        effect.selection.map(|a| a.min(s.len())),
    );
}

// ─────────────────────────── Curseur « bloc » (spec 019) ───────────────────────────
//
// Le `text_editor` d'Iced ne dessine qu'une barre ou des rectangles de
// sélection. Le bloc du mode Normal combine les deux moyens publics :
// - le rectangle : la sélection d'un caractère (posée par `apply`), peinte en
//   couleur du texte (`style::editor_with_block`) ;
// - la lettre inversée : ce colorieur la repeint en couleur du fond. Iced
//   dessine le texte au-dessus des rectangles : on obtient l'inversion d'un
//   terminal.

/// Réglages du colorieur : la lettre à repeindre (ligne, plage d'octets dans
/// la ligne, couleur, gras), et une révision qui change à chaque touche pour
/// forcer un nouveau coloriage après une modification faite hors du widget.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockSettings {
    pub block: Option<(usize, Range<usize>, Color, bool)>,
    pub revision: u64,
}

/// Le colorieur du curseur : il ne colore qu'un caractère, sur une ligne.
pub struct BlockCursor {
    settings: BlockSettings,
    /// La prochaine ligne que le widget va nous donner.
    current: usize,
}

impl Highlighter for BlockCursor {
    type Settings = BlockSettings;
    type Highlight = (Color, bool);
    type Iterator<'a> = std::option::IntoIter<(Range<usize>, (Color, bool))>;

    fn new(settings: &Self::Settings) -> Self {
        Self {
            settings: settings.clone(),
            current: 0,
        }
    }

    fn update(&mut self, settings: &Self::Settings) {
        self.settings = settings.clone();
        // Le bloc a bougé ou le texte a changé : on recolore tout.
        self.current = 0;
    }

    fn change_line(&mut self, line: usize) {
        self.current = self.current.min(line);
    }

    fn highlight_line(&mut self, _line: &str) -> Self::Iterator<'_> {
        let index = self.current;
        self.current += 1;
        self.settings
            .block
            .as_ref()
            .filter(|block| block.0 == index)
            .map(|block| (block.1.clone(), (block.2, block.3)))
            .into_iter()
    }

    fn current_line(&self) -> usize {
        self.current
    }
}

/// La lettre colorée devient un `Format` (pointeur de fonction : pas de
/// capture, la couleur voyage dans la « highlight » elle-même).
fn block_format(highlight: &(Color, bool), _theme: &Theme) -> Format<Font> {
    Format {
        color: Some(highlight.0),
        font: highlight.1.then_some(SEMIBOLD),
    }
}

/// La plage d'octets du caractère à `(line, column)`, s'il y en a un.
fn char_range(content: &Content, line: usize, column: usize) -> Option<Range<usize>> {
    let line_text = content.line(line)?.text;
    let c = line_text.get(column..)?.chars().next()?;
    Some(column..column + c.len_utf8())
}

/// Ce que le colorieur doit peindre dans la zone `target`.
///
/// - Normal : la lettre sous le bloc, en couleur du fond, seulement si le
///   contenu a bien la sélection d'un caractère (sinon la lettre serait
///   peinte en couleur du fond… sur le fond).
/// - Visuel : la lettre de l'extrémité mobile, en couleur d'accent et en gras.
/// - Sinon : rien.
pub fn block_settings(
    c: &'static Colors,
    content: &Content,
    view: &VimView,
    target: VimTarget,
) -> BlockSettings {
    let block = if view.enabled && view.active == Some(target) {
        match view.mode {
            Mode::Normal => {
                let cursor = content.cursor();
                let p = cursor.position;
                char_range(content, p.line, p.column)
                    .filter(|r| {
                        cursor.selection
                            == Some(Position {
                                line: p.line,
                                column: r.end,
                            })
                    })
                    .map(|r| (p.line, r, c.surface, false))
            }
            Mode::Visual | Mode::VisualLine => view.cursor.and_then(|at| {
                let s = content_text(content);
                let p = position(&s, at.min(s.len()));
                char_range(content, p.line, p.column).map(|r| (p.line, r, c.accent_text, true))
            }),
            Mode::Insert => None,
        }
    } else {
        None
    };
    BlockSettings {
        block,
        // Option désactivée : des réglages fixes, donc jamais de coloriage.
        revision: if view.enabled { view.revision } else { 0 },
    }
}

/// Une zone de texte multiligne, avec le mode Vim si l'option est active.
/// Option désactivée : `text_editor(content).on_action(…)` avec le style
/// habituel (le colorieur ne colore alors rien).
pub fn vim_editor<'a, M: Clone + 'a>(
    c: &'static Colors,
    content: &'a Content,
    view: &VimView,
    target: VimTarget,
    id: Option<iced::widget::Id>,
    on_action: impl Fn(Action) -> M + 'a,
    on_key: impl Fn(VimKey) -> M + 'a,
) -> VimZone<'a, M> {
    let settings = block_settings(c, content, view, target);
    // Le bloc (sélection en couleur du texte) seulement en Normal.
    let block = view.mode == Mode::Normal && settings.block.is_some();
    // `id` n'existe qu'avant `highlight_with` dans Iced.
    let mut zone = editor(content);
    if let Some(id) = id {
        zone = zone.id(id);
    }
    let zone = zone
        .highlight_with::<BlockCursor>(settings, block_format)
        .on_action(on_action)
        .style(style::editor_with_block(c, block));
    if !view.enabled {
        return VimZone {
            inner: zone,
            on_blur: None,
        };
    }
    let on_blur = Some(on_key(VimKey::FocusLost));
    let inner = zone.key_binding(move |press| {
        if !matches!(press.status, Status::Focused { .. }) {
            return None;
        }
        key_from_press(&press).map(|key| Binding::Custom(on_key(key)))
    });
    VimZone { inner, on_blur }
}

/// Une zone de texte qui signale la perte du focus (clic ailleurs) : le mode
/// Vim oublie alors la zone, et sa lettre n'est plus repeinte. Elle est
/// « transparente » : même étiquette, même état et mêmes enfants que le
/// `text_editor`, donc l'arbre des widgets garde sa forme.
pub struct VimZone<'a, M> {
    inner: TextEditor<'a, BlockCursor, M>,
    on_blur: Option<M>,
}

impl<M> VimZone<'_, M> {
    pub fn placeholder(mut self, placeholder: &'static str) -> Self {
        self.inner = self.inner.placeholder(placeholder);
        self
    }

    pub fn min_height(mut self, height: impl Into<Pixels>) -> Self {
        self.inner = self.inner.min_height(height);
        self
    }

    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.inner = self.inner.padding(padding);
        self
    }
}

/// La zone a-t-elle le focus clavier ?
fn is_focused(tree: &Tree) -> bool {
    tree.state
        .downcast_ref::<te::State<BlockCursor>>()
        .is_focused()
}

impl<'a, M: Clone + 'a> Widget<M, Theme, Renderer> for VimZone<'a, M> {
    fn size(&self) -> Size<Length> {
        Widget::<M, Theme, Renderer>::size(&self.inner)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.inner.layout(tree, renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.inner
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn tag(&self) -> tree::Tag {
        Widget::<M, Theme, Renderer>::tag(&self.inner)
    }

    fn state(&self) -> tree::State {
        Widget::<M, Theme, Renderer>::state(&self.inner)
    }

    fn children(&self) -> Vec<Tree> {
        Widget::<M, Theme, Renderer>::children(&self.inner)
    }

    fn diff(&self, tree: &mut Tree) {
        Widget::<M, Theme, Renderer>::diff(&self.inner, tree);
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.inner.operate(tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let was_focused = is_focused(tree);
        self.inner.update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        if was_focused
            && !is_focused(tree)
            && let Some(message) = &self.on_blur
        {
            shell.publish(message.clone());
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.inner
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }
}

impl<'a, M: Clone + 'a> From<VimZone<'a, M>> for Element<'a, M> {
    fn from(zone: VimZone<'a, M>) -> Self {
        Element::new(zone)
    }
}

/// L'indicateur de mode de la zone `target` : vide si elle n'est pas la
/// zone active. C'est toujours un `text`, pour ne pas changer la forme de
/// l'arbre des widgets (Iced y range le focus).
pub fn mode_indicator<'a, M: 'a>(
    c: &'static Colors,
    view: &VimView,
    target: VimTarget,
) -> Element<'a, M> {
    let label = if view.enabled && view.active == Some(target) {
        format!("{} {}", view.mode.label(), view.pending)
            .trim_end()
            .to_string()
    } else {
        String::new()
    };
    // Paires déjà vérifiées par `chaque_theme_est_lisible` : texte
    // secondaire ou d'accent sur carte.
    let color = match view.mode {
        Mode::Normal => c.muted,
        _ => c.accent_text,
    };
    text(label).size(11).font(SEMIBOLD).color(color).into()
}

/// Une action d'édition (frappe, collage par l'IME) venue du widget alors
/// que le mode Vim est actif : acceptée seulement en Insertion dans cette zone.
pub fn accepts_widget_edit(view: &VimView, target: VimTarget) -> bool {
    !view.enabled || (view.active == Some(target) && view.mode == Mode::Insert)
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::Modifiers;
    use iced::keyboard::key::{Code, Physical};

    fn with_text(s: &str) -> Content {
        Content::with_text(s)
    }

    /// Spike (research.md R2) : sélectionner une plage puis coller la remplace.
    #[test]
    fn coller_sur_une_selection_la_remplace() {
        let mut content = with_text("un deux trois");
        content.move_to(Cursor {
            position: Position { line: 0, column: 3 },
            selection: Some(Position { line: 0, column: 7 }),
        });
        content.perform(Action::Edit(Edit::Paste(Arc::new("X".into()))));
        assert_eq!(content.text(), "un X trois");
    }

    /// Spike (research.md R2) : une sélection vide remplace bien l'ancienne.
    #[test]
    fn une_selection_vide_efface_la_precedente() {
        let mut content = with_text("un deux trois");
        content.move_to(Cursor {
            position: Position { line: 0, column: 3 },
            selection: Some(Position { line: 0, column: 7 }),
        });
        let s = content_text(&content);
        place(&mut content, &s, 0, None);
        // Pas de sélection du tout : c'est ce qui fait dessiner la barre.
        assert_eq!(content.cursor().selection, None);
        assert_eq!(content.cursor().position, Position { line: 0, column: 0 });
        content.perform(Action::Edit(Edit::Insert('X')));
        assert_eq!(content.text(), "Xun deux trois");
        assert_eq!(cursor_of(&content, &content_text(&content)), (1, None));
    }

    /// Spec 019 : après chaque forme d'`Effect` sans sélection, le contenu
    /// n'a vraiment aucune sélection, sinon Iced n'affiche pas le curseur.
    #[test]
    fn appliquer_un_effet_sans_selection_laisse_la_barre() {
        let cases = [
            // Insertion, suppression, simple déplacement.
            (Some((1..1, "X".to_string())), 2),
            (Some((0..2, String::new())), 0),
            (None, 3),
        ];
        for (edit, cursor) in cases {
            let mut content = with_text("abcd");
            // Une sélection préalable, qui doit disparaître.
            content.move_to(Cursor {
                position: Position { line: 0, column: 3 },
                selection: Some(Position { line: 0, column: 1 }),
            });
            apply(
                &Effect {
                    edit,
                    cursor,
                    ..Effect::default()
                },
                &mut content,
            );
            assert_eq!(content.cursor().selection, None, "curseur {cursor}");
            assert_eq!(content.cursor().position.column, cursor);
        }
    }

    #[test]
    fn appliquer_un_effet() {
        let mut content = with_text("ab\ncd");
        let effect = Effect {
            edit: Some((1..4, "X".into())),
            cursor: 1,
            ..Effect::default()
        };
        apply(&effect, &mut content);
        assert_eq!(content.text(), "aXd");
        assert_eq!(cursor_of(&content, "aXd"), (1, None));
        // Insertion pure, puis suppression pure.
        apply(
            &Effect {
                edit: Some((3..3, "\nef".into())),
                cursor: 4,
                ..Effect::default()
            },
            &mut content,
        );
        assert_eq!(content.text(), "aXd\nef");
        assert_eq!(content.cursor().position, Position { line: 1, column: 0 });
        apply(
            &Effect {
                edit: Some((0..2, String::new())),
                cursor: 0,
                ..Effect::default()
            },
            &mut content,
        );
        assert_eq!(content.text(), "d\nef");
        // Une sélection à afficher (mode Visuel).
        apply(
            &Effect {
                cursor: 3,
                selection: Some(0),
                ..Effect::default()
            },
            &mut content,
        );
        assert_eq!(content.selection().as_deref(), Some("d\ne"));
    }

    #[test]
    fn texte_avec_accents_et_lignes() {
        let mut content = with_text("été\nœuf");
        apply(
            &Effect {
                edit: Some((6..8, "Œ".into())),
                cursor: 6,
                ..Effect::default()
            },
            &mut content,
        );
        assert_eq!(content.text(), "été\nŒuf");
    }

    // ─────────────────── Curseur « bloc » (spec 019) ───────────────────

    use crate::theme::CLAIR;

    const ZONE: VimTarget = VimTarget::DocumentDescription;

    fn view(mode: Mode) -> VimView {
        VimView {
            enabled: true,
            active: Some(ZONE),
            mode,
            revision: 7,
            ..VimView::default()
        }
    }

    #[test]
    fn le_colorieur_ne_colore_que_la_ligne_du_bloc() {
        let settings = BlockSettings {
            block: Some((1, 2..3, CLAIR.surface, false)),
            revision: 1,
        };
        let mut h = BlockCursor::new(&settings);
        assert_eq!(h.highlight_line("ab").count(), 0);
        let on_block: Vec<_> = h.highlight_line("cdef").collect();
        assert_eq!(on_block, vec![(2..3, (CLAIR.surface, false))]);
        assert_eq!(h.highlight_line("gh").count(), 0);
        assert_eq!(h.current_line(), 3);
        // Nouveaux réglages : on recolore depuis la première ligne.
        h.update(&BlockSettings {
            block: None,
            revision: 2,
        });
        assert_eq!(h.current_line(), 0);
        assert_eq!(h.highlight_line("ab").count(), 0);
        h.change_line(0);
        assert_eq!(h.current_line(), 0);
        let format = block_format(&(CLAIR.accent_text, true), &Theme::Light);
        assert_eq!(format.color, Some(CLAIR.accent_text));
        assert_eq!(format.font, Some(SEMIBOLD));
    }

    #[test]
    fn reglages_du_bloc_selon_le_mode() {
        let c = &CLAIR;
        let mut content = with_text(
            "un
deux",
        );
        // Normal, bloc posé sur le « e » (ligne 1, octets 1..2).
        apply(
            &Effect {
                cursor: 4,
                selection: Some(5),
                ..Effect::default()
            },
            &mut content,
        );
        let s = block_settings(c, &content, &view(Mode::Normal), ZONE);
        assert_eq!(s.block, Some((1, 1..2, c.surface, false)));
        assert_eq!(s.revision, 7);
        // Une autre zone active, ou l'option désactivée : rien.
        let other = VimView {
            active: Some(VimTarget::NotBilledReason),
            ..view(Mode::Normal)
        };
        assert_eq!(block_settings(c, &content, &other, ZONE).block, None);
        let off = VimView::default();
        assert_eq!(
            block_settings(c, &content, &off, ZONE),
            BlockSettings {
                block: None,
                revision: 0
            }
        );
        // Insertion : la barre, rien à colorer.
        assert_eq!(
            block_settings(c, &content, &view(Mode::Insert), ZONE).block,
            None
        );
        // Pas de sélection d'un caractère (après un clic) : rien non plus,
        // sinon la lettre serait couleur du fond sur le fond.
        apply(
            &Effect {
                cursor: 4,
                ..Effect::default()
            },
            &mut content,
        );
        assert_eq!(
            block_settings(c, &content, &view(Mode::Normal), ZONE).block,
            None
        );
        // Visuel : la lettre de l'extrémité mobile, en accent et en gras.
        let visual = VimView {
            cursor: Some(1),
            ..view(Mode::Visual)
        };
        assert_eq!(
            block_settings(c, &content, &visual, ZONE).block,
            Some((0, 1..2, c.accent_text, true))
        );
    }

    #[test]
    fn bloc_sur_un_caractere_accentue() {
        let mut content = with_text("été");
        apply(
            &Effect {
                cursor: 3,
                selection: Some(5),
                ..Effect::default()
            },
            &mut content,
        );
        assert_eq!(
            block_settings(&CLAIR, &content, &view(Mode::Normal), ZONE).block,
            Some((0, 3..5, CLAIR.surface, false))
        );
    }

    fn press(key: Key, text: Option<&str>, modifiers: Modifiers) -> KeyPress {
        KeyPress {
            key: key.clone(),
            modified_key: key,
            physical_key: Physical::Code(Code::KeyA),
            modifiers,
            text: text.map(Into::into),
            status: Status::Focused { is_hovered: false },
        }
    }

    #[test]
    fn traduction_des_touches() {
        let none = Modifiers::empty();
        // AZERTY : « $ » et « 0 » arrivent comme des caractères.
        let dollar = press(Key::Character("$".into()), Some("$"), none);
        assert_eq!(key_from_press(&dollar), Some(VimKey::Char('$')));
        let zero = press(Key::Character("0".into()), Some("0"), Modifiers::SHIFT);
        assert_eq!(key_from_press(&zero), Some(VimKey::Char('0')));
        // Touche morte « ^ » seule : rien ; puis espace : « ^ ».
        let dead = press(Key::Unidentified, None, none);
        assert_eq!(key_from_press(&dead), None);
        let circumflex = press(Key::Named(Named::Space), Some("^"), none);
        assert_eq!(key_from_press(&circumflex), Some(VimKey::Char('^')));
        let accent = press(Key::Character("é".into()), Some("é"), none);
        assert_eq!(key_from_press(&accent), Some(VimKey::Char('é')));
        // Ctrl+R.
        let redo = press(Key::Character("r".into()), Some("\u{12}"), Modifiers::CTRL);
        assert_eq!(key_from_press(&redo), Some(VimKey::Ctrl('r')));
        // Ctrl+K : la recherche de patients, jamais Vim.
        let search = press(Key::Character("k".into()), None, Modifiers::CTRL);
        assert_eq!(key_from_press(&search), None);
        // Tab et Échap ne sont pas pour Vim.
        assert_eq!(
            key_from_press(&press(Key::Named(Named::Tab), Some("\t"), none)),
            None
        );
        assert_eq!(
            key_from_press(&press(Key::Named(Named::Escape), None, none)),
            None
        );
        let enter = press(Key::Named(Named::Enter), Some("\r"), none);
        assert_eq!(key_from_press(&enter), Some(VimKey::Enter));
    }
}

//! Un petit Vim pour les zones de texte multilignes.
//!
//! Ce module est **pur** : il ne connaît ni Iced ni la base. Il reçoit le
//! texte d'une zone, la position du curseur (en octets) et une touche, et
//! rend un `Effect` : le remplacement à faire dans le texte, la nouvelle
//! position du curseur, la sélection à afficher, et ce qu'il faut écrire
//! dans le presse-papiers ou y lire. L'adaptateur `ui::vim` applique cet
//! `Effect` au `text_editor::Content` d'Iced.
//!
//! On reste volontairement sur un sous-ensemble courant de Vim : modes
//! Normal, Insertion et Visuel, mouvements, opérateurs `d`/`c`/`y` avec les
//! objets de texte, annulation et `.`. Pas de `:`, ni de `/`, ni de macros
//! (voir `specs/018-vim-keys-editing/contracts/keymap.md`).

mod edit;
mod history;
mod motion;
mod object;
mod parse;
mod text;

use std::collections::HashMap;
use std::ops::Range;

use crate::model::consultation::TextField;
use crate::model::patient::{HistoryField, LongText};
use edit::{Buffer, Region};
use history::History;
use parse::{Command, Find, InsertAt, Motion, Operator, Parsed, Target};

/// Position (ligne, colonne en octets, comme `text_editor::Position`) →
/// décalage dans le texte.
pub fn offset(s: &str, line: usize, column: usize) -> usize {
    text::offset_of(s, line, column)
}

/// Décalage → (ligne, colonne en octets).
pub fn position(s: &str, i: usize) -> (usize, usize) {
    text::line_col(s, i.min(s.len()))
}

/// Le mot sous `i` (double-clic), comme plage.
pub fn word_at(s: &str, i: usize) -> Option<Range<usize>> {
    let object = parse::Object {
        around: false,
        kind: parse::ObjectKind::Word(false),
    };
    object::find(s, i.min(s.len()), object).map(|span| span.range)
}

/// La ligne qui contient `i` (triple clic), sans son retour à la ligne.
pub fn line_at(s: &str, i: usize) -> Range<usize> {
    let i = i.min(s.len());
    text::line_start(s, i)..text::line_end(s, i)
}

/// Une zone de texte multiligne de l'application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VimTarget {
    /// Un texte de la consultation ouverte.
    Consultation(TextField),
    /// Un champ du formulaire des antécédents.
    History(HistoryField),
    /// La description d'un document.
    DocumentDescription,
    /// La raison d'une séance « Non facturée ».
    NotBilledReason,
    /// Le corps de l'e-mail d'envoi d'une facture.
    InvoiceEmailBody,
    /// Le modèle d'e-mail dans « Mon profil ».
    ProfileMailBody,
    /// Profession, loisirs ou note importante, dans le formulaire du patient.
    Patient(LongText),
    /// Un texte à insérer, dans le formulaire d'un modèle de consultation.
    Template(TextField),
}

/// Le mode de la zone active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Normal,
    Insert,
    Visual,
    VisualLine,
}

impl Mode {
    /// Libellé de l'indicateur.
    pub fn label(self) -> &'static str {
        match self {
            Mode::Normal => "NORMAL",
            Mode::Insert => "INSERTION",
            Mode::Visual => "VISUEL",
            Mode::VisualLine => "VISUEL LIGNE",
        }
    }

    fn is_visual(self) -> bool {
        matches!(self, Mode::Visual | Mode::VisualLine)
    }
}

/// Une touche, déjà traduite depuis le clavier (voir `ui::vim`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VimKey {
    /// Le caractère produit (AZERTY, Maj et touches mortes appliqués).
    Char(char),
    /// Ctrl + une lettre (la lettre latine de la touche).
    Ctrl(char),
    Esc,
    Enter,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    /// La zone a perdu le focus (clic ailleurs) : traité par l'application,
    /// jamais par le moteur.
    FocusLost,
}

/// Le registre : le dernier texte supprimé ou copié.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Register {
    pub text: String,
    /// Des lignes entières (`dd`, `yy`) : collées dessous ou dessus.
    pub linewise: bool,
}

/// Un collage qui attend le contenu du presse-papiers du système.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasteRequest {
    /// `P` plutôt que `p`.
    pub before: bool,
    pub count: usize,
    /// Ctrl+V en mode Insertion (plutôt que `p`/`P` en Normal).
    pub insert: bool,
}

/// Ce que l'adaptateur doit faire après une touche.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Effect {
    /// La plage du texte d'origine à remplacer, et son remplacement.
    pub edit: Option<(Range<usize>, String)>,
    /// Le curseur, dans le nouveau texte (au sens d'Iced : avant un caractère).
    pub cursor: usize,
    /// L'autre extrémité de la sélection à afficher, s'il y en a une.
    pub selection: Option<usize>,
    /// Texte à écrire dans le presse-papiers du système.
    pub yank: Option<Register>,
    /// Lire le presse-papiers, puis appeler `Vim::paste`.
    pub paste: Option<PasteRequest>,
    /// Une modification demandée dans une zone en lecture seule, ignorée.
    pub refused: bool,
}

/// Ce que les vues ont besoin de savoir.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VimView {
    pub enabled: bool,
    pub active: Option<VimTarget>,
    pub mode: Mode,
    /// La commande en cours de frappe (« 2d »).
    pub pending: String,
    /// Change à chaque touche, clic ou collage traités : la vue s'en sert
    /// pour recolorer la lettre sous le curseur.
    pub revision: u64,
    /// Mode Visuel : l'extrémité mobile de la sélection (en octets).
    pub cursor: Option<usize>,
}

/// L'état Vim de l'application : une seule zone est active à la fois.
#[derive(Debug, Clone, Default)]
pub struct Vim {
    pub enabled: bool,
    /// Lire et écrire le presse-papiers du système (faux en test).
    system_clipboard: bool,
    active: Option<VimTarget>,
    mode: Mode,
    pending: Vec<VimKey>,
    register: Register,
    /// Les touches de la dernière modification, pour `.`.
    last_change: Vec<VimKey>,
    /// Les touches de la modification en cours (jusqu'à Échap).
    recording: Option<Vec<VimKey>>,
    histories: HashMap<VimTarget, History>,
    /// Le texte au début de la séance d'Insertion (une seule annulation).
    insert_before: Option<String>,
    /// Mode Visuel : l'ancre et le curseur (inclusifs, au sens de Vim).
    anchor: usize,
    visual_cursor: usize,
    /// Colonne voulue pour `j`/`k`.
    want: Option<usize>,
    last_find: Option<(Find, char)>,
    /// `.` en cours : ne rien enregistrer.
    replaying: bool,
    /// Voir `VimView::revision`.
    revision: u64,
}

impl Vim {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ..Self::default()
        }
    }

    /// Utiliser le presse-papiers du système pour `y`, `d` et `p`.
    pub fn with_system_clipboard(mut self, on: bool) -> Self {
        self.system_clipboard = on;
        self
    }

    #[cfg(test)]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn active(&self) -> Option<VimTarget> {
        self.active
    }

    #[cfg(test)]
    pub fn register(&self) -> &Register {
        &self.register
    }

    pub fn view(&self) -> VimView {
        VimView {
            enabled: self.enabled,
            active: self.active,
            mode: self.mode,
            pending: parse::display(&self.pending),
            revision: self.revision,
            cursor: self.mode.is_visual().then_some(self.visual_cursor),
        }
    }

    /// Plus de zone active : la commande en cours est abandonnée et la
    /// prochaine zone commencera en mode Normal. Le registre et `.` restent.
    pub fn reset(&mut self) {
        self.revision += 1;
        self.active = None;
        self.mode = Mode::Normal;
        self.pending.clear();
        self.recording = None;
        self.insert_before = None;
        self.want = None;
    }

    /// La zone `target` reçoit une touche ou un clic : si c'en est une
    /// autre, elle commence en mode Normal.
    pub fn focus(&mut self, target: VimTarget) {
        if self.active != Some(target) {
            self.reset();
            self.active = Some(target);
        }
    }

    /// Un clic dans une zone : quitte le Visuel et la commande en cours.
    pub fn click(&mut self, target: VimTarget) {
        self.revision += 1;
        self.focus(target);
        self.pending.clear();
        if self.mode.is_visual() {
            self.mode = Mode::Normal;
        }
    }

    /// Après un clic : en Normal, l'`Effect` qui pose le bloc sur le
    /// caractère cliqué (borné au dernier caractère de la ligne). `None`
    /// dans les autres modes : l'Insertion garde la barre où l'on a cliqué.
    pub fn block_at(&self, s: &str, cursor: usize) -> Option<Effect> {
        if self.mode != Mode::Normal {
            return None;
        }
        let buf = Buffer {
            text: s.to_string(),
            cursor: text::clamp_normal(s, cursor.min(s.len())),
            selection: None,
        };
        Some(self.finish(s, buf, Effect::default()))
    }

    /// Une sélection à la souris (positions au sens d'Iced) : en Normal ou
    /// en Visuel, on passe en Visuel sur cette sélection.
    pub fn mouse_selection(&mut self, target: VimTarget, s: &str, anchor: usize, cursor: usize) {
        self.revision += 1;
        self.focus(target);
        if self.mode == Mode::Insert || anchor == cursor {
            return;
        }
        self.pending.clear();
        self.mode = Mode::Visual;
        if cursor > anchor {
            self.anchor = anchor;
            self.visual_cursor = text::prev_char(s, cursor);
        } else {
            self.anchor = text::prev_char(s, anchor);
            self.visual_cursor = cursor;
        }
    }

    /// Échap : `Some` si la zone active l'utilise (sortir de l'Insertion ou
    /// du Visuel, abandonner une commande) ; `None` sinon, et Échap garde
    /// alors son rôle habituel (fermer une fenêtre).
    pub fn escape(&mut self, s: &str, cursor: usize) -> Option<Effect> {
        let target = self.active?;
        if self.mode == Mode::Normal && self.pending.is_empty() {
            return None;
        }
        Some(self.handle(target, VimKey::Esc, s, cursor, None, false))
    }

    /// Traite une touche dans la zone `target`.
    ///
    /// `cursor` et `selection` sont ceux du widget (au sens d'Iced) ;
    /// `read_only` : une consultation clôturée, qu'on peut parcourir et
    /// copier mais pas modifier.
    pub fn handle(
        &mut self,
        target: VimTarget,
        key: VimKey,
        s: &str,
        cursor: usize,
        selection: Option<usize>,
        read_only: bool,
    ) -> Effect {
        self.revision += 1;
        self.focus(target);
        let mut buf = Buffer {
            text: s.to_string(),
            cursor: cursor.min(s.len()),
            selection,
        };
        match self.mode {
            Mode::Normal => {
                buf.cursor = text::clamp_normal(s, buf.cursor);
                buf.selection = None;
            }
            Mode::Visual | Mode::VisualLine => {
                if self.anchor > s.len() || self.visual_cursor > s.len() {
                    self.mode = Mode::Normal;
                }
                buf.selection = None;
            }
            Mode::Insert => {}
        }
        let register = self.register.clone();
        let mut effect = Effect::default();
        self.step(target, key, &mut buf, &mut effect);

        if read_only && (buf.text != s || self.mode == Mode::Insert) {
            // Lecture seule : on annule tout, sauf le déplacement.
            buf.text = s.to_string();
            buf.cursor = text::clamp_normal(s, cursor.min(s.len()));
            buf.selection = None;
            self.mode = Mode::Normal;
            self.register = register;
            self.recording = None;
            self.insert_before = None;
            effect.yank = None;
            effect.paste = None;
            effect.refused = true;
        }
        if read_only {
            effect.paste = None;
        }
        self.finish(s, buf, effect)
    }

    /// Le collage attendu par `Effect::paste`, avec le contenu du
    /// presse-papiers (`None` : illisible, on prend le registre).
    #[allow(clippy::too_many_arguments)]
    pub fn paste(
        &mut self,
        target: VimTarget,
        request: PasteRequest,
        clipboard: Option<String>,
        s: &str,
        cursor: usize,
        selection: Option<usize>,
        read_only: bool,
    ) -> Effect {
        self.revision += 1;
        let mut buf = Buffer {
            text: s.to_string(),
            cursor: cursor.min(s.len()),
            selection,
        };
        let wanted = if request.insert {
            Mode::Insert
        } else {
            Mode::Normal
        };
        // La zone a changé entre-temps : on ne colle pas.
        if read_only || self.active != Some(target) || self.mode != wanted {
            buf.selection = None;
            return self.finish(s, buf, Effect::default());
        }
        let register = match clipboard {
            Some(c) if !c.is_empty() && c != self.register.text => {
                let r = Register {
                    linewise: c.ends_with('\n'),
                    text: c,
                };
                self.register = r.clone();
                r
            }
            _ => self.register.clone(),
        };
        if request.insert {
            insert_text(&mut buf, &register.text);
        } else {
            buf.cursor = text::clamp_normal(s, buf.cursor);
            buf.selection = None;
            edit::paste(&mut buf, &register, request.before, request.count);
            self.history(target).push(s.to_string(), buf.text.clone());
        }
        self.finish(s, buf, Effect::default())
    }

    /// Construit l'`Effect` à partir du texte d'origine et du résultat.
    fn finish(&self, s: &str, buf: Buffer, mut effect: Effect) -> Effect {
        effect.edit = text::diff(s, &buf.text);
        let t = &buf.text;
        match self.mode {
            Mode::Visual => {
                let (a, c) = (self.anchor, self.visual_cursor);
                // Iced sélectionne entre deux positions : on inclut le
                // caractère sous la plus grande des deux.
                if c >= a {
                    effect.selection = Some(a);
                    effect.cursor = text::next_char(t, c);
                } else {
                    effect.selection = Some(text::next_char(t, a));
                    effect.cursor = c;
                }
            }
            Mode::VisualLine => {
                let (a, c) = (self.anchor, self.visual_cursor);
                let start = text::line_start(t, a.min(c));
                let end = text::line_end(t, a.max(c));
                if c >= a {
                    effect.selection = Some(start);
                    effect.cursor = end;
                } else {
                    effect.selection = Some(end);
                    effect.cursor = start;
                }
            }
            Mode::Normal => {
                // Le bloc du curseur : le caractère sous le curseur, affiché
                // comme une sélection d'un caractère. Pas de caractère (ligne
                // vide, fin du texte) : pas de sélection, Iced montre sa barre.
                effect.cursor = buf.cursor;
                effect.selection = text::char_at(t, buf.cursor)
                    .filter(|c| *c != '\n')
                    .map(|c| buf.cursor + c.len_utf8());
            }
            Mode::Insert => {
                effect.cursor = buf.cursor;
                effect.selection = buf.selection;
            }
        }
        effect
    }

    fn history(&mut self, target: VimTarget) -> &mut History {
        self.histories.entry(target).or_default()
    }

    /// Range un texte dans le registre (et le presse-papiers).
    fn store(&mut self, register: Register, effect: &mut Effect) {
        if self.system_clipboard {
            effect.yank = Some(register.clone());
        }
        self.register = register;
    }

    fn step(&mut self, target: VimTarget, key: VimKey, buf: &mut Buffer, effect: &mut Effect) {
        match self.mode {
            Mode::Insert => self.insert_key(target, key, buf, effect),
            Mode::Normal => self.normal_key(target, key, buf, effect),
            Mode::Visual | Mode::VisualLine => self.visual_key(target, key, buf, effect),
        }
    }

    // ───────────────────────────── Insertion ─────────────────────────────

    fn insert_key(
        &mut self,
        target: VimTarget,
        key: VimKey,
        buf: &mut Buffer,
        effect: &mut Effect,
    ) {
        if let Some(recording) = &mut self.recording {
            recording.push(key);
        }
        let s = &buf.text.clone();
        match key {
            VimKey::Esc => {
                self.mode = Mode::Normal;
                buf.selection = None;
                if buf.cursor > text::line_start(&buf.text, buf.cursor) {
                    buf.cursor = text::prev_char(&buf.text, buf.cursor);
                }
                buf.cursor = text::clamp_normal(&buf.text, buf.cursor);
                if !self.replaying {
                    if let Some(before) = self.insert_before.take() {
                        self.history(target).push(before, buf.text.clone());
                    }
                    if let Some(recording) = self.recording.take() {
                        self.last_change = recording;
                    }
                }
            }
            VimKey::Char(c) => insert_text(buf, &c.to_string()),
            VimKey::Enter => insert_text(buf, "\n"),
            VimKey::Backspace => {
                if !delete_selection(buf) && buf.cursor > 0 {
                    let p = text::prev_char(s, buf.cursor);
                    buf.text.replace_range(p..buf.cursor, "");
                    buf.cursor = p;
                }
            }
            VimKey::Delete => {
                if !delete_selection(buf) && buf.cursor < s.len() {
                    let p = text::next_char(s, buf.cursor);
                    buf.text.replace_range(buf.cursor..p, "");
                }
            }
            VimKey::Left => {
                buf.selection = None;
                buf.cursor = text::prev_char(s, buf.cursor);
            }
            VimKey::Right => {
                buf.selection = None;
                buf.cursor = text::next_char(s, buf.cursor);
            }
            VimKey::Up | VimKey::Down => {
                buf.selection = None;
                let (line, _) = text::line_col(s, buf.cursor);
                let target_line = if key == VimKey::Up {
                    line.saturating_sub(1)
                } else {
                    line + 1
                };
                if target_line < text::line_count(s) && target_line != line {
                    let col = text::char_col(s, buf.cursor);
                    let start = text::line_offset(s, target_line);
                    buf.cursor = text::at_char_col(s, start, col, true);
                }
            }
            VimKey::Home => {
                buf.selection = None;
                buf.cursor = text::line_start(s, buf.cursor);
            }
            VimKey::End => {
                buf.selection = None;
                buf.cursor = text::line_end(s, buf.cursor);
            }
            VimKey::Ctrl('c' | 'x') => {
                if let Some(range) = selection_range(buf) {
                    effect.yank = Some(Register {
                        text: buf.text[range].to_string(),
                        linewise: false,
                    });
                    if key == VimKey::Ctrl('x') {
                        delete_selection(buf);
                    }
                }
            }
            VimKey::Ctrl('v') => {
                if self.system_clipboard && !self.replaying {
                    effect.paste = Some(PasteRequest {
                        before: true,
                        count: 1,
                        insert: true,
                    });
                } else {
                    let text = self.register.text.clone();
                    insert_text(buf, &text);
                }
            }
            VimKey::Ctrl('a') => {
                buf.selection = Some(0);
                buf.cursor = s.len();
            }
            VimKey::Ctrl(_) | VimKey::FocusLost => {}
        }
    }

    // ─────────────────────────────── Normal ───────────────────────────────

    fn normal_key(
        &mut self,
        target: VimTarget,
        key: VimKey,
        buf: &mut Buffer,
        effect: &mut Effect,
    ) {
        if key == VimKey::Esc {
            self.pending.clear();
            return;
        }
        self.pending.push(key);
        match parse::normal(&self.pending) {
            Parsed::Incomplete => {}
            Parsed::Invalid => self.pending.clear(),
            Parsed::Complete(command, count) => {
                let keys = std::mem::take(&mut self.pending);
                let has_count = matches!(keys.first(), Some(VimKey::Char('1'..='9')));
                self.run(target, command, count, has_count, keys, buf, effect);
            }
        }
        if self.mode == Mode::Normal {
            buf.cursor = text::clamp_normal(&buf.text, buf.cursor);
        }
    }

    fn context(&self, count: usize, has_count: bool, for_operator: bool) -> motion::Context {
        motion::Context {
            count,
            has_count,
            for_operator,
            want: self.want,
            last_find: self.last_find,
        }
    }

    /// Un mouvement, en retenant la recherche `f`/`t` pour `;` et `,`.
    fn motion(
        &mut self,
        s: &str,
        from: usize,
        m: Motion,
        count: usize,
        has_count: bool,
        for_operator: bool,
    ) -> Option<motion::Reach> {
        let reach = motion::apply(s, from, m, &self.context(count, has_count, for_operator))?;
        if let Motion::Find(kind, c) = m {
            self.last_find = Some((kind, c));
        }
        Some(reach)
    }

    #[allow(clippy::too_many_arguments)]
    fn run(
        &mut self,
        target: VimTarget,
        command: Command,
        count: usize,
        has_count: bool,
        keys: Vec<VimKey>,
        buf: &mut Buffer,
        effect: &mut Effect,
    ) {
        let before = buf.text.clone();
        let mut changes = true;
        match command {
            Command::Move(m) => {
                changes = false;
                if let Some(r) = self.motion(&buf.text, buf.cursor, m, count, has_count, false) {
                    buf.cursor = r.pos;
                    self.want = r.want;
                }
            }
            Command::Operate(op, t) => {
                changes = op != Operator::Yank;
                self.operate(op, t, count, has_count, buf, effect);
            }
            Command::Insert(at) => {
                let s = &buf.text;
                match at {
                    InsertAt::Before => {}
                    InsertAt::After => {
                        if buf.cursor < text::line_end(s, buf.cursor) {
                            buf.cursor = text::next_char(s, buf.cursor);
                        }
                    }
                    InsertAt::LineStart => buf.cursor = text::first_non_blank(s, buf.cursor),
                    InsertAt::LineEnd => buf.cursor = text::line_end(s, buf.cursor),
                    InsertAt::LineBelow => {
                        let e = text::line_end(s, buf.cursor);
                        buf.text.insert(e, '\n');
                        buf.cursor = e + 1;
                    }
                    InsertAt::LineAbove => {
                        let start = text::line_start(s, buf.cursor);
                        buf.text.insert(start, '\n');
                        buf.cursor = start;
                    }
                }
                self.mode = Mode::Insert;
            }
            Command::DeleteChar(back) => {
                if let Some(region) = edit::delete_chars(buf, count, back) {
                    self.apply_operator(Operator::Delete, region, false, buf, effect);
                }
            }
            Command::Replace(c) => {
                edit::replace(buf, c, count);
            }
            Command::Join => {
                edit::join(buf, count.max(2) - 1);
            }
            Command::ToggleCase => {
                edit::toggle_case_normal(buf, count);
            }
            Command::Paste(before_cursor) => {
                if self.system_clipboard && !self.replaying {
                    effect.paste = Some(PasteRequest {
                        before: before_cursor,
                        count,
                        insert: false,
                    });
                } else {
                    let register = self.register.clone();
                    edit::paste(buf, &register, before_cursor, count);
                }
            }
            Command::Undo | Command::Redo => {
                changes = false;
                for _ in 0..count {
                    let history = self.history(target);
                    let restored = if command == Command::Undo {
                        history.undo(&buf.text)
                    } else {
                        history.redo(&buf.text)
                    };
                    let Some(restored) = restored else { break };
                    let at = text::diff(&buf.text, &restored).map_or(buf.cursor, |(r, _)| r.start);
                    buf.text = restored;
                    buf.cursor = text::clamp_normal(&buf.text, at.min(buf.text.len()));
                }
            }
            Command::Repeat => {
                changes = false;
                self.repeat(target, buf, effect);
            }
            Command::Visual(linewise) => {
                changes = false;
                self.mode = if linewise {
                    Mode::VisualLine
                } else {
                    Mode::Visual
                };
                self.anchor = buf.cursor;
                self.visual_cursor = buf.cursor;
            }
            // Ces commandes n'existent qu'en Visuel.
            Command::SwapEnds | Command::SelectObject(_) | Command::VisualOperate(_) => {
                changes = false;
            }
        }
        if !matches!(command, Command::Move(_)) {
            self.want = None;
        }
        if changes && !self.replaying {
            if self.mode == Mode::Insert {
                self.recording = Some(keys);
                self.insert_before = Some(before);
            } else {
                self.last_change = keys;
                self.history(target).push(before, buf.text.clone());
            }
        }
    }

    /// Un opérateur sur un mouvement, un objet ou des lignes.
    fn operate(
        &mut self,
        op: Operator,
        target: Target,
        count: usize,
        has_count: bool,
        buf: &mut Buffer,
        effect: &mut Effect,
    ) {
        let s = buf.text.clone();
        let cursor = buf.cursor;
        let region = match target {
            Target::Lines => {
                let (line, _) = text::line_col(&s, cursor);
                Region::Lines(cursor, text::line_offset(&s, line + count - 1))
            }
            Target::Object(o) => {
                let Some(span) = object::find(&s, cursor, o) else {
                    return;
                };
                if span.linewise {
                    let last = if span.range.end > span.range.start {
                        text::prev_char(&s, span.range.end)
                    } else {
                        span.range.start
                    };
                    Region::Lines(span.range.start, last)
                } else {
                    Region::Chars(span.range)
                }
            }
            Target::Motion(m) => {
                let on_word = text::char_at(&s, cursor).is_some_and(|c| !c.is_whitespace());
                let m = match m {
                    // `cw` sur un mot se comporte comme `ce`.
                    Motion::WordStart(big) if op == Operator::Change && on_word => {
                        let next = text::char_at(&s, text::next_char(&s, cursor));
                        let at_end = next.is_none_or(|n| {
                            text::class(n, big)
                                != text::class(text::char_at(&s, cursor).unwrap(), big)
                        });
                        let mut end = cursor;
                        let jumps = if at_end { count - 1 } else { count };
                        if jumps > 0 {
                            match self.motion(&s, cursor, Motion::WordEnd(big), jumps, true, true) {
                                Some(r) => end = r.pos,
                                None => return,
                            }
                        }
                        let region = Region::Chars(cursor..text::next_char(&s, end));
                        self.apply_operator(op, region, false, buf, effect);
                        return;
                    }
                    other => other,
                };
                let Some(reach) = self.motion(&s, cursor, m, count, has_count, true) else {
                    return;
                };
                let (a, b) = (cursor.min(reach.pos), cursor.max(reach.pos));
                if reach.linewise {
                    Region::Lines(a, b)
                } else if reach.inclusive {
                    Region::Chars(a..text::next_char(&s, b))
                } else {
                    Region::Chars(a..b)
                }
            }
        };
        let keep_cursor = target == Target::Lines;
        self.apply_operator(op, region, keep_cursor, buf, effect);
    }

    fn apply_operator(
        &mut self,
        op: Operator,
        region: Region,
        keep_cursor: bool,
        buf: &mut Buffer,
        effect: &mut Effect,
    ) {
        let Some(outcome) = edit::operate(buf, op, region, keep_cursor) else {
            return;
        };
        if !outcome.register.text.is_empty() {
            self.store(outcome.register, effect);
        }
        if outcome.insert {
            self.mode = Mode::Insert;
        }
    }

    /// `.` : rejoue les touches de la dernière modification.
    fn repeat(&mut self, target: VimTarget, buf: &mut Buffer, effect: &mut Effect) {
        if self.last_change.is_empty() {
            return;
        }
        let keys = self.last_change.clone();
        let before = buf.text.clone();
        self.replaying = true;
        for key in keys {
            self.step(target, key, buf, effect);
        }
        if self.mode == Mode::Insert {
            self.step(target, VimKey::Esc, buf, effect);
        }
        self.replaying = false;
        self.history(target).push(before, buf.text.clone());
    }

    // ─────────────────────────────── Visuel ───────────────────────────────

    /// La plage sélectionnée en mode Visuel.
    fn visual_region(&self, s: &str) -> Region {
        let (a, c) = (self.anchor.min(s.len()), self.visual_cursor.min(s.len()));
        let (lo, hi) = (a.min(c), a.max(c));
        if self.mode == Mode::VisualLine {
            Region::Lines(lo, hi)
        } else {
            Region::Chars(lo..text::next_char(s, hi))
        }
    }

    fn visual_key(
        &mut self,
        target: VimTarget,
        key: VimKey,
        buf: &mut Buffer,
        effect: &mut Effect,
    ) {
        // Ctrl+C : copier la sélection (à la souris le plus souvent) dans le
        // presse-papiers, comme sans Vim — y compris en lecture seule.
        if key == VimKey::Ctrl('c') {
            let range = match self.visual_region(&buf.text) {
                Region::Chars(r) => r,
                Region::Lines(a, b) => text::line_start(&buf.text, a)..text::line_end(&buf.text, b),
            };
            effect.yank = Some(Register {
                text: buf.text[range].to_string(),
                linewise: false,
            });
            self.pending.clear();
            self.leave_visual(buf, self.visual_cursor);
            return;
        }
        if key == VimKey::Esc {
            self.pending.clear();
            self.leave_visual(buf, self.visual_cursor);
            return;
        }
        self.pending.push(key);
        let (command, count) = match parse::visual(&self.pending) {
            Parsed::Incomplete => return,
            Parsed::Invalid => {
                self.pending.clear();
                return;
            }
            Parsed::Complete(command, count) => (command, count),
        };
        let keys = std::mem::take(&mut self.pending);
        let has_count = matches!(keys.first(), Some(VimKey::Char('1'..='9')));
        let s = buf.text.clone();
        let before = s.clone();
        match command {
            Command::Move(m) => {
                if let Some(r) = self.motion(&s, self.visual_cursor, m, count, has_count, false) {
                    self.visual_cursor = r.pos;
                    self.want = r.want;
                }
            }
            Command::SelectObject(o) => {
                if let Some(span) = object::find(&s, self.visual_cursor, o)
                    && span.range.end > span.range.start
                {
                    self.anchor = span.range.start;
                    self.visual_cursor = text::prev_char(&s, span.range.end);
                    if span.linewise {
                        self.mode = Mode::VisualLine;
                    }
                }
            }
            Command::SwapEnds => std::mem::swap(&mut self.anchor, &mut self.visual_cursor),
            Command::Visual(linewise) => {
                let wanted = if linewise {
                    Mode::VisualLine
                } else {
                    Mode::Visual
                };
                if self.mode == wanted {
                    self.leave_visual(buf, self.visual_cursor);
                } else {
                    self.mode = wanted;
                }
            }
            Command::VisualOperate(op) => {
                let region = self.visual_region(&s);
                self.mode = Mode::Normal;
                buf.cursor = self.anchor.min(self.visual_cursor);
                self.apply_operator(op, region, false, buf, effect);
                if op == Operator::Yank {
                    buf.cursor = text::clamp_normal(&buf.text, self.anchor.min(self.visual_cursor));
                }
            }
            Command::ToggleCase => {
                let range = match self.visual_region(&s) {
                    Region::Chars(r) => r,
                    Region::Lines(a, b) => text::line_start(&s, a)..text::line_end(&s, b),
                };
                let start = range.start;
                edit::toggle_case(buf, range);
                self.leave_visual(buf, start);
            }
            Command::Join => {
                let lo = self.anchor.min(self.visual_cursor);
                let hi = self.anchor.max(self.visual_cursor);
                let lines = text::line_col(&s, hi).0 - text::line_col(&s, lo).0;
                buf.cursor = lo;
                edit::join(buf, lines.max(1));
                self.leave_visual(buf, buf.cursor);
            }
            Command::Paste(_) => {
                let register = self.register.clone();
                let (range, text) = match self.visual_region(&s) {
                    Region::Chars(r) => (r, register.text.trim_end_matches('\n').to_string()),
                    Region::Lines(a, b) => {
                        let start = text::line_start(&s, a);
                        let end = text::line_end(&s, b);
                        let body = register.text.trim_end_matches('\n');
                        (start..end, body.to_string())
                    }
                };
                let start = range.start;
                buf.text.replace_range(range, &text);
                self.leave_visual(buf, start);
            }
            _ => {}
        }
        if self.mode != Mode::Insert && !self.replaying {
            self.history(target).push(before, buf.text.clone());
        } else if self.mode == Mode::Insert {
            self.insert_before = Some(before);
        }
    }

    fn leave_visual(&mut self, buf: &mut Buffer, at: usize) {
        self.mode = Mode::Normal;
        buf.cursor = text::clamp_normal(&buf.text, at.min(buf.text.len()));
    }
}

/// La sélection à la souris en mode Insertion, comme plage.
fn selection_range(buf: &Buffer) -> Option<Range<usize>> {
    let anchor = buf.selection?.min(buf.text.len());
    (anchor != buf.cursor).then(|| anchor.min(buf.cursor)..anchor.max(buf.cursor))
}

/// Supprime la sélection à la souris, s'il y en a une.
fn delete_selection(buf: &mut Buffer) -> bool {
    let Some(range) = selection_range(buf) else {
        buf.selection = None;
        return false;
    };
    buf.cursor = range.start;
    buf.text.replace_range(range, "");
    buf.selection = None;
    true
}

/// Insère du texte au curseur, à la place de la sélection éventuelle.
fn insert_text(buf: &mut Buffer, t: &str) {
    delete_selection(buf);
    buf.text.insert_str(buf.cursor, t);
    buf.cursor += t.len();
}

/// Découpe « ciw<Esc>x » en touches (tests du moteur et de l'application).
/// Les touches spéciales s'écrivent `<Esc>`, `<C-r>`, `<CR>`, `<BS>`…
#[cfg(test)]
pub fn keys(spec: &str) -> Vec<VimKey> {
    let mut out = Vec::new();
    let mut rest = spec;
    while let Some(c) = rest.chars().next() {
        if c == '<'
            && let Some(end) = rest.find('>')
        {
            let name = &rest[1..end];
            let key = match name {
                "Esc" => Some(VimKey::Esc),
                "CR" => Some(VimKey::Enter),
                "BS" => Some(VimKey::Backspace),
                "Del" => Some(VimKey::Delete),
                "Left" => Some(VimKey::Left),
                "Right" => Some(VimKey::Right),
                "Up" => Some(VimKey::Up),
                "Down" => Some(VimKey::Down),
                "Home" => Some(VimKey::Home),
                "End" => Some(VimKey::End),
                "FocusLost" => Some(VimKey::FocusLost),
                _ => name
                    .strip_prefix("C-")
                    .and_then(|l| l.chars().next())
                    .map(VimKey::Ctrl),
            };
            if let Some(key) = key {
                out.push(key);
                rest = &rest[end + 1..];
                continue;
            }
        }
        out.push(VimKey::Char(c));
        rest = &rest[c.len_utf8()..];
    }
    out
}

#[cfg(test)]
mod tests;

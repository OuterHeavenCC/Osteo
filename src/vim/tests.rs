//! Tests du moteur : chaque cas part d'un texte où `|` marque le curseur,
//! tape des touches, et compare au résultat de Vim sur le même texte.
//! Les touches spéciales s'écrivent entre chevrons : `<Esc>`, `<C-r>`,
//! `<CR>`, `<BS>`, `<Del>`, `<Left>`…

use super::*;

const T: VimTarget = VimTarget::DocumentDescription;

/// Applique un `Effect` à un texte, comme le fera l'adaptateur Iced.
fn apply(text: &mut String, cursor: &mut usize, effect: &Effect) {
    if let Some((range, with)) = &effect.edit {
        text.replace_range(range.clone(), with);
    }
    *cursor = effect.cursor;
}

/// Une zone de texte simulée.
struct Zone {
    vim: Vim,
    text: String,
    cursor: usize,
    read_only: bool,
}

impl Zone {
    fn new(marked: &str) -> Self {
        let cursor = marked.find('|').expect("curseur « | »");
        Self {
            vim: Vim::new(true),
            text: marked.replacen('|', "", 1),
            cursor,
            read_only: false,
        }
    }

    fn type_keys(&mut self, spec: &str) -> &mut Self {
        for key in keys(spec) {
            let effect = self
                .vim
                .handle(T, key, &self.text, self.cursor, None, self.read_only);
            apply(&mut self.text, &mut self.cursor, &effect);
        }
        self
    }

    fn shown(&self) -> String {
        let mut s = self.text.clone();
        s.insert(self.cursor, '|');
        s
    }
}

/// Le texte (avec `|`) et le mode après les touches.
fn run(marked: &str, spec: &str) -> (String, Mode) {
    let mut zone = Zone::new(marked);
    zone.type_keys(spec);
    (zone.shown(), zone.vim.mode())
}

fn normal(marked: &str, spec: &str) -> String {
    let (text, mode) = run(marked, spec);
    assert_eq!(mode, Mode::Normal, "mode après « {spec} » sur « {marked} »");
    text
}

#[test]
fn touche_inconnue_rien_ne_change() {
    assert_eq!(normal("ab|c", "Q"), "ab|c");
    assert_eq!(normal("ab|c", "dz"), "ab|c");
    assert_eq!(normal("ab|c", "d<Esc>"), "ab|c");
    assert_eq!(normal("ab|c", "<C-z>"), "ab|c");
}

// ─────────────────────────── US2 : modes ───────────────────────────

#[test]
fn insertion_puis_normal() {
    // Scénario indépendant de l'US2 : « iBonjour<Esc>0x » → « onjour ».
    assert_eq!(normal("|", "iBonjour<Esc>0x"), "|onjour");
    assert_eq!(run("|", "ihello"), ("hello|".into(), Mode::Insert));
    // Échap recule d'un caractère.
    assert_eq!(normal("|", "iab<Esc>"), "a|b");
}

#[test]
fn en_normal_les_lettres_ne_s_inserent_pas() {
    assert_eq!(normal("|abc", "lll"), "ab|c");
    assert_eq!(normal("|abc", "zq"), "|abc");
}

#[test]
fn entrer_en_insertion() {
    assert_eq!(run("a|bc", "iX"), ("aX|bc".into(), Mode::Insert));
    assert_eq!(run("a|bc", "aX"), ("abX|c".into(), Mode::Insert));
    assert_eq!(run("  a|bc", "IX"), ("  X|abc".into(), Mode::Insert));
    assert_eq!(run("a|bc\nd", "AX"), ("abcX|\nd".into(), Mode::Insert));
    assert_eq!(run("a|bc\nd", "oX"), ("abc\nX|\nd".into(), Mode::Insert));
    assert_eq!(run("a|bc\nd", "OX"), ("X|\nabc\nd".into(), Mode::Insert));
    assert_eq!(run("|", "aX"), ("X|".into(), Mode::Insert));
}

#[test]
fn insertion_accents_et_touches_speciales() {
    assert_eq!(run("|", "iété œuf ç"), ("été œuf ç|".into(), Mode::Insert));
    assert_eq!(run("|", "iab<BS>c"), ("ac|".into(), Mode::Insert));
    assert_eq!(run("|", "ia<CR>b"), ("a\nb|".into(), Mode::Insert));
    assert_eq!(run("a|bc", "i<Del>"), ("a|c".into(), Mode::Insert));
    assert_eq!(run("abc\nd|e", "i<Up>"), ("a|bc\nde".into(), Mode::Insert));
    assert_eq!(run("a|bc", "i<End>"), ("abc|".into(), Mode::Insert));
}

#[test]
fn mouvements_en_normal() {
    assert_eq!(normal("|un deux trois", "w"), "un |deux trois");
    assert_eq!(normal("|un deux trois", "2w"), "un deux |trois");
    assert_eq!(normal("|un deux trois", "e"), "u|n deux trois");
    assert_eq!(normal("un deux |trois", "b"), "un |deux trois");
    assert_eq!(normal("  ab|c", "0"), "|  abc");
    assert_eq!(normal("  ab|c", "^"), "  |abc");
    assert_eq!(normal("|abc", "$"), "ab|c");
    assert_eq!(normal("a\nb\n|c", "gg"), "|a\nb\nc");
    assert_eq!(normal("|a\nb\nc", "G"), "a\nb\n|c");
    assert_eq!(normal("|abcabc", "fc;"), "abcab|c");
    assert_eq!(normal("|abcabc", "2fc,"), "ab|cabc");
    assert_eq!(normal("ab|cd\nx\nefgh", "jj"), "abcd\nx\nef|gh");
    assert_eq!(normal("|abcd\nx", "$j"), "abcd\n|x");
    assert_eq!(normal("|a\n\nb", "}"), "a\n|\nb");
    assert_eq!(normal("|(a)", "%"), "(a|)");
}

#[test]
fn compteur_trop_grand_s_arrete_au_bord() {
    assert_eq!(normal("|abc", "999l"), "ab|c");
    assert_eq!(normal("|a\nb", "999j"), "a\n|b");
    assert_eq!(normal("|a\nb\nc", "999dd"), "|");
}

// ─────────────────────── US3 : opérateurs et objets ───────────────────────

#[test]
fn ci_crochet() {
    // Scénario indépendant de l'US3.
    assert_eq!(
        normal(
            "Douleur [lom|baire basse] depuis 3 jours",
            "ci[cervicale<Esc>"
        ),
        "Douleur [cervical|e] depuis 3 jours"
    );
    assert_eq!(
        run("Douleur [lom|baire basse] x", "ci["),
        ("Douleur [|] x".into(), Mode::Insert)
    );
    assert_eq!(normal("Douleur [lom|baire basse] x", "da["), "Douleur | x");
}

#[test]
fn caw_et_ciw() {
    assert_eq!(
        run("un d|eux trois", "caw"),
        ("un |trois".into(), Mode::Insert)
    );
    assert_eq!(run("un tr|ois", "caw"), ("un|".into(), Mode::Insert));
    assert_eq!(
        run("un d|eux trois", "ciw"),
        ("un | trois".into(), Mode::Insert)
    );
    assert_eq!(normal("un d|eux trois", "diw"), "un | trois");
    assert_eq!(normal("un d|eux trois", "daw"), "un |trois");
}

#[test]
fn paires_et_guillemets() {
    for (open, close) in [('(', ')'), ('{', '}'), ('<', '>')] {
        let text = format!("f{open}a|b{close} g");
        assert_eq!(
            normal(&text, &format!("di{open}")),
            format!("f{open}|{close} g")
        );
        assert_eq!(normal(&text, &format!("da{close}")), "f| g");
    }
    assert_eq!(normal("f(a|b) g", "dib"), "f(|) g");
    assert_eq!(normal("f{a|b} g", "diB"), "f{|} g");
    assert_eq!(normal("dit \"bon|jour\" puis", "di\""), "dit \"|\" puis");
    assert_eq!(normal("dit 'bon|jour' puis", "da'"), "dit |puis");
    assert_eq!(normal("dit `bon|jour` puis", "di`"), "dit `|` puis");
}

#[test]
fn dap_et_dip() {
    let text = "Premier\npara|graphe\n\nSecond\n";
    assert_eq!(normal(text, "dap"), "|Second\n");
    assert_eq!(normal(text, "dip"), "|\nSecond\n");
    // Le registre contient des lignes : `p` les recolle dessous.
    assert_eq!(normal(text, "dapp"), "Second\n|Premier\nparagraphe\n\n");
}

#[test]
fn phrases_et_mots_larges() {
    assert_eq!(normal("Un. De|ux trois. Fin", "das"), "Un. |Fin");
    assert_eq!(normal("Un. De|ux trois. Fin", "dis"), "Un. | Fin");
    assert_eq!(normal("a,b|c d", "diW"), "| d");
    assert_eq!(normal("a,b|c d", "daW"), "|d");
}

#[test]
fn operateurs_et_mouvements() {
    assert_eq!(normal("|un deux trois quatre", "3dw"), "|quatre");
    assert_eq!(normal("|un deux trois quatre", "d2w"), "|trois quatre");
    assert_eq!(normal("|a\nb\nc", "2dd"), "|c");
    assert_eq!(normal("a|bc\nd", "d$"), "|a\nd");
    assert_eq!(normal("a|bc\nd", "D"), "|a\nd");
    assert_eq!(normal("a\n|b\nc", "dG"), "|a");
    assert_eq!(normal("a\nb\n|c", "dgg"), "|");
    assert_eq!(normal("a\n|b\nc", "dj"), "|a");
    assert_eq!(normal("ab|cd", "d0"), "|cd");
    assert_eq!(normal("|abcabc", "dtc"), "|cabc");
    assert_eq!(normal("|abcabc", "dfc"), "|abc");
    assert_eq!(normal("ab|cabc", "dFa"), "|cabc");
    assert_eq!(normal("|f(a)x", "d%"), "|x");
    assert_eq!(normal("|a\nb\n\nc", "d}"), "|\nc");
    // `dw` sur le dernier mot ne mange pas le retour à la ligne.
    assert_eq!(normal("un |deux\ntrois", "dw"), "un| \ntrois");
    assert_eq!(normal("ab|c", "dl"), "a|b");
    assert_eq!(normal("ab|c", "dh"), "a|c");
}

#[test]
fn changer() {
    // `cw` se comporte comme `ce` sur un mot.
    assert_eq!(run("|un deux", "cw"), ("| deux".into(), Mode::Insert));
    assert_eq!(run("u|n deux", "cw"), ("u| deux".into(), Mode::Insert));
    assert_eq!(
        run("|un deux trois", "2cw"),
        ("| trois".into(), Mode::Insert)
    );
    assert_eq!(run("a|bc\nd", "C"), ("a|\nd".into(), Mode::Insert));
    assert_eq!(run("a\n  b|c\nd", "cc"), ("a\n|\nd".into(), Mode::Insert));
    assert_eq!(run("a\nb|c\nd", "S"), ("a\n|\nd".into(), Mode::Insert));
    assert_eq!(run("a|bc", "s"), ("a|c".into(), Mode::Insert));
    assert_eq!(run("a|bc", "2s"), ("a|".into(), Mode::Insert));
    // `s` sur une ligne vide passe quand même en Insertion.
    assert_eq!(run("|", "s"), ("|".into(), Mode::Insert));
    assert_eq!(run("|", "C"), ("|".into(), Mode::Insert));
}

#[test]
fn sans_cible_rien_ne_change() {
    assert_eq!(normal("|sans paren", "ci("), "|sans paren");
    assert_eq!(normal("|sans paren", "di["), "|sans paren");
    assert_eq!(normal("|abc", "dfz"), "|abc");
    assert_eq!(normal("|", "dd"), "|");
    assert_eq!(normal("|", "x"), "|");
    assert_eq!(normal("|", "ciw"), "|");
    assert_eq!(normal("|", "dap"), "|");
    assert_eq!(normal("|", "J"), "|");
    assert_eq!(normal("|", "p"), "|");
}

#[test]
fn commandes_simples() {
    assert_eq!(normal("a|bcd", "x"), "a|cd");
    assert_eq!(normal("a|bcd", "2x"), "a|d");
    assert_eq!(normal("a|bc", "9x"), "|a");
    assert_eq!(normal("ab|cd", "X"), "a|cd");
    assert_eq!(normal("ab|cd", "2X"), "|cd");
    assert_eq!(normal("|abc", "X"), "|abc");
    assert_eq!(normal("|abc", "rx"), "|xbc");
    assert_eq!(normal("|abc", "2rx"), "x|xc");
    assert_eq!(normal("|abc", "5rx"), "|abc");
    assert_eq!(normal("|un\n  deux", "J"), "un| deux");
    assert_eq!(normal("|un\ndeux\ntrois", "3J"), "un deux| trois");
    assert_eq!(normal("|aBc", "~"), "A|Bc");
    assert_eq!(normal("|aBc", "3~"), "Ab|C");
    assert_eq!(normal("a|bc", "yyP"), "|abc\nabc");
    assert_eq!(normal("a|bc", "Yp"), "abc\n|abc");
    assert_eq!(normal("a|bc", "ylp"), "ab|bc");
    assert_eq!(normal("a|bc", "x3p"), "acbb|b");
}

#[test]
fn coller() {
    assert_eq!(normal("un |deux trois", "dwP"), "un deux| trois");
    assert_eq!(normal("un |deux trois", "dw$p"), "un troisdeux| ");
    assert_eq!(normal("|a\nb", "ddp"), "b\n|a");
    assert_eq!(normal("a\n|b", "ddP"), "|b\na");
    assert_eq!(normal("|a\nb", "yjGp"), "a\nb\n|a\nb");
}

#[test]
fn annuler_et_retablir() {
    let mut z = Zone::new("|un deux trois");
    z.type_keys("dw").type_keys("dw");
    assert_eq!(z.shown(), "|trois");
    z.type_keys("u");
    assert_eq!(z.shown(), "|deux trois");
    z.type_keys("u");
    assert_eq!(z.shown(), "|un deux trois");
    z.type_keys("u");
    assert_eq!(z.shown(), "|un deux trois");
    z.type_keys("<C-r>");
    assert_eq!(z.shown(), "|deux trois");
    z.type_keys("<C-r><C-r>");
    assert_eq!(z.shown(), "|trois");
}

#[test]
fn une_seance_d_insertion_s_annule_d_un_coup() {
    let mut z = Zone::new("un d|eux trois");
    z.type_keys("ciwquatre<Esc>");
    assert_eq!(z.shown(), "un quatr|e trois");
    z.type_keys("u");
    assert_eq!(z.text, "un deux trois");
    z.type_keys("<C-r>");
    assert_eq!(z.text, "un quatre trois");
}

#[test]
fn annuler_apres_un_texte_change_ailleurs() {
    let mut z = Zone::new("|abc");
    z.type_keys("x");
    // Le texte est remplacé hors de Vim (autre patient…).
    z.text = "autre".into();
    z.cursor = 0;
    z.type_keys("u");
    assert_eq!(z.shown(), "|autre");
}

#[test]
fn repeter_avec_le_point() {
    assert_eq!(normal("|un deux trois", "ciwX<Esc>w."), "X |X trois");
    assert_eq!(normal("|a\nb\nc\nd", "dd."), "|c\nd");
    assert_eq!(normal("|abcd", "x.."), "|d");
    assert_eq!(normal("|abc", "AX<Esc>."), "abcX|X");
    // Un mouvement ou une copie ne remplacent pas la dernière modification.
    assert_eq!(normal("|abcd", "xlyl."), "b|d");
    // `.` s'annule d'un coup.
    let mut z = Zone::new("|un deux trois");
    z.type_keys("ciwX<Esc>w.u");
    assert_eq!(z.text, "X deux trois");
}

#[test]
fn lecture_seule() {
    let mut z = Zone::new("un d|eux");
    z.read_only = true;
    z.type_keys("dd");
    assert_eq!(z.text, "un deux");
    z.type_keys("ciw");
    assert_eq!((z.text.as_str(), z.vim.mode()), ("un deux", Mode::Normal));
    z.type_keys("i");
    assert_eq!(z.vim.mode(), Mode::Normal);
    z.type_keys("xp");
    assert_eq!(z.text, "un deux");
    // Se déplacer et copier fonctionnent.
    z.type_keys("0yw");
    assert_eq!(z.vim.register().text, "un ");
    z.type_keys("w");
    assert_eq!(z.shown(), "un |deux");
    // Une suppression refusée ne touche pas au registre.
    z.type_keys("dw");
    assert_eq!(z.vim.register().text, "un ");
}

#[test]
fn lecture_seule_refus_signale() {
    let mut vim = Vim::new(true);
    let effect = vim.handle(T, VimKey::Char('x'), "abc", 0, None, true);
    assert!(effect.refused);
    assert_eq!(effect.edit, None);
}

// ─────────────────────────── US4 : Visuel ───────────────────────────

#[test]
fn visuel_caracteres() {
    // Scénario indépendant de l'US4.
    assert_eq!(normal("|un deux trois", "veed"), "| trois");
    assert_eq!(run("|un deux", "ve"), ("un| deux".into(), Mode::Visual));
    assert_eq!(normal("un d|eux trois", "viwd"), "un | trois");
    assert_eq!(normal("f(a|b) x", "vi(y$p"), "f(ab) xa|b");
    assert_eq!(normal("un d|eux", "viw~"), "un |DEUX");
    assert_eq!(normal("ab|cd", "vhd"), "a|d");
    assert_eq!(normal("|abc", "vl<Esc>"), "a|bc");
    assert_eq!(normal("|abc", "vlv"), "a|bc");
    assert_eq!(run("|abcd", "vlc"), ("|cd".into(), Mode::Insert));
    assert_eq!(normal("|abcd", "vlolx"), "a|cd");
    assert_eq!(normal("a|bcd", "vlohhx"), "|d");
}

#[test]
fn visuel_lignes() {
    assert_eq!(normal("|a\nb\nc", "Vjd"), "|c");
    assert_eq!(normal("a|a\nbb", "VjJ"), "aa| bb");
    assert_eq!(normal("|a\nb\nc", "Vjyjjp"), "a\nb\nc\n|a\nb");
    assert_eq!(run("a\n|bc\nd", "Vc"), ("a\n|\nd".into(), Mode::Insert));
    // `vip` passe en Visuel ligne.
    assert_eq!(
        run("a|b\nc\n\nd", "vip"),
        ("ab\nc|\n\nd".into(), Mode::VisualLine)
    );
}

#[test]
fn visuel_remplacer_par_le_registre() {
    assert_eq!(normal("|un deux", "yiwwviwp"), "un |un");
}

// ─────────────────────── Curseur visible (spec 019) ───────────────────────

/// La sélection rendue après les touches : `(curseur, autre extrémité)`.
fn shown_selection(marked: &str, spec: &str) -> (usize, Option<usize>) {
    let mut zone = Zone::new(marked);
    let mut last = Effect::default();
    for key in keys(spec) {
        last = zone
            .vim
            .handle(T, key, &zone.text, zone.cursor, None, false);
        apply(&mut zone.text, &mut zone.cursor, &last);
    }
    (last.cursor, last.selection)
}

#[test]
fn chaque_touche_change_la_revision() {
    let mut vim = Vim::new(true);
    let r0 = vim.view().revision;
    vim.handle(T, VimKey::Char('l'), "abc", 0, None, false);
    let r1 = vim.view().revision;
    vim.handle(T, VimKey::Char('l'), "abc", 1, None, false);
    assert!(r0 != r1 && r1 != vim.view().revision);
}

#[test]
fn bloc_sur_le_caractere_en_normal() {
    // « un |deux » : le bloc couvre le « d ».
    assert_eq!(shown_selection("|un deux", "w"), (3, Some(4)));
    // Un caractère sur deux octets.
    assert_eq!(shown_selection("|aé", "l"), (1, Some(3)));
    // Ligne vide ou texte vide : pas de bloc, la barre d'Iced.
    assert_eq!(shown_selection("a\n|\nb", "<Esc>"), (2, None));
    assert_eq!(shown_selection("|", "<Esc>"), (0, None));
    // Échap depuis l'Insertion : bloc sur le caractère précédent.
    assert_eq!(shown_selection("|", "iab<Esc>"), (1, Some(2)));
    // En Insertion : jamais de sélection (la barre).
    assert_eq!(shown_selection("|abc", "il"), (1, None));
}

#[test]
fn extremite_mobile_du_visuel() {
    let mut vim = Vim::new(true);
    for (k, at) in [('v', 0), ('e', 0), ('e', 1)] {
        vim.handle(T, VimKey::Char(k), "un deux", at, None, false);
    }
    assert_eq!(vim.view().cursor, Some(6));
    vim.handle(T, VimKey::Char('o'), "un deux", 7, Some(0), false);
    assert_eq!(vim.view().cursor, Some(0));
    vim.handle(T, VimKey::Esc, "un deux", 0, None, false);
    assert_eq!(vim.view().cursor, None);
}

#[test]
fn ctrl_c_copie_la_selection_meme_en_lecture_seule() {
    let mut vim = Vim::new(true);
    vim.mouse_selection(T, "un deux", 3, 7);
    let effect = vim.handle(T, VimKey::Ctrl('c'), "un deux", 7, Some(3), true);
    assert_eq!(effect.yank.map(|r| r.text).as_deref(), Some("deux"));
    assert!(!effect.refused);
    assert_eq!(vim.mode(), Mode::Normal);
}

#[test]
fn selection_souris_en_normal_passe_en_visuel() {
    let mut vim = Vim::new(true);
    vim.mouse_selection(T, "un deux", 0, 2);
    assert_eq!(vim.mode(), Mode::Visual);
    let effect = vim.handle(T, VimKey::Char('d'), "un deux", 2, Some(0), false);
    assert_eq!(effect.edit, Some((0..2, String::new())));
    assert_eq!(vim.mode(), Mode::Normal);
}

// ─────────────────────── Échap, focus, presse-papiers ───────────────────────

#[test]
fn echap_n_est_utilise_que_hors_du_mode_normal() {
    let mut vim = Vim::new(true);
    assert_eq!(vim.escape("abc", 0), None, "aucune zone active");
    vim.handle(T, VimKey::Char('i'), "abc", 1, None, false);
    let effect = vim.escape("abc", 1).expect("Insertion → Normal");
    assert_eq!(effect.cursor, 0);
    assert_eq!(vim.mode(), Mode::Normal);
    assert_eq!(
        vim.escape("abc", 0),
        None,
        "Normal : Échap ferme la fenêtre"
    );
    vim.handle(T, VimKey::Char('d'), "abc", 0, None, false);
    assert!(
        vim.escape("abc", 0).is_some(),
        "commande en cours abandonnée"
    );
    assert_eq!(vim.view().pending, "");
}

#[test]
fn nouvelle_zone_en_mode_normal() {
    let mut vim = Vim::new(true);
    vim.handle(T, VimKey::Char('i'), "", 0, None, false);
    assert_eq!(vim.mode(), Mode::Insert);
    let other = VimTarget::NotBilledReason;
    let effect = vim.handle(other, VimKey::Char('x'), "abc", 0, None, false);
    assert_eq!(vim.mode(), Mode::Normal);
    assert_eq!(vim.active(), Some(other));
    // `x` a été lu comme une commande, pas inséré.
    assert_eq!(effect.edit, Some((0..1, String::new())));
}

#[test]
fn commande_en_cours_affichee() {
    let mut vim = Vim::new(true);
    vim.handle(T, VimKey::Char('2'), "abc", 0, None, false);
    vim.handle(T, VimKey::Char('d'), "abc", 0, None, false);
    assert_eq!(vim.view().pending, "2d");
    vim.reset();
    assert_eq!(vim.view().pending, "");
    assert_eq!(vim.active(), None);
}

#[test]
fn presse_papiers_du_systeme() {
    let mut vim = Vim::new(true).with_system_clipboard(true);
    // `yy` écrit dans le presse-papiers.
    let mut effect = Effect::default();
    for k in ['y', 'y'] {
        effect = vim.handle(T, VimKey::Char(k), "abc", 0, None, false);
    }
    assert_eq!(
        effect.yank,
        Some(Register {
            text: "abc\n".into(),
            linewise: true
        })
    );
    // `p` demande le presse-papiers…
    let effect = vim.handle(T, VimKey::Char('p'), "abc", 0, None, false);
    let request = effect.paste.expect("lecture du presse-papiers");
    assert_eq!(effect.edit, None);
    // … qui contient le même texte : collé comme des lignes.
    let effect = vim.paste(T, request, Some("abc\n".into()), "abc", 0, None, false);
    assert_eq!(effect.edit, Some((3..3, "\nabc".into())));
    // Un texte copié ailleurs est collé comme des caractères.
    let effect = vim.paste(T, request, Some("XY".into()), "abc", 0, None, false);
    assert_eq!(effect.edit, Some((1..1, "XY".into())));
    assert_eq!(vim.register().text, "XY");
}

#[test]
fn collage_insertion_ctrl_v() {
    let mut vim = Vim::new(true).with_system_clipboard(true);
    vim.handle(T, VimKey::Char('i'), "ab", 1, None, false);
    let effect = vim.handle(T, VimKey::Ctrl('v'), "ab", 1, None, false);
    let request = effect.paste.expect("lecture");
    let effect = vim.paste(T, request, Some("XY".into()), "ab", 1, None, false);
    assert_eq!(effect.edit, Some((1..1, "XY".into())));
    assert_eq!(effect.cursor, 3);
}

#[test]
fn insertion_remplace_la_selection_souris() {
    let mut vim = Vim::new(true);
    vim.handle(T, VimKey::Char('i'), "abcd", 0, None, false);
    let effect = vim.handle(T, VimKey::Char('X'), "abcd", 3, Some(1), false);
    assert_eq!(effect.edit, Some((1..3, "X".into())));
    let effect = vim.handle(T, VimKey::Ctrl('c'), "abcd", 3, Some(1), false);
    assert_eq!(effect.yank.map(|r| r.text).as_deref(), Some("bc"));
}

// ─────────────────────────── Performance (SC-003) ───────────────────────────

#[test]
fn vim_performance_5000_caracteres() {
    let paragraph = "Douleur (lombaire basse) depuis trois jours, \"aiguë\" le matin.\n";
    let mut text = String::new();
    while text.len() < 5_000 {
        text.push_str(paragraph);
        if text.len().is_multiple_of(3) {
            text.push('\n');
        }
    }
    let mut zone = Zone {
        vim: Vim::new(true),
        text,
        cursor: 2_500,
        read_only: false,
    };
    zone.cursor = text::line_start(&zone.text, zone.cursor);
    let commands = [
        "dap", "u", "ci(", "x<Esc>", "j", ".", "w", "daw", "u", "ytX",
    ];
    let start = std::time::Instant::now();
    let mut n = 0;
    while n < 200 {
        for c in commands {
            zone.type_keys(c);
            n += 1;
        }
    }
    let average = start.elapsed() / n;
    assert!(
        average < std::time::Duration::from_millis(50),
        "{average:?} par commande"
    );
}

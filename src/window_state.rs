//! La taille de la fenêtre, retenue d'un lancement à l'autre.
//!
//! Elle dépend de l'écran du poste, pas du praticien ni des données : elle
//! vit donc dans un petit fichier `fenetre.json` à côté de la base (il suit
//! `OSTEO_DB`, si bien qu'une base d'essai ne touche pas la vraie fenêtre),
//! et non dans la base, qui est copiée dans les sauvegardes.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Taille minimale de la fenêtre (en deçà, l'écran ne tient plus).
pub const MIN_WIDTH: f32 = 960.0;
pub const MIN_HEIGHT: f32 = 600.0;

/// Taille au premier lancement.
const DEFAULT_WIDTH: f32 = 1280.0;
const DEFAULT_HEIGHT: f32 = 800.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            maximized: false,
        }
    }
}

impl WindowState {
    /// Lit le fichier. Absent, illisible ou invalide : taille par défaut,
    /// sans erreur (ce n'est qu'un confort).
    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .map(Self::clamped)
            .unwrap_or_default()
    }

    /// Jamais plus petit que la taille minimale (ni NaN).
    fn clamped(self) -> Self {
        let fix = |v: f32, min: f32| if v.is_finite() { v.max(min) } else { min };
        Self {
            width: fix(self.width, MIN_WIDTH),
            height: fix(self.height, MIN_HEIGHT),
            maximized: self.maximized,
        }
    }

    /// Note l'état de la fenêtre au moment de quitter. Une fenêtre
    /// maximisée garde la taille d'avant : c'est celle qu'on retrouvera en
    /// la « restaurant ».
    pub fn remember(&mut self, width: f32, height: f32, maximized: bool) {
        self.maximized = maximized;
        if !maximized {
            self.width = width;
            self.height = height;
            *self = self.clamped();
        }
    }

    /// Écrit le fichier : d'abord à côté (`.tmp`), puis renommage, pour ne
    /// jamais laisser un fichier à moitié écrit.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, path)
    }
}

/// Le fichier de la fenêtre, à côté de la base `db_path`.
pub fn path_next_to(db_path: &Path) -> PathBuf {
    db_path.with_file_name("fenetre.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un dossier propre à chaque test (jamais le vrai `fenetre.json`).
    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("osteo-fenetre-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn fichier_absent_donne_la_taille_par_defaut() {
        let path = dir("absent").join("fenetre.json");
        assert_eq!(WindowState::load(&path), WindowState::default());
    }

    #[test]
    fn json_invalide_donne_la_taille_par_defaut() {
        let path = dir("invalide").join("fenetre.json");
        std::fs::write(&path, b"{ pas du json").unwrap();
        assert_eq!(WindowState::load(&path), WindowState::default());
    }

    #[test]
    fn taille_trop_petite_ramenee_au_minimum() {
        let path = dir("petite").join("fenetre.json");
        std::fs::write(
            &path,
            br#"{"width": 300, "height": 200, "maximized": false}"#,
        )
        .unwrap();
        let state = WindowState::load(&path);
        assert_eq!((state.width, state.height), (MIN_WIDTH, MIN_HEIGHT));
    }

    #[test]
    fn maximise_garde_la_taille_d_avant() {
        let mut state = WindowState::default();
        state.remember(1600.0, 1000.0, false);
        state.remember(2560.0, 1440.0, true);
        assert_eq!(
            state,
            WindowState {
                width: 1600.0,
                height: 1000.0,
                maximized: true
            }
        );
    }

    #[test]
    fn ecrire_puis_relire() {
        let path = dir("relire").join("fenetre.json");
        let mut state = WindowState::default();
        state.remember(1600.0, 1000.0, false);
        state.save(&path).unwrap();
        assert_eq!(WindowState::load(&path), state);
    }

    #[test]
    fn ecriture_atomique_ne_laisse_pas_de_tmp() {
        let dir = dir("atomique");
        WindowState::default()
            .save(&dir.join("fenetre.json"))
            .unwrap();
        let names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, ["fenetre.json"]);
    }

    #[test]
    fn fichier_a_cote_de_la_base() {
        assert_eq!(
            path_next_to(Path::new("/tmp/essai.db")),
            Path::new("/tmp/fenetre.json")
        );
    }
}

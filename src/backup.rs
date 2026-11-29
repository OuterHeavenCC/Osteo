//! Politique de sauvegarde automatique : où, quand, combien en garder.
//!
//! - Les sauvegardes automatiques s'appellent `auto-AAAA-MM-JJ_HHMMSS.osteo`
//!   et sont rangées dans le dossier choisi dans les paramètres (par défaut à
//!   côté de la base : `~/.local/share/osteo/sauvegardes`). On n'en garde que
//!   les N dernières.
//! - Les exports manuels et les copies de sécurité prises avant une
//!   restauration portent d'autres noms : la rotation n'y touche jamais.

use std::path::{Path, PathBuf};

use chrono::{NaiveDateTime, TimeDelta};

pub const EXTENSION: &str = "osteo";
const AUTO_PREFIX: &str = "auto-";
const STAMP: &str = "%Y-%m-%d_%H%M%S";

/// Une sauvegarde automatique de plus de 20 h déclenche une nouvelle copie
/// au démarrage (une journée de travail, avec de la marge).
pub const DUE_AFTER: TimeDelta = TimeDelta::hours(20);

/// Par défaut, les sauvegardes sont rangées à côté de la base qu'elles
/// protègent : `~/.local/share/osteo/sauvegardes`, ou à côté d'une base
/// d'essai choisie avec `OSTEO_DB` (pour ne jamais mélanger les deux).
pub fn default_dir() -> PathBuf {
    crate::db::default_path()
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("sauvegardes")
}

pub fn auto_file_name(now: NaiveDateTime) -> String {
    format!("{AUTO_PREFIX}{}.{EXTENSION}", now.format(STAMP))
}

pub fn safety_file_name(now: NaiveDateTime) -> String {
    format!("avant-restauration-{}.{EXTENSION}", now.format(STAMP))
}

/// Copie de sécurité prise juste avant l'import d'une base d'un autre
/// logiciel. Comme `avant-restauration-*`, la rotation n'y touche jamais.
pub fn pre_import_file_name(now: NaiveDateTime) -> String {
    format!("avant-import-{}.{EXTENSION}", now.format(STAMP))
}

/// Copie de sécurité prise juste avant la suppression d'un patient (RGPD).
/// Comme les autres copies de sécurité, la rotation n'y touche jamais.
pub fn pre_deletion_file_name(now: NaiveDateTime) -> String {
    format!("avant-suppression-{}.{EXTENSION}", now.format(STAMP))
}

/// Copie de sécurité prise juste avant une action d'administration
/// irréversible à la main : retrait d'un praticien, suppression d'un cabinet.
/// Comme les autres copies de sécurité, la rotation n'y touche jamais.
pub fn pre_admin_file_name(now: NaiveDateTime) -> String {
    format!("avant-administration-{}.{EXTENSION}", now.format(STAMP))
}

pub fn export_file_name(now: NaiveDateTime) -> String {
    format!("Osteo-sauvegarde-{}.{EXTENSION}", now.format("%Y-%m-%d"))
}

/// Les sauvegardes automatiques d'un dossier, de la plus récente à la plus
/// ancienne. La date est lue dans le nom du fichier.
pub fn list_auto(dir: &Path) -> Vec<(PathBuf, NaiveDateTime)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut backups: Vec<(PathBuf, NaiveDateTime)> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let path = entry.path();
            let name = path.file_name()?.to_str()?;
            let stamp = name
                .strip_prefix(AUTO_PREFIX)?
                .strip_suffix(&format!(".{EXTENSION}"))?;
            let date = NaiveDateTime::parse_from_str(stamp, STAMP).ok()?;
            Some((path, date))
        })
        .collect();
    // `Reverse` inverse l'ordre : la plus récente d'abord.
    backups.sort_by_key(|(_, date)| std::cmp::Reverse(*date));
    backups
}

/// Faut-il faire une sauvegarde automatique maintenant ?
pub fn is_due(last: Option<NaiveDateTime>, now: NaiveDateTime) -> bool {
    match last {
        None => true,
        Some(last) => now - last >= DUE_AFTER,
    }
}

/// Supprime les sauvegardes automatiques au-delà des `keep` plus récentes.
/// Renvoie le nombre de fichiers supprimés.
pub fn rotate(dir: &Path, keep: usize) -> usize {
    list_auto(dir)
        .into_iter()
        .skip(keep.max(1)) // on garde toujours au moins la dernière
        .filter(|(path, _)| std::fs::remove_file(path).is_ok())
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(day: u32, hour: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 11, day)
            .unwrap()
            .and_hms_opt(hour, 0, 0)
            .unwrap()
    }

    #[test]
    fn echeance() {
        assert!(is_due(None, at(27, 9)));
        assert!(!is_due(Some(at(27, 8)), at(27, 18)));
        assert!(is_due(Some(at(26, 8)), at(27, 9)));
    }

    #[test]
    fn liste_et_rotation() {
        let dir = std::env::temp_dir().join(format!("osteo-rotation-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for day in 1..=5 {
            std::fs::write(dir.join(auto_file_name(at(day, 18))), "x").unwrap();
        }
        // Ces fichiers ne doivent jamais être touchés par la rotation.
        std::fs::write(dir.join(safety_file_name(at(1, 9))), "x").unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();

        let list = list_auto(&dir);
        assert_eq!(list.len(), 5);
        assert_eq!(list[0].1, at(5, 18), "la plus récente en premier");

        assert_eq!(rotate(&dir, 3), 2);
        let kept: Vec<NaiveDateTime> = list_auto(&dir).into_iter().map(|(_, d)| d).collect();
        assert_eq!(kept, vec![at(5, 18), at(4, 18), at(3, 18)]);
        assert!(dir.join(safety_file_name(at(1, 9))).exists());
        assert!(dir.join("notes.txt").exists());
    }

    #[test]
    fn la_copie_avant_import_echappe_a_la_rotation() {
        let dir =
            std::env::temp_dir().join(format!("osteo-rotation-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let before_import = dir.join(pre_import_file_name(at(1, 8)));
        assert!(
            before_import
                .to_string_lossy()
                .ends_with("avant-import-2026-11-01_080000.osteo")
        );
        std::fs::write(&before_import, "x").unwrap();
        for day in 2..6 {
            std::fs::write(dir.join(auto_file_name(at(day, 8))), "x").unwrap();
        }
        assert_eq!(rotate(&dir, 1), 3);
        assert!(before_import.exists());
    }

    #[test]
    fn la_copie_avant_suppression_echappe_a_la_rotation() {
        let dir =
            std::env::temp_dir().join(format!("osteo-rotation-suppression-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let before = dir.join(pre_deletion_file_name(at(1, 8)));
        assert!(
            before
                .to_string_lossy()
                .ends_with("avant-suppression-2026-11-01_080000.osteo")
        );
        std::fs::write(&before, "x").unwrap();
        for day in 2..6 {
            std::fs::write(dir.join(auto_file_name(at(day, 8))), "x").unwrap();
        }
        assert_eq!(rotate(&dir, 1), 3);
        assert!(before.exists());
    }

    #[test]
    fn la_copie_avant_administration_echappe_a_la_rotation() {
        let dir = std::env::temp_dir().join(format!("osteo-rotation-admin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let before = dir.join(pre_admin_file_name(at(1, 8)));
        assert!(
            before
                .to_string_lossy()
                .ends_with("avant-administration-2026-11-01_080000.osteo")
        );
        std::fs::write(&before, "x").unwrap();
        for day in 2..6 {
            std::fs::write(dir.join(auto_file_name(at(day, 8))), "x").unwrap();
        }
        assert_eq!(rotate(&dir, 1), 3);
        assert!(before.exists());
    }
}

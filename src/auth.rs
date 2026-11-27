//! Mots de passe des praticiens.
//!
//! On ne stocke jamais un mot de passe, seulement son **empreinte** Argon2
//! (l'algorithme recommandé aujourd'hui). Une empreinte ressemble à
//! `$argon2id$v=19$m=19456,t=2,p=1$<sel>$<hachage>` : elle contient un sel
//! aléatoire, si bien que deux mots de passe identiques ont des empreintes
//! différentes, et il est impossible de revenir au mot de passe d'origine.

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};

/// Longueur minimale : ce sont des données de santé.
pub const MIN_LENGTH: usize = 8;

/// Calcule l'empreinte d'un mot de passe.
pub fn hash(password: &str) -> String {
    Argon2::default()
        .hash_password(password.as_bytes())
        .expect("le hachage Argon2 avec les paramètres par défaut n'échoue pas")
        .to_string()
}

/// Le mot de passe correspond-il à l'empreinte enregistrée ?
pub fn verify(password: &str, stored_hash: &str) -> bool {
    match PasswordHash::new(stored_hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false, // empreinte illisible : on refuse
    }
}

/// Contrôle un nouveau mot de passe saisi deux fois.
pub fn validate_new(password: &str, confirmation: &str) -> Result<(), String> {
    if password.chars().count() < MIN_LENGTH {
        return Err(format!(
            "Le mot de passe doit contenir au moins {MIN_LENGTH} caractères."
        ));
    }
    if password != confirmation {
        return Err("Les deux mots de passe ne correspondent pas.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hachage_et_verification() {
        let h = hash("correct horse");
        assert!(h.starts_with("$argon2id$"));
        assert!(verify("correct horse", &h));
        assert!(!verify("Correct horse", &h));
        // Sel aléatoire : deux empreintes du même mot de passe diffèrent.
        assert_ne!(h, hash("correct horse"));
        assert!(!verify("x", "pas une empreinte"));
    }

    #[test]
    fn regles_du_nouveau_mot_de_passe() {
        assert!(validate_new("court", "court").is_err());
        assert!(validate_new("assez long", "different").is_err());
        assert!(validate_new("assez long", "assez long").is_ok());
    }
}

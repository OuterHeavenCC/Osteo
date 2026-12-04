//! Le mot de passe de la messagerie, rangé dans le trousseau du système
//! (GNOME Keyring / KWallet sous Linux, Trousseau macOS, Gestionnaire
//! d'identifiants Windows). Il n'est jamais écrit dans la base Osteo, donc
//! jamais dans les sauvegardes.

use std::fmt;

/// Service du trousseau pour le mot de passe de la messagerie.
#[cfg_attr(test, allow(dead_code))]
pub const MAIL_SERVICE: &str = "osteo-smtp";
/// Service du trousseau pour la connexion sans saisie (spec 004).
#[cfg_attr(test, allow(dead_code))]
pub const LOGIN_SERVICE: &str = "osteo-login";

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(test, allow(dead_code))]
pub enum SecretError {
    /// Pas de trousseau utilisable (session sans Secret Service…).
    Unavailable(String),
}

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SecretError::Unavailable(detail) => write!(
                f,
                "Aucun trousseau sécurisé n'est disponible : ouvrez une session GNOME ou KDE, ou installez gnome-keyring ({detail})."
            ),
        }
    }
}

/// Où ranger les mots de passe (le vrai trousseau, ou la mémoire en test).
pub trait SecretStore: Send + Sync {
    /// `Ok(None)` : aucun mot de passe enregistré pour cette clé.
    fn get(&self, key: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, key: &str, password: &str) -> Result<(), SecretError>;
    fn delete(&self, key: &str) -> Result<(), SecretError>;
}

/// Le trousseau du système. (Jamais utilisé par les tests, qui prennent
/// `MemorySecrets`.)
/// Le trousseau du système, sous un service donné (`MAIL_SERVICE`,
/// `LOGIN_SERVICE`) : les deux usages restent séparés.
#[cfg_attr(test, allow(dead_code))]
pub struct KeyringStore {
    service: &'static str,
}

#[cfg_attr(test, allow(dead_code))]
impl KeyringStore {
    pub fn new(service: &'static str) -> Self {
        Self { service }
    }

    fn entry(&self, key: &str) -> Result<keyring::Entry, SecretError> {
        keyring::Entry::new(self.service, key).map_err(|e| SecretError::Unavailable(e.to_string()))
    }
}

impl SecretStore for KeyringStore {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        match self.entry(key)?.get_password() {
            Ok(password) => Ok(Some(password)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(SecretError::Unavailable(e.to_string())),
        }
    }

    fn set(&self, key: &str, password: &str) -> Result<(), SecretError> {
        self.entry(key)?
            .set_password(password)
            .map_err(|e| SecretError::Unavailable(e.to_string()))
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        match self.entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(SecretError::Unavailable(e.to_string())),
        }
    }
}

/// Un trousseau qui échoue toujours, pour tester le repli (trousseau absent).
#[cfg(test)]
pub struct BrokenSecrets;

#[cfg(test)]
impl SecretStore for BrokenSecrets {
    fn get(&self, _: &str) -> Result<Option<String>, SecretError> {
        Err(SecretError::Unavailable("pas de trousseau (test)".into()))
    }
    fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
        Err(SecretError::Unavailable("pas de trousseau (test)".into()))
    }
    fn delete(&self, _: &str) -> Result<(), SecretError> {
        Err(SecretError::Unavailable("pas de trousseau (test)".into()))
    }
}

/// Un trousseau en mémoire, pour les tests.
#[cfg(test)]
#[derive(Default)]
pub struct MemorySecrets(pub std::sync::Mutex<std::collections::HashMap<String, String>>);

#[cfg(test)]
impl SecretStore for MemorySecrets {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        Ok(self.0.lock().unwrap().get(key).cloned())
    }

    fn set(&self, key: &str, password: &str) -> Result<(), SecretError> {
        self.0
            .lock()
            .unwrap()
            .insert(key.to_string(), password.to_string());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.0.lock().unwrap().remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trousseau_en_memoire() {
        let s = MemorySecrets::default();
        assert_eq!(s.get("a@b"), Ok(None));
        s.set("a@b", "secret").unwrap();
        assert_eq!(s.get("a@b"), Ok(Some("secret".into())));
        s.delete("a@b").unwrap();
        s.delete("a@b").unwrap();
        assert_eq!(s.get("a@b"), Ok(None));
    }
}

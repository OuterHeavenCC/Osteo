//! Images importées par l'utilisateur (tampon, signature).
//!
//! Elles sont stockées **dans la base** (donc dans les sauvegardes) et sont
//! **immuables** : chaque import crée une nouvelle image avec un numéro
//! définitif. Une facture garde le numéro des images en vigueur à son
//! émission, et se régénère ainsi toujours à l'identique, même si l'on
//! change de tampon plus tard.

/// Les formats acceptés (ceux que Typst sait placer dans un PDF).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpg,
    Pdf,
}

impl ImageFormat {
    /// Le code utilisé en base et par Typst (`image(…, format: "png")`).
    pub fn code(self) -> &'static str {
        match self {
            ImageFormat::Png => "png",
            ImageFormat::Jpg => "jpg",
            ImageFormat::Pdf => "pdf",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "png" => Some(ImageFormat::Png),
            "jpg" => Some(ImageFormat::Jpg),
            "pdf" => Some(ImageFormat::Pdf),
            _ => None,
        }
    }

    /// Reconnaît le format d'après les premiers octets du fichier (sa
    /// « signature »), plutôt que d'après son extension, qui peut mentir.
    pub fn detect(data: &[u8]) -> Option<Self> {
        if data.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(ImageFormat::Png)
        } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(ImageFormat::Jpg)
        } else if data.starts_with(b"%PDF") {
            Some(ImageFormat::Pdf)
        } else {
            None
        }
    }
}

/// Taille maximale acceptée : un tampon scanné n'a pas besoin de plus.
pub const MAX_SIZE: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct StoredImage {
    pub format: ImageFormat,
    pub data: Vec<u8>,
}

impl StoredImage {
    /// Contrôle un fichier importé : taille et format.
    pub fn from_file_bytes(data: Vec<u8>) -> Result<Self, String> {
        if data.len() > MAX_SIZE {
            return Err(format!(
                "fichier trop lourd ({} Mo, 5 Mo au maximum)",
                data.len() / (1024 * 1024)
            ));
        }
        let format = ImageFormat::detect(&data)
            .ok_or("format non reconnu : utilisez une image PNG ou JPEG, ou un PDF")?;
        Ok(Self { format, data })
    }
}

/// Une image PNG de 1×1 pixel transparent, pour les tests.
#[cfg(test)]
pub const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0B, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x60, 0x00, 0x02, 0x00,
    0x00, 0x05, 0x00, 0x01, 0x7A, 0x5E, 0xAB, 0x3F, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44,
    0xAE, 0x42, 0x60, 0x82,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_du_format() {
        assert_eq!(ImageFormat::detect(TINY_PNG), Some(ImageFormat::Png));
        assert_eq!(
            ImageFormat::detect(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(ImageFormat::Jpg)
        );
        assert_eq!(ImageFormat::detect(b"%PDF-1.7\n"), Some(ImageFormat::Pdf));
        assert_eq!(ImageFormat::detect(b"GIF89a"), None);
    }

    #[test]
    fn fichiers_refuses() {
        assert!(StoredImage::from_file_bytes(b"bonjour".to_vec()).is_err());
        let mut huge = TINY_PNG.to_vec();
        huge.resize(MAX_SIZE + 1, 0);
        assert!(
            StoredImage::from_file_bytes(huge)
                .unwrap_err()
                .contains("trop lourd")
        );
    }
}

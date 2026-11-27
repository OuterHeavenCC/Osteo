//! Documents joints au dossier d'un patient (comptes rendus, ordonnances,
//! photos…).
//!
//! Le contenu du fichier est gardé **dans la base** : il fait donc partie
//! des sauvegardes, et reste consultable même si le fichier d'origine a
//! disparu de l'ordinateur. Contrairement aux images du tampon, un document
//! peut être renommé ou supprimé.

use chrono::{NaiveDate, NaiveDateTime};

// Les formats acceptés sont les mêmes que pour le tampon : on réutilise
// leur détection d'après le contenu du fichier.
pub use super::image::ImageFormat;

/// Taille maximale d'un document : assez pour un compte rendu scanné ou une
/// photo prise au téléphone.
pub const MAX_SIZE: usize = 20 * 1024 * 1024;

/// Un document tel qu'affiché dans la liste : tout **sauf** le contenu, qui
/// n'est lu qu'au moment de l'ouvrir (la liste reste rapide).
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub id: i64,
    pub patient_id: i64,
    pub name: String,
    pub date: NaiveDate,
    /// Vide : pas de description.
    pub description: String,
    pub format: ImageFormat,
    /// Taille du contenu, en octets.
    pub size: usize,
    /// Praticien qui a ajouté le document.
    pub added_by: Option<i64>,
    pub added_at: NaiveDateTime,
}

/// Ce que le praticien saisit pour un document.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentFields {
    pub name: String,
    pub date: NaiveDate,
    pub description: String,
}

/// Le contenu d'un fichier importé, déjà contrôlé.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentFile {
    pub format: ImageFormat,
    pub data: Vec<u8>,
}

impl DocumentFile {
    /// Contrôle un fichier choisi par l'utilisateur : ni vide, ni trop
    /// lourd, et d'un format reconnu d'après son contenu (l'extension peut
    /// mentir).
    pub fn from_file_bytes(data: Vec<u8>) -> Result<Self, String> {
        if data.is_empty() {
            return Err("fichier vide ou illisible".to_string());
        }
        // Le fichier n'est lu que jusqu'à `MAX_SIZE + 1` octets : on ne
        // connaît donc pas sa taille exacte, seulement qu'il dépasse.
        if data.len() > MAX_SIZE {
            return Err("fichier trop lourd (20 Mo au maximum)".to_string());
        }
        let format = ImageFormat::detect(&data)
            .ok_or("format non reconnu : utilisez un PDF, ou une image JPEG ou PNG")?;
        Ok(Self { format, data })
    }
}

/// Nom proposé pour un document : le nom du fichier, sans son extension.
pub fn default_name(file_name: &str) -> String {
    // `rsplit_once` coupe au dernier point ; un nom commençant par un point
    // (« .profile ») n'a pas d'extension.
    match file_name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_string(),
        _ => file_name.to_string(),
    }
}

/// Nom de la copie écrite sur le disque pour ouvrir le document :
/// `<id>-<nom>.<extension>`. Le numéro évite que deux documents de même nom
/// s'écrasent ; les caractères interdits dans un nom de fichier sont
/// remplacés par `_`.
pub fn file_name(document: &Document) -> String {
    let clean: String = document
        .name
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || matches!(ch, ' ' | '_' | '-') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let clean = if clean.is_empty() {
        "document".to_string()
    } else {
        clean
    };
    format!("{}-{clean}.{}", document.id, document.format.code())
}

/// Le type affiché dans la liste.
pub fn kind_label(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Pdf => "PDF",
        ImageFormat::Jpg => "Image JPEG",
        ImageFormat::Png => "Image PNG",
    }
}

/// Une taille lisible, à la française : « 2 Ko », « 1,2 Mo ».
pub fn human_size(bytes: usize) -> String {
    const KO: usize = 1024;
    const MO: usize = 1024 * 1024;
    if bytes < MO {
        format!("{} Ko", bytes.div_ceil(KO).max(1))
    } else {
        // Dixièmes de Mo, arrondis, en entiers : pas de flottant.
        let tenths = (bytes * 10 + MO / 2) / MO;
        format!("{},{} Mo", tenths / 10, tenths % 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::image::TINY_PNG;

    fn document(id: i64, name: &str, format: ImageFormat) -> Document {
        Document {
            id,
            patient_id: 1,
            name: name.to_string(),
            date: NaiveDate::from_ymd_opt(2026, 3, 12).unwrap(),
            description: String::new(),
            format,
            size: 0,
            added_by: None,
            added_at: NaiveDate::from_ymd_opt(2026, 3, 12)
                .unwrap()
                .and_hms_opt(9, 0, 0)
                .unwrap(),
        }
    }

    #[test]
    fn fichiers_acceptes() {
        let png = DocumentFile::from_file_bytes(TINY_PNG.to_vec()).unwrap();
        assert_eq!(png.format, ImageFormat::Png);
        let pdf = DocumentFile::from_file_bytes(b"%PDF-1.7\n".to_vec()).unwrap();
        assert_eq!(pdf.format, ImageFormat::Pdf);
    }

    #[test]
    fn fichiers_refuses() {
        assert_eq!(
            DocumentFile::from_file_bytes(Vec::new()).unwrap_err(),
            "fichier vide ou illisible"
        );
        assert!(
            DocumentFile::from_file_bytes(b"GIF89a".to_vec())
                .unwrap_err()
                .contains("format non reconnu")
        );
        // Un « .pdf » qui n'est que du texte : c'est le contenu qui compte.
        assert!(DocumentFile::from_file_bytes(b"pas un PDF".to_vec()).is_err());
        let mut huge = b"%PDF".to_vec();
        huge.resize(MAX_SIZE + 1, 0);
        assert!(
            DocumentFile::from_file_bytes(huge)
                .unwrap_err()
                .contains("20 Mo au maximum")
        );
    }

    #[test]
    fn nom_par_defaut() {
        assert_eq!(default_name("radio lombaire.pdf"), "radio lombaire");
        assert_eq!(default_name("scan.2026.jpg"), "scan.2026");
        assert_eq!(default_name("sans_extension"), "sans_extension");
        assert_eq!(default_name(".cache"), ".cache");
    }

    #[test]
    fn nom_de_la_copie() {
        let d = document(7, " Radio L4/L5 : face ", ImageFormat::Jpg);
        assert_eq!(file_name(&d), "7-Radio L4_L5 _ face.jpg");
        assert_eq!(
            file_name(&document(3, "Écho épaule", ImageFormat::Pdf)),
            "3-Écho épaule.pdf"
        );
        assert_eq!(
            file_name(&document(4, "", ImageFormat::Png)),
            "4-document.png"
        );
    }

    #[test]
    fn type_et_taille() {
        assert_eq!(kind_label(ImageFormat::Pdf), "PDF");
        assert_eq!(kind_label(ImageFormat::Jpg), "Image JPEG");
        assert_eq!(kind_label(ImageFormat::Png), "Image PNG");
        assert_eq!(human_size(2048), "2 Ko");
        assert_eq!(human_size(10), "1 Ko");
        assert_eq!(human_size(1_258_291), "1,2 Mo");
        assert_eq!(human_size(20 * 1024 * 1024), "20,0 Mo");
    }
}

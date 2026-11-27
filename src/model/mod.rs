//! Les données métier (patients, consultations, factures…), sans aucune
//! dépendance à l'interface graphique.

pub mod cabinet;
pub mod consultation;
pub mod image;
pub mod invoice;
pub mod money;
pub mod patient;
pub mod practitioner;
pub mod settings;

pub use consultation::Consultation;
pub use invoice::Invoice;
pub use money::Amount;
pub use cabinet::Cabinet;
pub use patient::Patient;
pub use practitioner::Practitioner;
pub use settings::Settings;

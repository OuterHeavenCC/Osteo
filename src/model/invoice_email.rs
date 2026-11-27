//! Les envois de factures par e-mail : une tentative = une ligne
//! d'historique, réussie ou non.

use chrono::NaiveDateTime;

#[derive(Debug, Clone, PartialEq)]
pub struct InvoiceEmail {
    pub id: i64,
    pub invoice_id: i64,
    pub practitioner_id: i64,
    pub sent_at: NaiveDateTime,
    pub recipient: String,
    pub ok: bool,
    /// Cause de l'échec, en français (vide si l'envoi a réussi).
    pub error: String,
}

/// Ce qu'affiche le bouton d'envoi d'une facture.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum EmailStatus {
    /// Jamais envoyée.
    #[default]
    Never,
    /// Dernier envoi réussi, à cette date.
    Sent(NaiveDateTime),
    /// La dernière tentative a échoué, pour cette raison.
    Failed(String),
}

impl EmailStatus {
    /// L'état d'une facture d'après son historique (dans n'importe quel ordre).
    pub fn from_history<'a>(history: impl IntoIterator<Item = &'a InvoiceEmail>) -> Self {
        let mut list: Vec<&InvoiceEmail> = history.into_iter().collect();
        list.sort_by_key(|e| (e.sent_at, e.id));
        match list.last() {
            None => EmailStatus::Never,
            Some(last) if !last.ok => EmailStatus::Failed(last.error.clone()),
            Some(last) => EmailStatus::Sent(last.sent_at),
        }
    }
}

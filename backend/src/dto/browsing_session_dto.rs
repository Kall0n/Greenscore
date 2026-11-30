//! Entrées et sorties de `POST /plugin/sessions` (CDCT §7.3, ADR-007, ticket #35).
//!
//! Le plugin envoie la session en un seul appel à l'arrêt. Les champs d'une page
//! reprennent ceux de `monitored_website` (CDCT §5.6) : domaine seul, mesures
//! brutes, aucune empreinte calculée par le plugin.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Une page mesurée pendant la session.
#[derive(Debug, Clone, Deserialize)]
pub struct SessionPageInput {
    /// Nom de domaine seul (par exemple `lemonde.fr`), jamais l'URL complète.
    pub url_domain: String,
    /// Nombre de requêtes de la page.
    pub queries_quantity: u16,
    /// Octets réellement transférés (`transferSize`), base du calcul.
    pub data_transferred: u32,
    /// Taille des ressources décodées, en octets.
    pub resources: u32,
    /// Temps de chargement, en secondes.
    pub loading_time: f32,
    /// Nombre d'éléments du DOM, pour la note EcoIndex (#41).
    #[serde(default)]
    pub dom_size: Option<u32>,
}

/// Corps de `POST /plugin/sessions`. Dates au format ISO 8601 en UTC
/// (`2026-11-06T09:00:00Z`).
#[derive(Debug, Clone, Deserialize)]
pub struct CreateSessionRequest {
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub ended_at: OffsetDateTime,
    /// Code pays ISO 3166-1 alpha-2 choisi dans les réglages du plugin (ADR-005).
    pub country: String,
    pub pages: Vec<SessionPageInput>,
}

/// Cumul d'un domaine sur la session, tel que renvoyé au plugin.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DomainTotal {
    pub url_domain: String,
    pub co2_g: f64,
    pub pages: u32,
    /// Octets cumulés, pour les agrégats journaliers (non renvoyé au plugin).
    #[serde(skip)]
    pub data_transferred: u64,
}

/// Récapitulatif de la session (CDCT §7.3). Le contrôleur y ajoutera
/// `success` et l'identifiant de la session enregistrée.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionSummary {
    pub page_count: u32,
    pub total_co2_g: f64,
    /// Domaines triés du plus émetteur au moins émetteur.
    pub by_domain: Vec<DomainTotal>,
}

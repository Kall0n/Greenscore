//! Sessions de navigation multipages (CDCT §6.1, ADR-007, ticket #35).
//!
//! Le plugin garde les pages de la session et les envoie en un seul appel à
//! l'arrêt. Ce service fait tout ce qui ne dépend pas de la base :
//! 1. vérifier la demande (période, pays, nombre de pages, domaines, mesures) ;
//! 2. recalculer chaque page avec `CarbonService`, sans reprendre les chiffres
//!    du plugin ;
//! 3. cumuler par domaine, en unités entières de 0,1 mg pour que les totaux
//!    soient exacts et identiques aux colonnes `DECIMAL(10,4)`.
//!
//! Il reste à enregistrer la session, ses mesures (`monitored_website` avec
//! `session_id`) et les agrégats journaliers en une seule transaction, une fois
//! la migration du CDCT §5.6 en place (ticket #34).

use std::collections::HashMap;

use time::Duration;

use crate::dto::browsing_session_dto::{
    CreateSessionRequest, DomainTotal, SessionPageInput, SessionSummary,
};
use crate::error::AppError;
use crate::service::carbon_service::CarbonService;
use crate::service::intensity_service::{Intensity, IntensityService};

/// Durée maximale d'une session : au-delà, elle a probablement été oubliée.
pub const MAX_SESSION_DURATION: Duration = Duration::hours(24);
/// Nombre maximal de pages dans un envoi.
pub const MAX_PAGES_PER_SESSION: usize = 5_000;
/// Longueur maximale d'un nom de domaine (colonne `VARCHAR(253)`, RFC 1035).
pub const MAX_DOMAIN_LENGTH: usize = 253;

/// Une page recalculée, prête à être enregistrée dans `monitored_website`.
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedPage {
    pub url_domain: String,
    pub queries_quantity: u16,
    pub data_transferred: u32,
    pub resources: u32,
    pub loading_time: f32,
    pub dom_size: Option<u32>,
    /// Intensité appliquée, colonne `carbon_intensity SMALLINT UNSIGNED` (gCO2e/kWh).
    pub carbon_intensity: u16,
    /// Empreinte en unités de 0,1 mg, colonne `carbon_footprint DECIMAL(10,4)`.
    pub carbon_footprint_units: u64,
}

/// Une session vérifiée et recalculée, prête à être enregistrée.
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedSession {
    pub started_at: time::OffsetDateTime,
    pub ended_at: time::OffsetDateTime,
    /// Code pays en majuscules, colonne `country CHAR(2)`.
    pub country: String,
    pub pages: Vec<ComputedPage>,
    pub summary: SessionSummary,
}

pub struct BrowsingSessionService;

impl BrowsingSessionService {
    /// Vérifie la demande, recalcule chaque page et cumule par domaine.
    /// Une demande incohérente est refusée en entier.
    pub fn compute(request: &CreateSessionRequest) -> Result<ComputedSession, AppError> {
        Self::check_period(request)?;
        Self::check_page_count(request.pages.len())?;
        let country = Self::normalize_country(&request.country)
            .ok_or_else(|| AppError::BadRequest("errors.session.invalid_country".to_string()))?;

        let intensity = IntensityService::default_for_country(Some(&country));
        let pages = request
            .pages
            .iter()
            .map(|page| Self::compute_page(page, &intensity))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(ComputedSession {
            started_at: request.started_at,
            ended_at: request.ended_at,
            country,
            summary: Self::summarize(&pages),
            pages,
        })
    }

    /// Ne garde que le nom d'hôte, en minuscules, sans point final. Refuse tout
    /// ce qui n'est pas un nom de domaine ASCII (punycode pour les accents) :
    /// une URL complète, un chemin, un port ou des espaces sont des erreurs du
    /// plugin (CDCT §5.5, règle 2).
    pub fn normalize_domain(raw: &str) -> Option<String> {
        let domain = raw.trim().trim_end_matches('.').to_ascii_lowercase();
        let valid_chars = domain
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
        let valid_labels = domain
            .split('.')
            .all(|label| !label.is_empty() && !label.starts_with('-') && !label.ends_with('-'));

        (!domain.is_empty() && domain.len() <= MAX_DOMAIN_LENGTH && valid_chars && valid_labels)
            .then_some(domain)
    }

    /// Code pays sur deux lettres, en majuscules (colonne `CHAR(2)`, ADR-005).
    pub fn normalize_country(raw: &str) -> Option<String> {
        let code = raw.trim().to_ascii_uppercase();
        (code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase())).then_some(code)
    }

    fn check_period(request: &CreateSessionRequest) -> Result<(), AppError> {
        if request.ended_at < request.started_at {
            return Err(AppError::BadRequest(
                "errors.session.invalid_period".to_string(),
            ));
        }
        if request.ended_at - request.started_at > MAX_SESSION_DURATION {
            return Err(AppError::BadRequest("errors.session.too_long".to_string()));
        }
        Ok(())
    }

    fn check_page_count(count: usize) -> Result<(), AppError> {
        // Le CDCT (§5.3) : une session contient au moins une mesure.
        if count == 0 {
            return Err(AppError::BadRequest("errors.session.empty".to_string()));
        }
        if count > MAX_PAGES_PER_SESSION {
            return Err(AppError::BadRequest(
                "errors.session.too_many_pages".to_string(),
            ));
        }
        Ok(())
    }

    fn compute_page(
        page: &SessionPageInput,
        intensity: &Intensity,
    ) -> Result<ComputedPage, AppError> {
        let url_domain = Self::normalize_domain(&page.url_domain)
            .ok_or_else(|| AppError::BadRequest("errors.session.invalid_domain".to_string()))?;
        if !page.loading_time.is_finite() || page.loading_time < 0.0 {
            return Err(AppError::BadRequest(
                "errors.session.invalid_measure".to_string(),
            ));
        }

        let estimate =
            CarbonService::estimate(u64::from(page.data_transferred), intensity.gco2e_per_kwh);
        let carbon_footprint_units =
            CarbonService::to_storage_units(estimate.gco2e).ok_or_else(|| {
                AppError::InternalServerError("errors.session.invalid_estimate".to_string())
            })?;

        Ok(ComputedPage {
            url_domain,
            queries_quantity: page.queries_quantity,
            data_transferred: page.data_transferred,
            resources: page.resources,
            loading_time: page.loading_time,
            dom_size: page.dom_size,
            // Les intensités réelles restent très en dessous de 65 535 gCO2e/kWh.
            carbon_intensity: intensity.gco2e_per_kwh.round() as u16,
            carbon_footprint_units,
        })
    }

    fn summarize(pages: &[ComputedPage]) -> SessionSummary {
        // Cumul en unités entières de 0,1 mg : (pages, octets, unités) par domaine.
        let mut by_domain: HashMap<&str, (u32, u64, u64)> = HashMap::new();
        for page in pages {
            let entry = by_domain.entry(page.url_domain.as_str()).or_default();
            entry.0 += 1;
            entry.1 = entry.1.saturating_add(u64::from(page.data_transferred));
            entry.2 = entry.2.saturating_add(page.carbon_footprint_units);
        }

        let mut by_domain: Vec<(String, u32, u64, u64)> = by_domain
            .into_iter()
            .map(|(domain, (count, bytes, units))| (domain.to_string(), count, bytes, units))
            .collect();
        by_domain.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| a.0.cmp(&b.0)));

        let total_units = pages
            .iter()
            .fold(0u64, |sum, p| sum.saturating_add(p.carbon_footprint_units));

        SessionSummary {
            // Borné par MAX_PAGES_PER_SESSION, tient dans un u32.
            page_count: pages.len() as u32,
            total_co2_g: CarbonService::storage_units_to_grams(total_units),
            by_domain: by_domain
                .into_iter()
                .map(|(url_domain, pages, data_transferred, units)| DomainTotal {
                    url_domain,
                    co2_g: CarbonService::storage_units_to_grams(units),
                    pages,
                    data_transferred,
                })
                .collect(),
        }
    }
}

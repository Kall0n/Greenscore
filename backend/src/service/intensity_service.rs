//! Intensité carbone de l'électricité (gCO2e/kWh) : classe IntensityService du
//! CDCT (§5.3, tableau 5).
//!
//! Le CDCT prévoit que l'API interroge Electricity Maps, avec la clé secrète
//! côté serveur et un cache d'une heure par zone (ADR-002, ADR-005, ticket #42),
//! et qu'elle prenne une valeur par défaut en cas d'échec, jamais -1 (#5).
//!
//! Ce module fournit cette valeur par défaut : la moyenne annuelle du pays
//! (Ember, republiée par la Green Web Foundation dans @tgwf/co2, 208 pays,
//! licence CC BY-SA 4.0). Le fichier `data/grid-intensity.json` est embarqué
//! dans le binaire : la valeur est disponible même sans réseau ni clé.
//! L'appel à Electricity Maps se placera devant, sans changer `CarbonService`.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::service::carbon_service::GLOBAL_GRID_INTENSITY;

#[derive(Deserialize)]
struct GridIntensityFile {
    data: HashMap<String, f64>,
}

static ANNUAL_AVERAGES: LazyLock<HashMap<String, f64>> = LazyLock::new(|| {
    let file: GridIntensityFile =
        serde_json::from_str(include_str!("../../data/grid-intensity.json"))
            .expect("le fichier embarqué data/grid-intensity.json doit être un JSON valide");
    file.data
});

/// Origine de la valeur d'intensité retenue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntensitySource {
    /// Moyenne annuelle du pays (Ember).
    CountryAnnualAverage,
    /// Pays absent ou inconnu : moyenne mondiale du SWDM v4.
    WorldAverage,
}

/// Intensité retenue pour un calcul.
#[derive(Debug, Clone, PartialEq)]
pub struct Intensity {
    pub gco2e_per_kwh: f64,
    /// Code pays ISO 3166-1 alpha-2 en majuscules, `None` pour la moyenne mondiale.
    pub country: Option<String>,
    pub source: IntensitySource,
}

pub struct IntensityService;

impl IntensityService {
    /// Valeur par défaut pour un pays (code ISO 3166-1 alpha-2, « fr » accepté).
    /// Un pays absent ou inconnu donne la moyenne mondiale, jamais une valeur
    /// négative.
    pub fn default_for_country(country: Option<&str>) -> Intensity {
        let code = country.map(|raw| raw.trim().to_ascii_uppercase());
        match code.and_then(|code| ANNUAL_AVERAGES.get(&code).map(|value| (code, *value))) {
            Some((code, value)) => Intensity {
                gco2e_per_kwh: value,
                country: Some(code),
                source: IntensitySource::CountryAnnualAverage,
            },
            None => Intensity {
                gco2e_per_kwh: GLOBAL_GRID_INTENSITY,
                country: None,
                source: IntensitySource::WorldAverage,
            },
        }
    }

    /// Nombre de pays couverts par la valeur par défaut.
    pub fn known_country_count() -> usize {
        ANNUAL_AVERAGES.len()
    }
}

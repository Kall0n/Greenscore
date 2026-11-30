//! Calcul de l'empreinte carbone d'une page : classe CarbonCalculator du CDCT
//! (§5.3, tableau 5, ADR-002 et ADR-003).
//!
//! Modèle Sustainable Web Design v4 : octets réellement transférés -> kWh -> gCO2e,
//! avec 10^9 octets par Go (#4). Il remplace le forfait de 0,15 Wh par requête de
//! la V2 (#2). Les résultats sont comparés à @tgwf/co2 par les vecteurs de
//! `tests/fixtures/swdm-vectors.json`.
//!
//! - Fonctionnement réseau et terminal : intensité de la zone de l'utilisateur,
//!   fournie par `IntensityService`.
//! - Fonctionnement data center : moyenne mondiale (le pays du serveur est inconnu).
//! - Fabrication (tous les segments) : moyenne mondiale.
//!
//! La note de page (EcoIndex, ADR-004) est calculée à part (ticket #41).
//!
//! Source : <https://sustainablewebdesign.org/estimating-digital-emissions/>

/// Version du modèle. Toute modification d'une constante impose une nouvelle
/// version et la régénération des vecteurs de test.
pub const MODEL_VERSION: &str = "swdm4-ember-v1";

/// Le SWDM raisonne en gigaoctets décimaux (10^9 octets), pas en Gio (#4).
pub const BYTES_PER_GB: f64 = 1e9;

/// Intensité carbone mondiale retenue par le SWDM v4 (gCO2e/kWh, Ember).
pub const GLOBAL_GRID_INTENSITY: f64 = 494.0;

/// Les empreintes sont stockées en `DECIMAL(10,4)` (CDCT §5.6) : 4 décimales,
/// soit une précision de 0,1 mg.
pub const STORAGE_UNITS_PER_GRAM: f64 = 10_000.0;

/// Valeur par segment : kWh par Go pour les constantes, gCO2e pour une estimation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segments {
    pub data_center: f64,
    pub network: f64,
    pub device: f64,
}

/// Énergie de fonctionnement par Go transféré (kWh/Go).
pub const OPERATIONAL_KWH_PER_GB: Segments = Segments {
    data_center: 0.055,
    network: 0.059,
    device: 0.08,
};

/// Énergie de fabrication ramenée au Go transféré (kWh/Go).
pub const EMBODIED_KWH_PER_GB: Segments = Segments {
    data_center: 0.012,
    network: 0.013,
    device: 0.081,
};

/// Détail de l'empreinte en gCO2e.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Breakdown {
    pub operational: Segments,
    pub embodied: Segments,
}

/// Résultat d'une estimation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    /// Empreinte totale en gCO2e.
    pub gco2e: f64,
    pub breakdown: Breakdown,
    /// Intensité appliquée au fonctionnement réseau et terminal (gCO2e/kWh).
    pub grid_intensity: f64,
}

pub struct CarbonService;

impl CarbonService {
    /// Estime l'empreinte de `bytes` octets transférés, avec `user_intensity`
    /// (gCO2e/kWh) pour le fonctionnement du réseau et du terminal.
    pub fn estimate(bytes: u64, user_intensity: f64) -> Estimate {
        let gb = bytes as f64 / BYTES_PER_GB;

        let operational = Segments {
            data_center: gb * OPERATIONAL_KWH_PER_GB.data_center * GLOBAL_GRID_INTENSITY,
            network: gb * OPERATIONAL_KWH_PER_GB.network * user_intensity,
            device: gb * OPERATIONAL_KWH_PER_GB.device * user_intensity,
        };
        let embodied = Segments {
            data_center: gb * EMBODIED_KWH_PER_GB.data_center * GLOBAL_GRID_INTENSITY,
            network: gb * EMBODIED_KWH_PER_GB.network * GLOBAL_GRID_INTENSITY,
            device: gb * EMBODIED_KWH_PER_GB.device * GLOBAL_GRID_INTENSITY,
        };

        // Même ordre d'addition que CO2.js, pour obtenir les mêmes flottants.
        let gco2e = operational.data_center
            + embodied.data_center
            + (operational.network + embodied.network)
            + (operational.device + embodied.device);

        Estimate {
            gco2e,
            breakdown: Breakdown {
                operational,
                embodied,
            },
            grid_intensity: user_intensity,
        }
    }

    /// Convertit des gCO2e en unités de stockage entières (dix-millièmes de
    /// gramme). Additionner ces entiers donne des totaux exacts, identiques à
    /// ceux que la base calculerait sur les colonnes `DECIMAL(10,4)`.
    /// Renvoie `None` pour une valeur négative ou non finie.
    pub fn to_storage_units(gco2e: f64) -> Option<u64> {
        if !gco2e.is_finite() || gco2e < 0.0 {
            return None;
        }
        Some((gco2e * STORAGE_UNITS_PER_GRAM).round() as u64)
    }

    /// Unités de stockage -> grammes, avec 4 décimales.
    pub fn storage_units_to_grams(units: u64) -> f64 {
        units as f64 / STORAGE_UNITS_PER_GRAM
    }
}

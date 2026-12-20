//! Note de page EcoIndex A à G (CDCT v2 §4.3 tableau 5, ADR-004, ticket #41).
//!
//! Remplace les paliers fixes de 0,25 gCO2e de `green_score.rs` (constat C6)
//! par l'algorithme de référence publié par le Collectif Conception Numérique
//! Responsable (`cnumr/ecoindex`, `cnumr/ecoindex_python`).
//!
//! Trois métriques entrent dans le calcul :
//! - `dom` : nombre d'éléments du DOM (poids 3) ;
//! - `requests` : nombre de requêtes HTTP/HTTPS (poids 2) ;
//! - `size_kb` : poids transféré en kilo-octets (`bytes / 1024.0`, poids 1).
//!
//! Formule : `score = 100 - 5 * (3 * q_dom + 2 * q_req + q_size) / 6`,
//! avec interpolation linéaire dans les 21 vigintiles de référence.
//!
//! Source : <https://github.com/cnumr/ecoindex_python>

use std::fmt;

/// Nombre d'octets par kilo-octet attendu par les quantiles de poids EcoIndex.
pub const BYTES_PER_KB: f64 = 1024.0;

/// Vigintiles de référence pour le nombre d'éléments du DOM (`cnumr/ecoindex`).
pub const QUANTILES_DOM: [f64; 21] = [
    0.0, 47.0, 75.0, 159.0, 233.0, 298.0, 358.0, 417.0, 476.0, 537.0, 603.0, 674.0, 753.0, 843.0,
    949.0, 1076.0, 1237.0, 1459.0, 1801.0, 2479.0, 594601.0,
];

/// Vigintiles de référence pour le nombre de requêtes HTTP (`cnumr/ecoindex`).
pub const QUANTILES_REQ: [f64; 21] = [
    0.0, 2.0, 15.0, 25.0, 34.0, 42.0, 49.0, 56.0, 63.0, 70.0, 78.0, 86.0, 95.0, 105.0, 117.0,
    130.0, 147.0, 170.0, 205.0, 281.0, 3920.0,
];

/// Vigintiles de référence pour le poids transféré en kB (`cnumr/ecoindex`).
pub const QUANTILES_SIZE: [f64; 21] = [
    0.0, 1.37, 144.7, 319.53, 479.46, 631.97, 783.38, 937.91, 1098.62, 1265.47, 1448.32, 1648.27,
    1876.08, 2142.06, 2465.37, 2866.31, 3401.59, 4155.73, 5400.08, 8037.54, 223212.26,
];

/// Note environnementale EcoIndex d'une page, de `A` (meilleure) à `G`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EcoIndexGrade {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
}

impl EcoIndexGrade {
    /// Convertit un score EcoIndex (0 à 100) en lettre A à G selon les seuils
    /// officiels `cnumr/ecoindex`.
    pub fn from_score(score: f64) -> Self {
        if score > 75.0 {
            Self::A
        } else if score > 65.0 {
            Self::B
        } else if score > 50.0 {
            Self::C
        } else if score > 35.0 {
            Self::D
        } else if score > 20.0 {
            Self::E
        } else if score > 5.0 {
            Self::F
        } else {
            Self::G
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
        }
    }

    /// Clé de traduction utilisée par l'application web (`green_score.rs`).
    pub fn nomination_key(self) -> &'static str {
        match self {
            Self::A => "nominations.page.A",
            Self::B => "nominations.page.B",
            Self::C => "nominations.page.C",
            Self::D => "nominations.page.D",
            Self::E => "nominations.page.E",
            Self::F => "nominations.page.F",
            Self::G => "nominations.page.G",
        }
    }
}

impl fmt::Display for EcoIndexGrade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Résultat complet d'une évaluation EcoIndex.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EcoIndexResult {
    /// Score EcoIndex compris entre 0.0 et 100.0.
    pub score: f64,
    /// Note de A à G déduite du score.
    pub grade: EcoIndexGrade,
}

pub struct EcoIndexService;

impl EcoIndexService {
    /// Calcule le score et la note EcoIndex à partir de la taille du DOM, du
    /// nombre de requêtes et du poids en **kilo-octets** (`size_kb`).
    ///
    /// Les valeurs négatives ou non finies pour `size_kb` sont ramenées à `0.0`.
    pub fn compute(dom: u32, requests: u32, size_kb: f64) -> EcoIndexResult {
        let safe_size_kb = if size_kb.is_finite() && size_kb > 0.0 {
            size_kb
        } else {
            0.0
        };

        let q_dom = Self::compute_quantile(&QUANTILES_DOM, f64::from(dom));
        let q_req = Self::compute_quantile(&QUANTILES_REQ, f64::from(requests));
        let q_size = Self::compute_quantile(&QUANTILES_SIZE, safe_size_kb);

        let raw_score = 100.0 - 5.0 * (3.0 * q_dom + 2.0 * q_req + q_size) / 6.0;
        let score = raw_score.clamp(0.0, 100.0);

        EcoIndexResult {
            score,
            grade: EcoIndexGrade::from_score(score),
        }
    }

    /// Variante pratique prenant le poids transféré en **octets** (comme
    /// `data_transferred` dans l'API), converti en kilo-octets (`bytes / 1024`).
    pub fn compute_from_bytes(dom: u32, requests: u32, size_bytes: u64) -> EcoIndexResult {
        Self::compute(dom, requests, size_bytes as f64 / BYTES_PER_KB)
    }

    /// Interpolation linéaire dans une table de quantiles croissante.
    fn compute_quantile(quantiles: &[f64; 21], value: f64) -> f64 {
        if value <= quantiles[0] {
            return 0.0;
        }
        for i in 1..quantiles.len() {
            if value < quantiles[i] {
                let lower = quantiles[i - 1];
                let upper = quantiles[i];
                return (i - 1) as f64 + (value - lower) / (upper - lower);
            }
        }
        (quantiles.len() - 1) as f64
    }
}

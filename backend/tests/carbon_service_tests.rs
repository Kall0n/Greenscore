//! Tests de non-régression du modèle SWD v4 contre @tgwf/co2 (ADR-003, ticket #40).
//!
//! `fixtures/swdm-vectors.json` est généré avec CO2.js (@tgwf/co2 0.19.0) par
//! le module de calcul JavaScript. Ces tests ne touchent pas la base.

use backend::service::carbon_service::{CarbonService, GLOBAL_GRID_INTENSITY, MODEL_VERSION};
use backend::service::intensity_service::{IntensityService, IntensitySource};
use serde::Deserialize;

#[derive(Deserialize)]
struct Vectors {
    model_version: String,
    tolerance_gco2e: f64,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    bytes: u64,
    country: Option<String>,
    expected: Expected,
}

#[derive(Deserialize)]
struct Expected {
    gco2e: f64,
    segments: Option<ExpectedBreakdown>,
}

#[derive(Deserialize)]
struct ExpectedBreakdown {
    operational: ExpectedSegments,
    embodied: ExpectedSegments,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExpectedSegments {
    data_center: f64,
    network: f64,
    device: f64,
}

fn vectors() -> Vectors {
    serde_json::from_str(include_str!("fixtures/swdm-vectors.json"))
        .expect("fixtures/swdm-vectors.json doit être un JSON valide")
}

fn assert_close(name: &str, what: &str, actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{name} / {what} : obtenu {actual}, attendu {expected} (tolérance {tolerance})"
    );
}

#[test]
fn les_vecteurs_viennent_de_la_meme_version_du_modele() {
    assert_eq!(vectors().model_version, MODEL_VERSION);
}

#[test]
fn chaque_cas_correspond_a_co2js() {
    let vectors = vectors();
    let tol = vectors.tolerance_gco2e;
    assert!(!vectors.cases.is_empty());

    for case in &vectors.cases {
        let intensity = IntensityService::default_for_country(case.country.as_deref());
        let result = CarbonService::estimate(case.bytes, intensity.gco2e_per_kwh);
        let name = case.name.as_str();

        assert_close(name, "total", result.gco2e, case.expected.gco2e, tol);

        if let Some(seg) = &case.expected.segments {
            let op = result.breakdown.operational;
            let emb = result.breakdown.embodied;
            assert_close(
                name,
                "fonct. data center",
                op.data_center,
                seg.operational.data_center,
                tol,
            );
            assert_close(
                name,
                "fonct. réseau",
                op.network,
                seg.operational.network,
                tol,
            );
            assert_close(
                name,
                "fonct. terminal",
                op.device,
                seg.operational.device,
                tol,
            );
            assert_close(
                name,
                "fab. data center",
                emb.data_center,
                seg.embodied.data_center,
                tol,
            );
            assert_close(name, "fab. réseau", emb.network, seg.embodied.network, tol);
            assert_close(name, "fab. terminal", emb.device, seg.embodied.device, tol);
        }
    }
}

#[test]
fn zero_octet_donne_zero_gramme() {
    assert_eq!(CarbonService::estimate(0, 44.18).gco2e, 0.0);
}

#[test]
fn le_go_est_decimal_et_pas_binaire() {
    // 10^9 octets = 1 Go exactement (#4) : 0,30 kWh/Go x 494 gCO2e/kWh.
    let result = CarbonService::estimate(1_000_000_000, GLOBAL_GRID_INTENSITY);
    assert!((result.gco2e - 0.3 * GLOBAL_GRID_INTENSITY).abs() < 1e-9);
}

#[test]
fn intensite_par_defaut_d_un_pays_connu() {
    let fr = IntensityService::default_for_country(Some(" fr "));
    assert_eq!(fr.country.as_deref(), Some("FR"));
    assert_eq!(fr.source, IntensitySource::CountryAnnualAverage);
    assert!(fr.gco2e_per_kwh > 0.0 && fr.gco2e_per_kwh < GLOBAL_GRID_INTENSITY);
}

#[test]
fn pays_inconnu_ou_absent_donne_la_moyenne_mondiale_jamais_moins_un() {
    for country in [None, Some("ZZ"), Some(""), Some("   ")] {
        let intensity = IntensityService::default_for_country(country);
        assert_eq!(intensity.country, None, "{country:?}");
        assert_eq!(
            intensity.source,
            IntensitySource::WorldAverage,
            "{country:?}"
        );
        assert_eq!(
            intensity.gco2e_per_kwh, GLOBAL_GRID_INTENSITY,
            "{country:?}"
        );
    }
}

#[test]
fn toutes_les_intensites_sont_positives() {
    assert!(IntensityService::known_country_count() >= 200);
    for code in ["FR", "DE", "PL", "US", "GB", "CN", "IN", "BR"] {
        let intensity = IntensityService::default_for_country(Some(code));
        assert_eq!(
            intensity.source,
            IntensitySource::CountryAnnualAverage,
            "{code}"
        );
        assert!(intensity.gco2e_per_kwh > 0.0, "{code}");
    }
}

#[test]
fn conversion_vers_les_colonnes_decimal_10_4() {
    assert_eq!(CarbonService::to_storage_units(0.0), Some(0));
    assert_eq!(CarbonService::to_storage_units(0.017_135_004), Some(171));
    assert_eq!(CarbonService::to_storage_units(1.234_56), Some(12_346));
    assert_eq!(CarbonService::to_storage_units(-0.1), None);
    assert_eq!(CarbonService::to_storage_units(f64::NAN), None);
    assert_eq!(CarbonService::to_storage_units(f64::INFINITY), None);
    assert_eq!(CarbonService::storage_units_to_grams(12_346), 1.2346);
}

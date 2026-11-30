//! Tests du socle des sessions de navigation (CDCT §6.1 et §7.3, ticket #35).
//! Sans base de données.

use backend::dto::browsing_session_dto::{CreateSessionRequest, SessionPageInput};
use backend::error::AppError;
use backend::service::browsing_session_service::{
    BrowsingSessionService, MAX_PAGES_PER_SESSION, MAX_SESSION_DURATION,
};
use backend::service::carbon_service::CarbonService;
use backend::service::intensity_service::IntensityService;
use time::{Duration, OffsetDateTime};

/// L'exemple de requête du CDCT, §7.3.
const CDCT_EXAMPLE: &str = r#"{
    "started_at": "2026-11-06T09:00:00Z",
    "ended_at": "2026-11-06T09:25:00Z",
    "country": "FR",
    "pages": [
        { "url_domain": "amazon.fr", "queries_quantity": 112, "data_transferred": 4800000,
          "resources": 6100000, "loading_time": 2.6, "dom_size": 2900 },
        { "url_domain": "amazon.fr", "queries_quantity": 40, "data_transferred": 1200000,
          "resources": 2300000, "loading_time": 0.9, "dom_size": 2100 }
    ]
}"#;

fn cdct_example() -> CreateSessionRequest {
    serde_json::from_str(CDCT_EXAMPLE).expect("l'exemple du CDCT doit être un JSON valide")
}

fn page(domain: &str, bytes: u32) -> SessionPageInput {
    SessionPageInput {
        url_domain: domain.to_string(),
        queries_quantity: 30,
        data_transferred: bytes,
        resources: bytes * 2,
        loading_time: 1.2,
        dom_size: Some(1_200),
    }
}

fn session(pages: Vec<SessionPageInput>) -> CreateSessionRequest {
    let started_at = OffsetDateTime::from_unix_timestamp(1_796_029_200).unwrap();
    CreateSessionRequest {
        started_at,
        ended_at: started_at + Duration::minutes(40),
        country: "FR".to_string(),
        pages,
    }
}

fn error_key(result: Result<impl std::fmt::Debug, AppError>) -> String {
    match result {
        Err(AppError::BadRequest(key)) => key,
        other => panic!("BadRequest attendu, obtenu {other:?}"),
    }
}

#[test]
fn l_exemple_du_cdct_est_accepte_et_recalcule() {
    let computed = BrowsingSessionService::compute(&cdct_example()).expect("session valide");

    assert_eq!(computed.country, "FR");
    assert_eq!(computed.summary.page_count, 2);
    assert_eq!(computed.summary.by_domain.len(), 1);
    assert_eq!(computed.summary.by_domain[0].url_domain, "amazon.fr");
    assert_eq!(computed.summary.by_domain[0].pages, 2);
    assert_eq!(computed.summary.by_domain[0].data_transferred, 6_000_000);

    // Chaque page est recalculée à partir des octets transférés.
    let fr = IntensityService::default_for_country(Some("FR"));
    let expected = CarbonService::estimate(4_800_000, fr.gco2e_per_kwh);
    assert_eq!(
        computed.pages[0].carbon_footprint_units,
        CarbonService::to_storage_units(expected.gco2e).unwrap()
    );
    assert_eq!(
        computed.pages[0].carbon_intensity,
        fr.gco2e_per_kwh.round() as u16
    );
}

#[test]
fn la_reponse_a_la_forme_prevue_par_le_cdct() {
    let computed = BrowsingSessionService::compute(&cdct_example()).expect("session valide");
    let body = serde_json::to_value(&computed.summary).expect("sérialisable");

    assert_eq!(body["page_count"], 2);
    assert!(body["total_co2_g"].is_f64());
    assert_eq!(body["by_domain"][0]["url_domain"], "amazon.fr");
    assert_eq!(body["by_domain"][0]["pages"], 2);
    assert!(body["by_domain"][0]["co2_g"].is_f64());
    // Les octets cumulés servent aux agrégats, pas à la réponse.
    assert!(body["by_domain"][0].get("data_transferred").is_none());
}

#[test]
fn les_domaines_sont_cumules_et_tries_du_plus_emetteur_au_moins_emetteur() {
    let computed = BrowsingSessionService::compute(&session(vec![
        page("fr.wikipedia.org", 596_000),
        page("www.youtube.com", 4_200_000),
        page("fr.wikipedia.org", 300_000),
    ]))
    .expect("session valide");

    let domains: Vec<_> = computed
        .summary
        .by_domain
        .iter()
        .map(|d| (d.url_domain.as_str(), d.pages))
        .collect();
    assert_eq!(domains, [("www.youtube.com", 1), ("fr.wikipedia.org", 2)]);
}

#[test]
fn le_total_est_exactement_la_somme_des_pages() {
    let pages = (0..40)
        .map(|i| page(&format!("site{}.example", i % 7), 123_457 * (i + 1)))
        .collect();
    let computed = BrowsingSessionService::compute(&session(pages)).expect("session valide");

    let sum_pages: u64 = computed
        .pages
        .iter()
        .map(|p| p.carbon_footprint_units)
        .sum();
    let sum_domains: f64 = computed.summary.by_domain.iter().map(|d| d.co2_g).sum();
    assert_eq!(
        computed.summary.total_co2_g,
        CarbonService::storage_units_to_grams(sum_pages)
    );
    assert!((computed.summary.total_co2_g - sum_domains).abs() < 1e-9);
}

#[test]
fn le_pays_est_un_code_sur_deux_lettres() {
    assert_eq!(
        BrowsingSessionService::normalize_country(" fr ").as_deref(),
        Some("FR")
    );
    for refused in ["", "F", "FRA", "France", "F1", "é1"] {
        assert_eq!(
            BrowsingSessionService::normalize_country(refused),
            None,
            "{refused:?}"
        );
    }

    let mut request = session(vec![page("example.com", 1_000)]);
    request.country = "France".to_string();
    assert_eq!(
        error_key(BrowsingSessionService::compute(&request)),
        "errors.session.invalid_country"
    );
}

#[test]
fn un_pays_bien_forme_mais_inconnu_prend_la_moyenne_mondiale() {
    let mut request = session(vec![page("example.com", 1_000_000)]);
    request.country = "ZZ".to_string();
    let computed = BrowsingSessionService::compute(&request).expect("session valide");

    let world = IntensityService::default_for_country(None);
    let expected = CarbonService::estimate(1_000_000, world.gco2e_per_kwh);
    assert_eq!(computed.country, "ZZ");
    assert_eq!(
        computed.pages[0].carbon_footprint_units,
        CarbonService::to_storage_units(expected.gco2e).unwrap()
    );
}

#[test]
fn seul_le_nom_de_domaine_est_garde() {
    let normalize = BrowsingSessionService::normalize_domain;
    assert_eq!(
        normalize(" WWW.Example.COM. ").as_deref(),
        Some("www.example.com")
    );
    assert_eq!(
        normalize("xn--crme-brle-b2a.fr").as_deref(),
        Some("xn--crme-brle-b2a.fr")
    );

    for refused in [
        "",
        "   ",
        "https://lemonde.fr",
        "lemonde.fr/international",
        "lemonde.fr?page=2",
        "lemonde.fr:443",
        "le monde.fr",
        "a..b",
        "-lemonde.fr",
        "crème.fr",
    ] {
        assert_eq!(
            normalize(refused),
            None,
            "{refused:?} aurait dû être refusé"
        );
    }
    assert_eq!(normalize(&"a".repeat(254)), None);
}

#[test]
fn une_url_complete_fait_refuser_la_session() {
    let request = session(vec![page("https://lemonde.fr/compte?id=42", 1_000)]);
    assert_eq!(
        error_key(BrowsingSessionService::compute(&request)),
        "errors.session.invalid_domain"
    );
}

#[test]
fn un_temps_de_chargement_invalide_fait_refuser_la_session() {
    for value in [-1.0, f32::NAN, f32::INFINITY] {
        let mut request = session(vec![page("example.com", 1_000)]);
        request.pages[0].loading_time = value;
        assert_eq!(
            error_key(BrowsingSessionService::compute(&request)),
            "errors.session.invalid_measure"
        );
    }
}

#[test]
fn la_periode_doit_etre_coherente() {
    let mut inverted = session(vec![page("example.com", 1_000)]);
    inverted.ended_at = inverted.started_at - Duration::seconds(1);
    assert_eq!(
        error_key(BrowsingSessionService::compute(&inverted)),
        "errors.session.invalid_period"
    );

    let mut too_long = session(vec![page("example.com", 1_000)]);
    too_long.ended_at = too_long.started_at + MAX_SESSION_DURATION + Duration::seconds(1);
    assert_eq!(
        error_key(BrowsingSessionService::compute(&too_long)),
        "errors.session.too_long"
    );
}

#[test]
fn le_nombre_de_pages_est_borne() {
    assert_eq!(
        error_key(BrowsingSessionService::compute(&session(vec![]))),
        "errors.session.empty"
    );

    let too_many = (0..=MAX_PAGES_PER_SESSION)
        .map(|_| page("example.com", 1_000))
        .collect();
    assert_eq!(
        error_key(BrowsingSessionService::compute(&session(too_many))),
        "errors.session.too_many_pages"
    );
}

#[test]
fn une_date_qui_n_est_pas_au_format_iso_est_refusee_a_la_lecture() {
    let json = CDCT_EXAMPLE.replace("2026-11-06T09:00:00Z", "06/11/2026 09:00");
    assert!(serde_json::from_str::<CreateSessionRequest>(&json).is_err());
}

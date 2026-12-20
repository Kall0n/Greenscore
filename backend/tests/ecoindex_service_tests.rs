use backend::service::ecoindex_service::{EcoIndexGrade, EcoIndexService};

const EPSILON: f64 = 1e-9;

#[test]
fn zero_metrics_yield_perfect_score_and_grade_a() {
    let result = EcoIndexService::compute(0, 0, 0.0);
    assert!((result.score - 100.0).abs() < EPSILON);
    assert_eq!(result.grade, EcoIndexGrade::A);
    assert_eq!(result.grade.as_str(), "A");
    assert_eq!(result.grade.nomination_key(), "nominations.page.A");
}

#[test]
fn extreme_metrics_yield_zero_score_and_grade_g() {
    let result = EcoIndexService::compute(1_000_000, 10_000, 500_000.0);
    assert!((result.score - 0.0).abs() < EPSILON);
    assert_eq!(result.grade, EcoIndexGrade::G);
    assert_eq!(result.grade.as_str(), "G");
    assert_eq!(result.grade.nomination_key(), "nominations.page.G");
}

#[test]
fn exact_median_quantiles_yield_score_50_and_grade_d() {
    // 10e vigintile de chaque table : q_dom = 10, q_req = 10, q_size = 10
    // score = 100 - 5 * (30 + 20 + 10) / 6 = 50.0 -> seuil > 50 pour C, donc D
    let result = EcoIndexService::compute(603, 78, 1448.32);
    assert!((result.score - 50.0).abs() < EPSILON);
    assert_eq!(result.grade, EcoIndexGrade::D);
}

#[test]
fn reference_light_page_matches_cnumr_formula() {
    // DOM = 159 (q=3), REQ = 15 (q=2), SIZE = 319.53 kB (q=3)
    // score = 100 - 5 * (3*3 + 2*2 + 3) / 6 = 100 - 5 * 16 / 6 = 86.666666...
    let result = EcoIndexService::compute(159, 15, 319.53);
    let expected = 100.0 - 5.0 * 16.0 / 6.0;
    assert!((result.score - expected).abs() < EPSILON);
    assert_eq!(result.grade, EcoIndexGrade::A);
}

#[test]
fn reference_interpolated_page_matches_cnumr_formula() {
    // DOM = 250 : entre 233 (q=4) et 298 (q=5) -> 4 + 17/65
    // REQ = 45  : entre 42 (q=5) et 49 (q=6)   -> 5 + 3/7
    // SIZE = 1024 kB : entre 937.91 (q=7) et 1098.62 (q=8) -> 7 + 86.09/160.71
    let q_dom = 4.0 + (250.0 - 233.0) / (298.0 - 233.0);
    let q_req = 5.0 + (45.0 - 42.0) / (49.0 - 42.0);
    let q_size = 7.0 + (1024.0 - 937.91) / (1098.62 - 937.91);
    let expected = 100.0 - 5.0 * (3.0 * q_dom + 2.0 * q_req + q_size) / 6.0;

    let result = EcoIndexService::compute(250, 45, 1024.0);
    assert!((result.score - expected).abs() < EPSILON);
    // score ≈ 74.02 -> ]65 ; 75] => B
    assert_eq!(result.grade, EcoIndexGrade::B);
}

#[test]
fn compute_from_bytes_converts_using_1024_bytes_per_kb() {
    let from_kb = EcoIndexService::compute(300, 40, 1024.0);
    let from_bytes = EcoIndexService::compute_from_bytes(300, 40, 1_048_576);
    assert!((from_kb.score - from_bytes.score).abs() < EPSILON);
    assert_eq!(from_kb.grade, from_bytes.grade);
}

#[test]
fn non_finite_or_negative_size_is_treated_as_zero() {
    let zero = EcoIndexService::compute(100, 10, 0.0);
    let neg = EcoIndexService::compute(100, 10, -50.0);
    let nan = EcoIndexService::compute(100, 10, f64::NAN);

    assert!((zero.score - neg.score).abs() < EPSILON);
    assert!((zero.score - nan.score).abs() < EPSILON);
}

#[test]
fn heavier_page_never_gets_higher_score() {
    let light = EcoIndexService::compute(120, 15, 250.0);
    let medium = EcoIndexService::compute(600, 70, 1500.0);
    let heavy = EcoIndexService::compute(2500, 220, 6000.0);

    assert!(light.score > medium.score);
    assert!(medium.score > heavy.score);
    assert!(light.grade < medium.grade);
    assert!(medium.grade < heavy.grade);
}

#[test]
fn grade_boundaries_match_official_thresholds() {
    assert_eq!(EcoIndexGrade::from_score(75.01), EcoIndexGrade::A);
    assert_eq!(EcoIndexGrade::from_score(75.0), EcoIndexGrade::B);
    assert_eq!(EcoIndexGrade::from_score(65.01), EcoIndexGrade::B);
    assert_eq!(EcoIndexGrade::from_score(65.0), EcoIndexGrade::C);
    assert_eq!(EcoIndexGrade::from_score(50.01), EcoIndexGrade::C);
    assert_eq!(EcoIndexGrade::from_score(50.0), EcoIndexGrade::D);
    assert_eq!(EcoIndexGrade::from_score(35.01), EcoIndexGrade::D);
    assert_eq!(EcoIndexGrade::from_score(35.0), EcoIndexGrade::E);
    assert_eq!(EcoIndexGrade::from_score(20.01), EcoIndexGrade::E);
    assert_eq!(EcoIndexGrade::from_score(20.0), EcoIndexGrade::F);
    assert_eq!(EcoIndexGrade::from_score(5.01), EcoIndexGrade::F);
    assert_eq!(EcoIndexGrade::from_score(5.0), EcoIndexGrade::G);
    assert_eq!(EcoIndexGrade::from_score(0.0), EcoIndexGrade::G);
}

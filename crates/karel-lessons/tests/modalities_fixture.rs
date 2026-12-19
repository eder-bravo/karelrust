use std::path::PathBuf;

use karel_core::{Coord, Limits};
use karel_lessons::{
    AuditDecision, AuditSubmission, ChallengeRule, ConfidenceLevel, ExpectedAnswer,
    FARO_BASE_BEEPERS, FARO_PATH_LEN, FaroProgramId, Mission, ModalityKind, PredictionSubmission,
    PrivacyPolicy, RefutationCheck, RefutationConstraints, Round, evaluate_construye_suite,
    faro_world,
};
use serde_json::Value;

fn load_fixture(rel: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(rel);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("failed to parse {}: {e}", path.display()))
}

#[test]
fn modalities_fixture_and_helpers() {
    let rubrics = load_fixture("fixtures/rubrics/modalidades_v0.1.json");
    let faro = load_fixture("fixtures/motor/faro_base.json");
    let limits = Limits::default();

    // Privacy by default matches fixture.
    let policy = PrivacyPolicy::default();
    assert_eq!(
        policy.store_personal_responses_by_default,
        rubrics["privacy"]["store_personal_responses_by_default"]
            .as_bool()
            .unwrap()
    );
    assert_eq!(
        policy.offline_only,
        rubrics["privacy"]["offline_only"].as_bool().unwrap()
    );

    // All 4 modalities present.
    let mods = rubrics["modalities"].as_array().unwrap();
    let expected_ids = [
        ModalityKind::Predice.id(),
        ModalityKind::Construye.id(),
        ModalityKind::Audita.id(),
        ModalityKind::Refuta.id(),
    ];
    for id in expected_ids {
        assert!(mods.iter().any(|m| m["id"].as_str() == Some(id)));
    }

    // Round & Mission construction works with privacy defaults.
    let mission = Mission {
        id: "ruta_del_faro".to_owned(),
        title: "Ruta del faro".to_owned(),
        description: "Recorrer 9 casillas recogiendo todas las fichas.".to_owned(),
        world_width: 4,
        world_height: 3,
        privacy: PrivacyPolicy::default(),
    };
    let round = Round {
        id: "faro_predice_1".to_owned(),
        mission_id: mission.id.clone(),
        modality: ModalityKind::Predice,
        initial_world: faro_world(FARO_BASE_BEEPERS).unwrap(),
        allowed_rules: vec![ChallengeRule {
            id: "if_pick_one".to_owned(),
            label: "Si hay ficha, recoger una".to_owned(),
            include_last_cell: true,
            description: "if next_to_beeper { pick_beeper }".to_owned(),
        }],
        hints: vec![],
        expected_answer: ExpectedAnswer::PredictedBag(4),
        required_evidence: vec!["predicted_bag".to_owned(), "actual_bag".to_owned()],
        privacy: PrivacyPolicy::default(),
    };
    assert!(!round.privacy.store_personal_responses_by_default);

    // Predice: must lock before run.
    let unlocked = PredictionSubmission {
        predicted_bag: 4,
        locked_before_run: false,
        reviewed_defect_step: false,
    };
    assert!(unlocked.evaluate(4).is_err());
    let locked = PredictionSubmission {
        predicted_bag: 4,
        locked_before_run: true,
        reviewed_defect_step: true,
    };
    let pred_eval = locked.evaluate(4).unwrap();
    assert!(pred_eval.is_exact_match);
    assert_eq!(pred_eval.delta, 0);

    // Construye: same unedited rule across the 5 reference maps.
    let ref_maps_json = faro["prototype_reference_maps"].as_array().unwrap();
    let owned_maps: Vec<(String, [u32; FARO_PATH_LEN])> = ref_maps_json
        .iter()
        .map(|m| {
            let id = m["id"].as_str().unwrap().to_owned();
            let arr: [u32; FARO_PATH_LEN] = m["beepers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as u32)
                .collect::<Vec<_>>()
                .try_into()
                .unwrap();
            (id, arr)
        })
        .collect();
    let map_refs: Vec<(&str, [u32; FARO_PATH_LEN])> =
        owned_maps.iter().map(|(s, b)| (s.as_str(), *b)).collect();

    let eval_while =
        evaluate_construye_suite(FaroProgramId::WhilePickAll, &map_refs, &limits).unwrap();
    assert_eq!(eval_while.maps_passed, 5);
    assert_eq!(eval_while.maps_total, 5);
    assert!(eval_while.failed_map_ids.is_empty());

    let eval_if = evaluate_construye_suite(FaroProgramId::IfPickOne, &map_refs, &limits).unwrap();
    assert_eq!(eval_if.maps_passed, 3);
    assert_eq!(eval_if.failed_map_ids, vec!["base", "dos_en_misma"]);

    let eval_skip =
        evaluate_construye_suite(FaroProgramId::ClearAllExceptLast, &map_refs, &limits).unwrap();
    assert_eq!(eval_skip.maps_passed, 3);
    assert_eq!(eval_skip.failed_map_ids, vec!["base", "solo_en_faro"]);

    // Audita validation using thresholds from fixture.
    let audita_cfg = &mods[2]["allowed_inputs"];
    let min_tests = audita_cfg["min_tests_before_decision"].as_u64().unwrap() as usize;
    let max_chars = audita_cfg["justification_max_chars"].as_u64().unwrap() as usize;
    let bad_audit = AuditSubmission {
        decision: AuditDecision::Reject,
        confidence: ConfidenceLevel::High,
        tests_executed: vec![],
        justification: "Falla".to_owned(),
    };
    assert!(bad_audit.validate(min_tests, max_chars).is_err());
    let good_audit = AuditSubmission {
        decision: AuditDecision::Reject,
        confidence: ConfidenceLevel::High,
        tests_executed: vec!["dos_en_misma".to_owned()],
        justification: "Con 2 fichas en (4,1), la regla `if` deja 1 ficha sin recoger.".to_owned(),
    };
    assert!(good_audit.validate(min_tests, max_chars).is_ok());

    // Refuta checks using fixture minimal totals.
    let refuta_min = &mods[3]["domain_constraints"]["minimal_counterexample_total_beepers"];
    let if_constraints = RefutationConstraints::faro_default_for(FaroProgramId::IfPickOne);
    assert_eq!(
        if_constraints.minimal_total_beepers,
        Some(refuta_min["if_pick_one"].as_u64().unwrap() as u32)
    );
    let min_if = RefutationCheck::verify_faro(
        FaroProgramId::IfPickOne,
        [0, 0, 0, 2, 0, 0, 0, 0, 0],
        &if_constraints,
        &limits,
    )
    .unwrap();
    assert!(min_if.map_valid_within_constraints);
    assert!(min_if.reproduces_failure);
    assert!(min_if.is_minimal_counterexample);
    assert_eq!(min_if.first_defect.unwrap().cell, Coord::new(4, 1));

    // Invalid value (3) and empty map rejected by constraints.
    let invalid_val = RefutationCheck::verify_faro(
        FaroProgramId::IfPickOne,
        [0, 0, 0, 3, 0, 0, 0, 0, 0],
        &if_constraints,
        &limits,
    )
    .unwrap();
    assert!(!invalid_val.map_valid_within_constraints);
    assert!(!invalid_val.reproduces_failure);

    let empty_map =
        RefutationCheck::verify_faro(FaroProgramId::IfPickOne, [0; 9], &if_constraints, &limits)
            .unwrap();
    assert!(!empty_map.map_valid_within_constraints);
    assert!(!empty_map.reproduces_failure);

    // ClearAllExceptLast minimal counterexample: 1 beeper at lighthouse (1,3).
    let skip_constraints =
        RefutationConstraints::faro_default_for(FaroProgramId::ClearAllExceptLast);
    assert_eq!(
        skip_constraints.minimal_total_beepers,
        Some(refuta_min["clear_all_except_last"].as_u64().unwrap() as u32)
    );
    let min_skip = RefutationCheck::verify_faro(
        FaroProgramId::ClearAllExceptLast,
        [0, 0, 0, 0, 0, 0, 0, 0, 1],
        &skip_constraints,
        &limits,
    )
    .unwrap();
    assert!(min_skip.reproduces_failure);
    assert!(min_skip.is_minimal_counterexample);
    assert_eq!(min_skip.first_defect.unwrap().cell, Coord::new(1, 3));

    // WhilePickAll cannot be refuted in {0, 1, 2}^9.
    let while_constraints = RefutationConstraints::faro_default_for(FaroProgramId::WhilePickAll);
    let no_refute = RefutationCheck::verify_faro(
        FaroProgramId::WhilePickAll,
        FARO_BASE_BEEPERS,
        &while_constraints,
        &limits,
    )
    .unwrap();
    assert!(no_refute.map_valid_within_constraints);
    assert!(!no_refute.reproduces_failure);
}

#[test]
fn interrupted_execution_is_not_a_counterexample() {
    for id in FaroProgramId::all() {
        let constraints = RefutationConstraints::faro_default_for(id);
        let map = [1, 1, 0, 0, 0, 0, 0, 0, 0];
        let limits = Limits {
            max_moves: 1,
            ..Limits::default()
        };
        let interrupted = RefutationCheck::verify_faro(id, map, &constraints, &limits).unwrap();
        assert!(interrupted.inconclusive);
        assert!(!interrupted.reproduces_failure);
        assert!(!interrupted.is_minimal_counterexample);
        assert_eq!(interrupted.first_defect, None);
        let complete =
            RefutationCheck::verify_faro(id, map, &constraints, &Limits::default()).unwrap();
        assert!(!complete.inconclusive && !complete.reproduces_failure);
    }
}

#[test]
fn oversized_counts_are_rejected_without_wrapping_or_running() {
    let id = FaroProgramId::IfPickOne;
    let map = [u32::MAX, 1, 0, 0, 0, 0, 0, 0, 0];
    let result = RefutationCheck::verify_faro(
        id,
        map,
        &RefutationConstraints::faro_default_for(id),
        &Limits::default(),
    )
    .unwrap();
    assert_eq!(result.total_beepers_used, u64::from(u32::MAX) + 1);
    assert!(!result.map_valid_within_constraints && !result.reproduces_failure);
    assert!(!result.inconclusive);
    assert_eq!(result.first_defect, None);
    assert_eq!(
        karel_lessons::faro_oracle(FaroProgramId::WhilePickAll, map).bag,
        u64::from(u32::MAX) + 1
    );
}

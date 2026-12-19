use std::path::PathBuf;

use karel_core::{BeeperCount, Coord, Direction, Limits, RuntimeErrorKind, StopReason};
use karel_lessons::{
    FARO_PATH_LEN, FaroProgramId, run_faro_extra_unconditional_pick, run_faro_with_trace,
    verify_faro_exhaustive,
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

fn parse_direction(s: &str) -> Direction {
    match s {
        "North" => Direction::North,
        "East" => Direction::East,
        "South" => Direction::South,
        "West" => Direction::West,
        other => panic!("unexpected direction: {other}"),
    }
}

fn json_beepers(arr: &Value) -> [u32; FARO_PATH_LEN] {
    let vals = arr.as_array().expect("beepers array");
    assert_eq!(vals.len(), FARO_PATH_LEN);
    let mut out = [0u32; FARO_PATH_LEN];
    for (i, v) in vals.iter().enumerate() {
        out[i] = v.as_u64().expect("beeper u64") as u32;
    }
    out
}

#[test]
fn faro_base_trajectory_and_all_programs_match_fixture() {
    let fixture = load_fixture("fixtures/motor/faro_base.json");
    let limits = Limits::default();

    let path_beepers: [u32; FARO_PATH_LEN] = fixture["world"]["beepers_on_path"]
        .as_array()
        .expect("beepers_on_path")
        .iter()
        .map(|entry| entry["count"].as_u64().expect("count") as u32)
        .collect::<Vec<_>>()
        .try_into()
        .expect("9 path cells");

    let expected_path = fixture["expected_path"].as_array().expect("expected_path");
    let test_programs = fixture["test_programs"].as_array().expect("test_programs");
    assert_eq!(test_programs.len(), 3);

    for prog_json in test_programs {
        let id_str = prog_json["id"].as_str().expect("program id");
        let prog_id = FaroProgramId::from_id(id_str).expect("known faro program");
        let report = run_faro_with_trace(prog_id, path_beepers, &limits).expect("run faro");

        // Verify trajectory came strictly from real Karel instructions and matches fixture.
        assert_eq!(report.trajectory.len(), expected_path.len());
        for (actual, exp) in report.trajectory.iter().zip(expected_path) {
            let ex = exp["x"].as_u64().unwrap() as u32;
            let ey = exp["y"].as_u64().unwrap() as u32;
            let eh = parse_direction(exp["heading_after"].as_str().unwrap());
            assert_eq!(
                actual.coord,
                Coord::new(ex, ey),
                "coord mismatch for {id_str}"
            );
            assert_eq!(actual.heading_after, eh, "heading mismatch for {id_str}");
            assert_eq!(
                actual.visit_number,
                exp["index"].as_u64().unwrap() as usize + 1
            );
        }

        let base_exp = &prog_json["base_expected"];
        assert_eq!(report.evaluation.stop_reason, StopReason::HaltedNormally);
        assert_eq!(
            report.evaluation.is_goal_met(),
            base_exp["goal_met"].as_bool().unwrap()
        );
        assert_eq!(
            report.evaluation.final_position,
            Coord::new(
                base_exp["final_position"]["x"].as_u64().unwrap() as u32,
                base_exp["final_position"]["y"].as_u64().unwrap() as u32,
            )
        );
        assert_eq!(
            report.evaluation.final_direction,
            parse_direction(base_exp["final_direction"].as_str().unwrap())
        );
        assert_eq!(
            report.evaluation.final_bag,
            BeeperCount::Finite(base_exp["bag"].as_u64().unwrap() as u32)
        );
        assert_eq!(
            report.evaluation.remaining_ground_beepers,
            Some(base_exp["remaining_beepers"].as_u64().unwrap())
        );

        let exp_defect = &base_exp["defect"];
        if exp_defect.is_null() {
            assert!(
                report.first_defect.is_none(),
                "expected no defect for {id_str}"
            );
        } else {
            let actual = report
                .first_defect
                .as_ref()
                .unwrap_or_else(|| panic!("expected defect for {id_str}"));
            assert_eq!(
                actual.cell,
                Coord::new(
                    exp_defect["cell"]["x"].as_u64().unwrap() as u32,
                    exp_defect["cell"]["y"].as_u64().unwrap() as u32,
                )
            );
            assert_eq!(
                actual.visit_number,
                exp_defect["visit_number"].as_u64().unwrap() as usize
            );
            assert_eq!(
                actual.path_index,
                exp_defect["path_index"].as_u64().unwrap() as usize
            );
        }
    }
}

#[test]
fn faro_prototype_reference_maps_and_extra_program_match_fixture() {
    let fixture = load_fixture("fixtures/motor/faro_base.json");
    let limits = Limits::default();

    let ref_maps = fixture["prototype_reference_maps"]
        .as_array()
        .expect("prototype_reference_maps");
    assert_eq!(ref_maps.len(), 5);

    for map in ref_maps {
        let map_id = map["id"].as_str().unwrap();
        let beepers = json_beepers(&map["beepers"]);
        for prog_id in FaroProgramId::all() {
            let report = run_faro_with_trace(prog_id, beepers, &limits).expect("run faro");
            let exp = &map["outcomes"][prog_id.id()];
            assert_eq!(
                report.evaluation.is_goal_met(),
                exp["goal_met"].as_bool().unwrap(),
                "goal_met mismatch on {map_id}/{prog_id}"
            );
            assert_eq!(
                report.evaluation.final_bag,
                BeeperCount::Finite(exp["bag"].as_u64().unwrap() as u32),
                "bag mismatch on {map_id}/{prog_id}"
            );
            assert_eq!(
                report.evaluation.remaining_ground_beepers,
                Some(exp["left"].as_u64().unwrap()),
                "left mismatch on {map_id}/{prog_id}"
            );
        }
    }

    // Extra program from demo/movil.html (`unconditional_pick`).
    let extra = &fixture["prototype_extra_program"];
    let path_beepers = json_beepers(&ref_maps[0]["beepers"]);
    let report = run_faro_extra_unconditional_pick(path_beepers, &limits).expect("run extra");
    let exp = &extra["base_expected"];
    match &report.evaluation.stop_reason {
        StopReason::RuntimeError(err) => {
            assert_eq!(err.kind, RuntimeErrorKind::EmptyBeeperCell);
            assert_eq!(
                err.position,
                Coord::new(
                    exp["error_position"]["x"].as_u64().unwrap() as u32,
                    exp["error_position"]["y"].as_u64().unwrap() as u32,
                )
            );
        }
        other => panic!("expected RuntimeError(EmptyBeeperCell), got {other:?}"),
    }
    assert_eq!(
        report.evaluation.final_bag,
        BeeperCount::Finite(exp["bag"].as_u64().unwrap() as u32)
    );
    assert_eq!(
        report.evaluation.remaining_ground_beepers,
        Some(exp["remaining_beepers"].as_u64().unwrap())
    );
}

#[test]
fn faro_exhaustive_19683_maps_match_fixture() {
    let fixture = load_fixture("fixtures/motor/faro_base.json");
    let expected_total = fixture["exhaustive_domain"]["total_maps"].as_u64().unwrap();
    let summary = verify_faro_exhaustive(&Limits::default()).expect("exhaustive verify");

    assert_eq!(summary.total_maps_per_program, expected_total);
    assert!(
        summary.all_passed(),
        "exhaustive verification failed: {:?}",
        summary
            .programs
            .iter()
            .filter(|p| !p.passed())
            .map(|p| (
                p.program_id,
                p.passing_maps,
                p.mismatch_count,
                &p.sample_mismatches
            ))
            .collect::<Vec<_>>()
    );

    for prog_json in fixture["test_programs"].as_array().unwrap() {
        let id = FaroProgramId::from_id(prog_json["id"].as_str().unwrap()).unwrap();
        let exp_pass = prog_json["exhaustive_expected"]["passing_maps"]
            .as_u64()
            .unwrap();
        let actual = summary
            .programs
            .iter()
            .find(|p| p.program_id == id)
            .expect("program summary");
        assert_eq!(actual.total_maps, expected_total);
        assert_eq!(actual.passing_maps, exp_pass);
        assert_eq!(actual.mismatch_count, 0);
    }
}

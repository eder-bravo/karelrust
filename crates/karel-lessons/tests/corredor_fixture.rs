use std::path::PathBuf;

use karel_core::{
    BeeperCount, Coord, CoreError, Direction, Limits, Program, RuntimeErrorKind, Stmt, StopReason,
    ValidatorConfig, World, run_fast, validate_program,
};
use karel_lessons::{
    build_no_progress_loop_program, build_repeat_moves_program, build_while_front_clear_program,
    build_while_not_beeper_program, corredor_world, evaluate_reach_east_end,
    evaluate_stop_on_beeper_intact, run_corredor_acceptance_suite, run_session_to_end,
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

#[test]
fn corredor_all_8_acceptance_oracles_match_fixture() {
    let fixture = load_fixture("fixtures/motor/corredor_cases.json");
    let cases = fixture["acceptance_cases"]
        .as_array()
        .expect("acceptance_cases");
    assert_eq!(cases.len(), 8);

    let suite = run_corredor_acceptance_suite().expect("acceptance suite");
    assert_eq!(suite.len(), 8);
    for (idx, item) in suite.iter().enumerate() {
        assert!(
            item.passed,
            "oracle {} ({}) failed: {} {:?}",
            item.oracle_index, item.id, item.summary, item.subcases
        );
        assert_eq!(
            item.id,
            cases[idx]["id"].as_str().unwrap(),
            "oracle order mismatch at index {idx}"
        );
    }

    let limits = Limits::default();
    let repeat3 = build_repeat_moves_program(3).unwrap();
    let while_clear = build_while_front_clear_program().unwrap();
    let while_not_beeper = build_while_not_beeper_program().unwrap();

    // Oracle 4 subcases verified directly against fixture JSON.
    for sub in cases[3]["subcases"].as_array().unwrap() {
        let w = sub["width"].as_u64().unwrap() as u32;
        let res = run_fast(&while_clear, corredor_world(w, &[]).unwrap(), &limits);
        let eval = evaluate_reach_east_end(&res);
        assert_eq!(
            eval.is_goal_met(),
            sub["expected"]["goal_met"].as_bool().unwrap()
        );
        assert_eq!(
            res.counters.moves,
            sub["expected"]["moves_completed"].as_u64().unwrap()
        );
    }

    // Oracle 5 subcases (A/B/C) verified directly against fixture JSON.
    for sub in cases[4]["subcases"].as_array().unwrap() {
        let w = sub["width"].as_u64().unwrap() as u32;
        let b = &sub["beepers"][0];
        let bx = b["x"].as_u64().unwrap() as u32;
        let count = b["count"].as_u64().unwrap() as u32;
        let res = run_fast(
            &while_not_beeper,
            corredor_world(w, &[(bx, count)]).unwrap(),
            &limits,
        );
        let eval = evaluate_stop_on_beeper_intact(&res, Coord::new(bx, 1), count);
        assert_eq!(
            eval.is_goal_met(),
            sub["expected"]["goal_met"].as_bool().unwrap()
        );
        assert_eq!(
            res.counters.moves,
            sub["expected"]["moves_completed"].as_u64().unwrap()
        );
    }

    // Oracle 7 verified with exact limits_override from fixture JSON.
    let ov = &cases[6]["limits_override"];
    let tight = Limits {
        max_internal_ops: ov["max_internal_ops"].as_u64().unwrap(),
        max_language_instructions: ov["max_instructions"].as_u64().unwrap(),
        ..Limits::default()
    };
    let no_progress = build_no_progress_loop_program().unwrap();
    let res = run_fast(&no_progress, corredor_world(4, &[]).unwrap(), &tight);
    assert!(matches!(res.stop_reason, StopReason::BudgetExceeded(_)));
    assert_eq!(res.counters.moves, 0);

    // Oracle 8 batch vs step-by-step verified for all reference worlds in fixture.
    for world_spec in cases[7]["reference_worlds"].as_array().unwrap() {
        let w = world_spec["width"].as_u64().unwrap() as u32;
        let beepers: Vec<(u32, u32)> = world_spec["beepers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| {
                (
                    b["x"].as_u64().unwrap() as u32,
                    b["count"].as_u64().unwrap() as u32,
                )
            })
            .collect();
        let prog = match world_spec["program_pseudo"].as_str().unwrap() {
            "while front_is_clear { move }; turn_off" => while_clear.clone(),
            "repeat 3 { move }; turn_off" => repeat3.clone(),
            "while not(next_to_beeper) { move }; turn_off" => while_not_beeper.clone(),
            other => panic!("unexpected program_pseudo: {other}"),
        };
        let world = corredor_world(w, &beepers).unwrap();
        let batch = run_fast(&prog, world.clone(), &limits);
        let stepped = run_session_to_end(prog, world, &limits).unwrap();
        assert_eq!(batch, stepped);
    }
}

#[test]
fn corredor_negative_error_cases_match_fixture() {
    let fixture = load_fixture("fixtures/motor/corredor_cases.json");
    let neg_cases = fixture["negative_error_cases"]
        .as_array()
        .expect("negative_error_cases");
    assert_eq!(neg_cases.len(), 4);
    let limits = Limits::default();

    // 1. EmptyBag on put_beeper.
    {
        let c = &neg_cases[0];
        let mut world = World::new(
            3,
            1,
            Coord::new(1, 1),
            Direction::East,
            BeeperCount::Finite(0),
        )
        .unwrap();
        world
            .set_beepers(Coord::new(1, 1), BeeperCount::Finite(1))
            .unwrap();
        let before = world.clone();
        let prog = validate_program(
            Program::new(vec![Stmt::put_beeper()]),
            ValidatorConfig::default(),
        )
        .unwrap();
        let res = run_fast(&prog, world, &limits);
        match res.stop_reason {
            StopReason::RuntimeError(err) => {
                assert_eq!(err.kind, RuntimeErrorKind::EmptyBeeperBag);
                assert_eq!(err.position, Coord::new(1, 1));
            }
            other => panic!("expected EmptyBeeperBag, got {other:?}"),
        }
        assert_eq!(res.world, before, "{}", c["id"]);
    }

    // 2. EmptyCell on pick_beeper.
    {
        let c = &neg_cases[1];
        let world = World::new(
            3,
            1,
            Coord::new(1, 1),
            Direction::East,
            BeeperCount::Finite(2),
        )
        .unwrap();
        let before = world.clone();
        let prog = validate_program(
            Program::new(vec![Stmt::pick_beeper()]),
            ValidatorConfig::default(),
        )
        .unwrap();
        let res = run_fast(&prog, world, &limits);
        match res.stop_reason {
            StopReason::RuntimeError(err) => {
                assert_eq!(err.kind, RuntimeErrorKind::EmptyBeeperCell);
                assert_eq!(err.position, Coord::new(1, 1));
            }
            other => panic!("expected EmptyBeeperCell, got {other:?}"),
        }
        assert_eq!(res.world, before, "{}", c["id"]);
    }

    // 3. InvalidCoordinate / InvalidWorldDimensions.
    {
        let c = &neg_cases[2];
        let w = c["world_bounds"]["width"].as_u64().unwrap() as u32;
        let h = c["world_bounds"]["height"].as_u64().unwrap() as u32;
        for input in c["invalid_inputs"].as_array().unwrap() {
            match input["kind"].as_str().unwrap() {
                "start_position" => {
                    let coord = Coord::new(
                        input["coord"]["x"].as_u64().unwrap() as u32,
                        input["coord"]["y"].as_u64().unwrap() as u32,
                    );
                    assert!(matches!(
                        World::new(w, h, coord, Direction::East, BeeperCount::Finite(0)),
                        Err(CoreError::InvalidCoordinate { .. })
                    ));
                }
                "beeper_position" => {
                    let mut world = World::new(
                        w,
                        h,
                        Coord::new(1, 1),
                        Direction::East,
                        BeeperCount::Finite(0),
                    )
                    .unwrap();
                    let coord = Coord::new(
                        input["coord"]["x"].as_u64().unwrap() as u32,
                        input["coord"]["y"].as_u64().unwrap() as u32,
                    );
                    assert!(matches!(
                        world.set_beepers(coord, BeeperCount::Finite(1)),
                        Err(CoreError::InvalidCoordinate { .. })
                    ));
                }
                "world_dimensions" => {
                    let iw = input["width"].as_u64().unwrap() as u32;
                    let ih = input["height"].as_u64().unwrap() as u32;
                    assert!(matches!(
                        World::new(
                            iw,
                            ih,
                            Coord::new(1, 1),
                            Direction::East,
                            BeeperCount::Finite(0)
                        ),
                        Err(CoreError::InvalidWorldDimensions { .. })
                    ));
                }
                other => panic!("unexpected invalid_input kind: {other}"),
            }
        }
    }

    // 4. Bilateral internal walls block both directions without mutating world.
    {
        let c = &neg_cases[3];
        let mut base = World::new(
            4,
            2,
            Coord::new(1, 1),
            Direction::East,
            BeeperCount::Finite(0),
        )
        .unwrap();
        base.add_wall(Coord::new(2, 1), Direction::East).unwrap();
        base.add_wall(Coord::new(2, 1), Direction::North).unwrap();
        let move_prog =
            validate_program(Program::new(vec![Stmt::mv()]), ValidatorConfig::default()).unwrap();

        for sub in c["subcases"].as_array().unwrap() {
            let mut world = base.clone();
            let pos = Coord::new(
                sub["start"]["x"].as_u64().unwrap() as u32,
                sub["start"]["y"].as_u64().unwrap() as u32,
            );
            let dir = parse_direction(sub["start"]["direction"].as_str().unwrap());
            world.set_karel(pos, dir).unwrap();
            assert!(!world.is_front_clear(), "{}", sub["id"]);
            let before = world.clone();
            let res = run_fast(&move_prog, world, &limits);
            match res.stop_reason {
                StopReason::RuntimeError(err) => {
                    assert_eq!(err.kind, RuntimeErrorKind::BlockedByWall);
                    assert_eq!(err.position, pos);
                }
                other => panic!("expected BlockedByWall, got {other:?}"),
            }
            assert_eq!(res.world, before, "{}", sub["id"]);
        }
    }
}

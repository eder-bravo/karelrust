//! Reusable `El corredor` mission family matching `docs/04-motor.md` and
//! `fixtures/motor/corredor_cases.json`.

use karel_core::{
    BeeperCount, Cond, Coord, CoreError, Direction, Limits, NodeId, Program, RunResult,
    RuntimeErrorKind, Session, Stmt, StopReason, ValidatedProgram, ValidatorConfig, VmStatus,
    World, run_fast, validate_program,
};
use serde::{Deserialize, Serialize};

use crate::outcome::{GoalMismatch, MissionEvaluation};

/// Creates a `width × 1` corridor starting at `(1, 1)` facing `East` with empty bag.
pub fn corredor_world(width: u32, beepers: &[(u32, u32)]) -> Result<World, CoreError> {
    let mut world = World::new(
        width,
        1,
        Coord::new(1, 1),
        Direction::East,
        BeeperCount::Finite(0),
    )?;
    for &(x, count) in beepers {
        world.set_beepers(Coord::new(x, 1), BeeperCount::Finite(count))?;
    }
    Ok(world)
}

/// Builds `repeat moves { move }; turn_off`.
pub fn build_repeat_moves_program(moves: u32) -> Result<ValidatedProgram, CoreError> {
    let program = Program::new(vec![
        Stmt::Repeat {
            node_id: Some(NodeId(1)),
            count: moves,
            body: Box::new(Stmt::Move {
                node_id: Some(NodeId(2)),
            }),
        },
        Stmt::TurnOff {
            node_id: Some(NodeId(3)),
        },
    ]);
    Ok(validate_program(program, ValidatorConfig::default())?)
}

/// Builds `while front_is_clear { move }; turn_off`.
pub fn build_while_front_clear_program() -> Result<ValidatedProgram, CoreError> {
    let program = Program::new(vec![
        Stmt::While {
            node_id: Some(NodeId(1)),
            cond: Cond::FrontIsClear,
            body: Box::new(Stmt::Move {
                node_id: Some(NodeId(2)),
            }),
        },
        Stmt::TurnOff {
            node_id: Some(NodeId(3)),
        },
    ]);
    Ok(validate_program(program, ValidatorConfig::default())?)
}

/// Builds `while not(next_to_beeper) { move }; turn_off`.
pub fn build_while_not_beeper_program() -> Result<ValidatedProgram, CoreError> {
    let program = Program::new(vec![
        Stmt::While {
            node_id: Some(NodeId(1)),
            cond: !Cond::NextToBeeper,
            body: Box::new(Stmt::Move {
                node_id: Some(NodeId(2)),
            }),
        },
        Stmt::TurnOff {
            node_id: Some(NodeId(3)),
        },
    ]);
    Ok(validate_program(program, ValidatorConfig::default())?)
}

/// Builds `while front_is_clear { }` (no-progress loop for budget exhaustion checks).
pub fn build_no_progress_loop_program() -> Result<ValidatedProgram, CoreError> {
    let program = Program::new(vec![Stmt::While {
        node_id: Some(NodeId(1)),
        cond: Cond::FrontIsClear,
        body: Box::new(Stmt::Sequence {
            node_id: Some(NodeId(2)),
            body: Vec::new(),
        }),
    }]);
    Ok(validate_program(program, ValidatorConfig::default())?)
}

/// Evaluates whether Karel halted normally at the eastern end `(width, 1)` facing `East`.
pub fn evaluate_reach_east_end(result: &RunResult) -> MissionEvaluation {
    let expected_pos = Coord::new(result.world.width(), 1);
    let mut mismatches = Vec::new();
    if result.stop_reason == StopReason::HaltedNormally {
        if result.world.karel_pos() != expected_pos {
            mismatches.push(GoalMismatch::WrongPosition {
                expected: expected_pos,
                actual: result.world.karel_pos(),
            });
        }
        if result.world.karel_dir() != Direction::East {
            mismatches.push(GoalMismatch::WrongDirection {
                expected: Direction::East,
                actual: result.world.karel_dir(),
            });
        }
    }
    MissionEvaluation::from_run(result, mismatches)
}

/// Evaluates whether Karel halted normally on `beeper_pos` facing `East` without
/// picking up the beeper.
pub fn evaluate_stop_on_beeper_intact(
    result: &RunResult,
    beeper_pos: Coord,
    expected_count: u32,
) -> MissionEvaluation {
    let mut mismatches = Vec::new();
    if result.stop_reason == StopReason::HaltedNormally {
        if result.world.karel_pos() != beeper_pos {
            mismatches.push(GoalMismatch::WrongPosition {
                expected: beeper_pos,
                actual: result.world.karel_pos(),
            });
        }
        if result.world.karel_dir() != Direction::East {
            mismatches.push(GoalMismatch::WrongDirection {
                expected: Direction::East,
                actual: result.world.karel_dir(),
            });
        }
        if result.world.karel_bag() != BeeperCount::Finite(0) {
            mismatches.push(GoalMismatch::WrongBagCount {
                expected: BeeperCount::Finite(0),
                actual: result.world.karel_bag(),
            });
        }
        let actual_count = result
            .world
            .beepers_at(beeper_pos)
            .unwrap_or(BeeperCount::Finite(0));
        let expected_beeper = BeeperCount::Finite(expected_count);
        if actual_count != expected_beeper {
            mismatches.push(GoalMismatch::UnexpectedGroundCount {
                coord: beeper_pos,
                expected: expected_beeper,
                actual: actual_count,
            });
        }
    }
    MissionEvaluation::from_run(result, mismatches)
}

/// Result of running one acceptance oracle case from `docs/04-motor.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorredorCaseResult {
    pub oracle_index: u8,
    pub id: String,
    pub title: String,
    pub passed: bool,
    pub summary: String,
    pub subcases: Vec<String>,
}

/// Runs a session step-by-step until completion and returns the resulting [`RunResult`].
pub fn run_session_to_end(
    program: ValidatedProgram,
    world: World,
    limits: &Limits,
) -> Result<RunResult, CoreError> {
    let mut session = Session::new(program, world, *limits);
    while !session.state().is_finished() {
        let _ = session.step_forward()?;
    }
    let stop_reason = match session.state().status() {
        VmStatus::Finished(reason) => reason.clone(),
        VmStatus::Running => StopReason::HaltedNormally,
    };
    Ok(RunResult {
        world: session.state().world().clone(),
        counters: *session.state().counters(),
        stop_reason,
    })
}

/// Executes all 8 acceptance oracle cases from `docs/04-motor.md` and
/// `fixtures/motor/corredor_cases.json`.
pub fn run_corredor_acceptance_suite() -> Result<Vec<CorredorCaseResult>, CoreError> {
    let limits = Limits::default();
    let repeat3 = build_repeat_moves_program(3)?;
    let while_clear = build_while_front_clear_program()?;
    let while_not_beeper = build_while_not_beeper_program()?;
    let no_progress = build_no_progress_loop_program()?;

    let mut results = Vec::with_capacity(8);

    // Oracle 1: Pasillo 4 · tres avances -> GoalMet at (4,1), 3 moves.
    {
        let res = run_fast(&repeat3, corredor_world(4, &[])?, &limits);
        let eval = evaluate_reach_east_end(&res);
        let passed = eval.is_goal_met()
            && res.stop_reason == StopReason::HaltedNormally
            && res.world.karel_pos() == Coord::new(4, 1)
            && res.world.karel_dir() == Direction::East
            && res.counters.moves == 3;
        results.push(CorredorCaseResult {
            oracle_index: 1,
            id: "pasillo_4_tres_avances".to_owned(),
            title: "Pasillo de 4 · tres avances".to_owned(),
            passed,
            summary: format!(
                "HaltedNormally, GoalMet at {}, moves={}",
                res.world.karel_pos(),
                res.counters.moves
            ),
            subcases: Vec::new(),
        });
    }

    // Oracle 2: Pasillo 2 · tres avances -> RuntimeError(BlockedByBorder) at (2,1), 1 move.
    {
        let res = run_fast(&repeat3, corredor_world(2, &[])?, &limits);
        let eval = evaluate_reach_east_end(&res);
        let is_border_err = matches!(
            &res.stop_reason,
            StopReason::RuntimeError(err)
                if err.kind == RuntimeErrorKind::BlockedByBorder
                    && err.position == Coord::new(2, 1)
        );
        let passed = eval.is_runtime_error()
            && is_border_err
            && res.world.karel_pos() == Coord::new(2, 1)
            && res.world.karel_dir() == Direction::East
            && res.counters.moves == 1;
        results.push(CorredorCaseResult {
            oracle_index: 2,
            id: "pasillo_2_tres_avances".to_owned(),
            title: "Pasillo de 2 · tres avances".to_owned(),
            passed,
            summary: format!(
                "RuntimeError(BlockedByBorder) at {}, moves={}",
                res.world.karel_pos(),
                res.counters.moves
            ),
            subcases: Vec::new(),
        });
    }

    // Oracle 3: Pasillo 6 · tres avances -> HaltedNormally, UnmetGoal at (4,1), 3 moves.
    {
        let res = run_fast(&repeat3, corredor_world(6, &[])?, &limits);
        let eval = evaluate_reach_east_end(&res);
        let passed = eval.is_unmet_goal()
            && res.stop_reason == StopReason::HaltedNormally
            && res.world.karel_pos() == Coord::new(4, 1)
            && res.world.karel_dir() == Direction::East
            && res.counters.moves == 3;
        results.push(CorredorCaseResult {
            oracle_index: 3,
            id: "pasillo_6_tres_avances".to_owned(),
            title: "Pasillo de 6 · tres avances".to_owned(),
            passed,
            summary: format!(
                "HaltedNormally, UnmetGoal at {} (expected (6, 1)), moves={}",
                res.world.karel_pos(),
                res.counters.moves
            ),
            subcases: Vec::new(),
        });
    }

    // Oracle 4: Pasillos 1, 2, 4, 6 · while front_is_clear { move }; turn_off.
    {
        let mut all_ok = true;
        let mut subcases = Vec::new();
        for width in [1u32, 2, 4, 6] {
            let res = run_fast(&while_clear, corredor_world(width, &[])?, &limits);
            let eval = evaluate_reach_east_end(&res);
            let expected_moves = u64::from(width - 1);
            let ok = eval.is_goal_met()
                && res.world.karel_pos() == Coord::new(width, 1)
                && res.world.karel_dir() == Direction::East
                && res.counters.moves == expected_moves;
            all_ok &= ok;
            subcases.push(format!(
                "len_{width}: {} pos={} moves={}",
                if ok { "OK" } else { "FAIL" },
                res.world.karel_pos(),
                res.counters.moves
            ));
        }
        results.push(CorredorCaseResult {
            oracle_index: 4,
            id: "pasillos_mientras_frente_libre".to_owned(),
            title: "Pasillos de 1, 2, 4 y 6 · avanzar mientras haya frente libre".to_owned(),
            passed: all_ok,
            summary: "4/4 longitudes verificadas".to_owned(),
            subcases,
        });
    }

    // Oracle 5: Pasillo 5 with beeper at 3 (A), 1 (B), 5 (C).
    {
        let mut all_ok = true;
        let mut subcases = Vec::new();
        for (label, bx, expected_moves) in [
            ("beeper_at_3_reto_A", 3u32, 2u64),
            ("beeper_at_1_reto_B", 1u32, 0u64),
            ("beeper_at_5_reto_C", 5u32, 4u64),
        ] {
            let res = run_fast(&while_not_beeper, corredor_world(5, &[(bx, 1)])?, &limits);
            let beeper_pos = Coord::new(bx, 1);
            let eval = evaluate_stop_on_beeper_intact(&res, beeper_pos, 1);
            let ok = eval.is_goal_met() && res.counters.moves == expected_moves;
            all_ok &= ok;
            subcases.push(format!(
                "{label}: {} pos={} moves={} bag={}",
                if ok { "OK" } else { "FAIL" },
                res.world.karel_pos(),
                res.counters.moves,
                res.world.karel_bag().as_finite().unwrap_or(0)
            ));
        }
        results.push(CorredorCaseResult {
            oracle_index: 5,
            id: "pasillo_5_detener_en_zumbador".to_owned(),
            title: "Pasillo de 5 con zumbador en 3, 1 o 5 · avanzar hasta estar sobre el zumbador"
                .to_owned(),
            passed: all_ok,
            summary: "3/3 subcasos A/B/C verificados".to_owned(),
            subcases,
        });
    }

    // Oracle 6: Wall error · step_backward · replay without duplicating counters.
    {
        let mut session = Session::new(repeat3.clone(), corredor_world(2, &[])?, limits);
        while !session.state().is_finished() {
            let _ = session.step_forward()?;
        }
        let first_reason = match session.state().status() {
            VmStatus::Finished(r) => r.clone(),
            VmStatus::Running => StopReason::HaltedNormally,
        };
        let first_counters = *session.state().counters();
        let _ = session.step_backward()?;
        let _ = session.step_forward()?;
        let second_reason = match session.state().status() {
            VmStatus::Finished(r) => r.clone(),
            VmStatus::Running => StopReason::HaltedNormally,
        };
        let second_counters = *session.state().counters();
        let is_border_err = matches!(
            &first_reason,
            StopReason::RuntimeError(err)
                if err.kind == RuntimeErrorKind::BlockedByBorder
                    && err.position == Coord::new(2, 1)
        );
        let passed =
            is_border_err && first_reason == second_reason && first_counters == second_counters;
        results.push(CorredorCaseResult {
            oracle_index: 6,
            id: "falla_pared_retroceder_y_repetir".to_owned(),
            title: "Falla por pared · retroceder al paso anterior y ejecutar de nuevo".to_owned(),
            passed,
            summary: format!(
                "replay idéntico={}, ops={}, instr={}, moves={}",
                first_reason == second_reason && first_counters == second_counters,
                second_counters.internal_ops,
                second_counters.language_instructions,
                second_counters.moves
            ),
            subcases: Vec::new(),
        });
    }

    // Oracle 7: No-progress loop hits BudgetExceeded deterministically.
    {
        let tight = Limits {
            max_internal_ops: 100,
            max_language_instructions: 50,
            ..Limits::default()
        };
        let res = run_fast(&no_progress, corredor_world(4, &[])?, &tight);
        let passed = matches!(res.stop_reason, StopReason::BudgetExceeded(_))
            && res.counters.moves == 0
            && res.world.karel_pos() == Coord::new(1, 1)
            && res.world.karel_dir() == Direction::East;
        let summary = match &res.stop_reason {
            StopReason::BudgetExceeded(b) => {
                format!(
                    "BudgetExceeded({:?}) used={}/{} moves={}",
                    b.kind, b.used, b.limit, res.counters.moves
                )
            }
            other => format!("unexpected stop: {other:?}"),
        };
        results.push(CorredorCaseResult {
            oracle_index: 7,
            id: "ciclo_sin_progreso".to_owned(),
            title: "Ciclo sin progreso · termina por presupuesto determinista".to_owned(),
            passed,
            summary,
            subcases: Vec::new(),
        });
    }

    // Oracle 8: Batch (run_fast) vs step-by-step (Session::step_forward) equivalence.
    {
        let ref_cases = [
            ("while_front_clear_w4", while_clear, corredor_world(4, &[])?),
            ("repeat_3_w2", repeat3, corredor_world(2, &[])?),
            (
                "while_not_beeper_w5_b3",
                while_not_beeper,
                corredor_world(5, &[(3, 1)])?,
            ),
        ];
        let mut all_ok = true;
        let mut subcases = Vec::new();
        for (name, prog, world) in ref_cases {
            let batch = run_fast(&prog, world.clone(), &limits);
            let stepped = run_session_to_end(prog, world, &limits)?;
            let ok = batch.world == stepped.world
                && batch.counters == stepped.counters
                && batch.stop_reason == stepped.stop_reason;
            all_ok &= ok;
            subcases.push(format!("{name}: {}", if ok { "EQUAL" } else { "DIFF" }));
        }
        results.push(CorredorCaseResult {
            oracle_index: 8,
            id: "equivalencia_lote_vs_paso_a_paso".to_owned(),
            title: "Reproducción · lote (run_fast) vs paso a paso (step_forward)".to_owned(),
            passed: all_ok,
            summary: "3/3 mundos equivalentes".to_owned(),
            subcases,
        });
    }

    Ok(results)
}

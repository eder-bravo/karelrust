use karel_core::{NodeId, Program, Stmt};
use karel_ffi::{
    FfiActionKind, FfiBeeperCount, FfiBudgetKind, FfiCellBeepers, FfiCoord, FfiDirection,
    FfiLimits, FfiRuntimeErrorKind, FfiStepEvent, FfiStopReason, FfiValidationErrorKind,
    FfiVmStatus, FfiWallEdge, FfiWallSide, FfiWorldConfig, FfiWorldEdit, KarelFfiError,
    KarelSession, default_limits,
};

fn empty_world(width: u32, height: u32, x: u32, y: u32, dir: FfiDirection) -> FfiWorldConfig {
    FfiWorldConfig {
        width,
        height,
        karel_pos: FfiCoord { x, y },
        karel_dir: dir,
        karel_bag: FfiBeeperCount::Finite { count: 0 },
        beepers: Vec::new(),
        walls: Vec::new(),
    }
}

fn program_json(program: &Program) -> String {
    serde_json::to_string(program).expect("program serialization should succeed")
}

#[test]
fn create_step_forward_read_state_and_step_backward() {
    let mut world = empty_world(4, 3, 1, 1, FfiDirection::East);
    world.beepers.push(FfiCellBeepers {
        coord: FfiCoord { x: 2, y: 1 },
        count: FfiBeeperCount::Finite { count: 1 },
    });
    let prog = Program::new(vec![
        Stmt::mv(),
        Stmt::pick_beeper(),
        Stmt::turn_left(),
        Stmt::turn_off(),
    ]);

    let session = KarelSession::new(world, program_json(&prog), None).expect("session created");
    let init = session.snapshot();
    assert_eq!(init.karel_pos, FfiCoord { x: 1, y: 1 });
    assert_eq!(init.karel_dir, FfiDirection::East);
    assert_eq!(init.karel_bag, FfiBeeperCount::Finite { count: 0 });
    assert_eq!(init.status, FfiVmStatus::Running);
    assert_eq!(init.world_revision, 0);
    assert!(!init.can_step_backward);
    assert_eq!(init.history_len, 0);
    assert!(!session.step_backward().unwrap());

    // Step 1: move -> (2, 1)
    let ev1 = session.step_forward().unwrap().expect("move event");
    assert!(matches!(
        ev1,
        FfiStepEvent::Action {
            kind: FfiActionKind::Moved,
            position: FfiCoord { x: 2, y: 1 },
            direction: FfiDirection::East,
            ..
        }
    ));
    let s1 = session.snapshot();
    assert_eq!(s1.karel_pos, FfiCoord { x: 2, y: 1 });
    assert_eq!(s1.counters.moves, 1);
    assert!(s1.can_step_backward);
    assert_eq!(s1.history_len, 1);

    // Step 2: pick -> bag = 1, ground empty
    let ev2 = session.step_forward().unwrap().expect("pick event");
    assert!(matches!(
        ev2,
        FfiStepEvent::Action {
            kind: FfiActionKind::PickedBeeper,
            ..
        }
    ));
    let s2 = session.snapshot();
    assert_eq!(s2.karel_bag, FfiBeeperCount::Finite { count: 1 });
    assert!(s2.beepers.is_empty());
    assert_eq!(s2.counters.picks, 1);
    assert_eq!(s2.history_len, 2);

    // Step backward restores exact prior state and counters
    assert!(session.step_backward().unwrap());
    assert_eq!(session.snapshot(), s1);

    // Re-step forward reproduces identical state
    let ev2_replay = session.step_forward().unwrap().expect("replayed pick");
    assert_eq!(ev2_replay, ev2);
    assert_eq!(session.snapshot(), s2);

    // Finish execution
    let final_snap = session.run_to_end().unwrap();
    assert_eq!(
        final_snap.status,
        FfiVmStatus::Finished {
            reason: FfiStopReason::HaltedNormally
        }
    );
    assert_eq!(final_snap.karel_dir, FfiDirection::North);
    assert_eq!(final_snap.counters.turns, 1);

    // Subsequent step_forward returns Ok(None)
    assert_eq!(session.step_forward().unwrap(), None);
    // run_to_end on already-finished session is idempotent
    assert_eq!(session.run_to_end().unwrap(), final_snap);
}

#[test]
fn wall_error_step_backward_and_replay_do_not_duplicate_counters() {
    let mut world = empty_world(3, 1, 1, 1, FfiDirection::East);
    world.walls.push(FfiWallEdge {
        coord: FfiCoord { x: 2, y: 1 },
        side: FfiWallSide::East,
    });
    let prog = Program::new(vec![
        Stmt::mv(),
        Stmt::Move {
            node_id: Some(NodeId(42)),
        },
    ]);

    let session = KarelSession::new(world, program_json(&prog), None).expect("session created");
    let _ = session.step_forward().unwrap().expect("first move");
    let before_crash = session.snapshot();
    assert_eq!(before_crash.karel_pos, FfiCoord { x: 2, y: 1 });
    assert_eq!(before_crash.counters.moves, 1);

    let crash_event = session.step_forward().unwrap().expect("wall crash event");
    let after_crash = session.snapshot();
    match &crash_event {
        FfiStepEvent::Halted {
            reason: FfiStopReason::RuntimeError { error },
            node_id,
            position,
            direction,
        } => {
            assert_eq!(error.kind, FfiRuntimeErrorKind::BlockedByWall);
            assert_eq!(error.position, FfiCoord { x: 2, y: 1 });
            assert_eq!(error.direction, FfiDirection::East);
            assert_eq!(error.node_id, Some(42));
            assert_eq!(*node_id, Some(42));
            assert_eq!(*position, FfiCoord { x: 2, y: 1 });
            assert_eq!(*direction, FfiDirection::East);
        }
        other => panic!("expected Halted(BlockedByWall), got {other:?}"),
    }
    // World remained unmodified on runtime error
    assert_eq!(after_crash.karel_pos, FfiCoord { x: 2, y: 1 });

    // Step backward and replay: counters and event must match identically
    assert!(session.step_backward().unwrap());
    assert_eq!(session.snapshot(), before_crash);

    let replay_event = session.step_forward().unwrap().expect("replayed crash");
    let after_replay = session.snapshot();
    assert_eq!(replay_event, crash_event);
    assert_eq!(after_replay, after_crash);
    assert_eq!(after_replay.counters, after_crash.counters);
}

#[test]
fn edit_world_invalidates_history_and_rejects_invalid_edits_atomically() {
    let world = empty_world(3, 3, 1, 1, FfiDirection::East);
    let prog = Program::new(vec![Stmt::mv(), Stmt::mv()]);
    let session = KarelSession::new(world, program_json(&prog), None).expect("session created");

    let _ = session.step_forward().unwrap().unwrap();
    let before_invalid = session.snapshot();
    assert!(before_invalid.can_step_backward);
    assert_eq!(before_invalid.history_len, 1);
    assert_eq!(before_invalid.world_revision, 0);

    // Invalid edit: out-of-bounds coordinate leaves state and history untouched
    let err = session
        .edit_world(FfiWorldEdit::SetBeepers {
            coord: FfiCoord { x: 9, y: 1 },
            count: FfiBeeperCount::Finite { count: 2 },
        })
        .unwrap_err();
    assert!(matches!(
        err,
        KarelFfiError::InvalidCoordinate {
            x: 9,
            y: 1,
            width: 3,
            height: 3
        }
    ));
    assert_eq!(session.snapshot(), before_invalid);

    // Invalid edit: perimeter wall leaves state and history untouched
    let err = session
        .edit_world(FfiWorldEdit::AddWall {
            from: FfiCoord { x: 3, y: 1 },
            direction: FfiDirection::East,
        })
        .unwrap_err();
    assert!(matches!(err, KarelFfiError::InvalidWall { .. }));
    assert_eq!(session.snapshot(), before_invalid);

    // Valid edit: adds internal wall, increments revision, resets state, clears history
    let edited = session
        .edit_world(FfiWorldEdit::AddWall {
            from: FfiCoord { x: 1, y: 1 },
            direction: FfiDirection::East,
        })
        .unwrap();
    assert_eq!(edited.world_revision, 1);
    assert_eq!(edited.karel_pos, FfiCoord { x: 1, y: 1 });
    assert_eq!(edited.counters.moves, 0);
    assert_eq!(edited.status, FfiVmStatus::Running);
    assert!(!edited.can_step_backward);
    assert_eq!(edited.history_len, 0);
    assert_eq!(
        edited.walls,
        vec![FfiWallEdge {
            coord: FfiCoord { x: 1, y: 1 },
            side: FfiWallSide::East
        }]
    );
    assert!(!session.step_backward().unwrap());

    // Running now hits the newly added wall
    let end = session.run_to_end().unwrap();
    assert!(matches!(
        end.status,
        FfiVmStatus::Finished {
            reason: FfiStopReason::RuntimeError { error }
        } if error.kind == FfiRuntimeErrorKind::BlockedByWall
    ));

    // Reset keeps the edited world (revision 1, wall present) and clears history
    session.reset();
    let after_reset = session.snapshot();
    assert_eq!(after_reset, edited);
}

#[test]
fn typed_invalid_input_errors() {
    let world = empty_world(3, 3, 1, 1, FfiDirection::East);
    let ok_prog = program_json(&Program::new(vec![Stmt::turn_off()]));

    // Invalid JSON
    let err = KarelSession::new(world.clone(), "{not valid json".into(), None)
        .err()
        .expect("invalid JSON should fail");
    assert!(matches!(err, KarelFfiError::InvalidProgramJson { .. }));

    // Invalid world dimensions
    let bad_dims = empty_world(0, 3, 1, 1, FfiDirection::East);
    let err = KarelSession::new(bad_dims, ok_prog.clone(), None)
        .err()
        .expect("zero width should fail");
    assert!(matches!(
        err,
        KarelFfiError::InvalidWorldDimensions {
            width: 0,
            height: 3,
            ..
        }
    ));

    // Invalid Karel starting coordinate
    let bad_karel = empty_world(3, 3, 4, 1, FfiDirection::East);
    let err = KarelSession::new(bad_karel, ok_prog.clone(), None)
        .err()
        .expect("out of bounds karel should fail");
    assert!(matches!(
        err,
        KarelFfiError::InvalidCoordinate {
            x: 4,
            y: 1,
            width: 3,
            height: 3
        }
    ));

    // Invalid perimeter wall in world config
    let mut bad_wall_world = empty_world(3, 3, 1, 1, FfiDirection::East);
    bad_wall_world.walls.push(FfiWallEdge {
        coord: FfiCoord { x: 1, y: 3 },
        side: FfiWallSide::North,
    });
    let err = KarelSession::new(bad_wall_world, ok_prog, None)
        .err()
        .expect("perimeter wall should fail");
    assert!(matches!(
        err,
        KarelFfiError::InvalidWall {
            from_x: 1,
            from_y: 3,
            direction: FfiDirection::North
        }
    ));

    // Duplicate node id validation error
    let dup_prog = Program::new(vec![
        Stmt::Move {
            node_id: Some(NodeId(7)),
        },
        Stmt::TurnLeft {
            node_id: Some(NodeId(7)),
        },
    ]);
    let err = KarelSession::new(world, program_json(&dup_prog), None)
        .err()
        .expect("duplicate node id should fail");
    assert!(matches!(
        err,
        KarelFfiError::Validation {
            kind: FfiValidationErrorKind::DuplicateNodeId,
            node_id: Some(7),
            ..
        }
    ));
}

#[test]
fn noop_loop_exhausts_budget_and_branch_formats_condition() {
    let world = empty_world(3, 3, 1, 1, FfiDirection::East);
    let prog = Program::new(vec![Stmt::while_do(
        karel_core::Cond::and(
            karel_core::Cond::FrontIsClear,
            !karel_core::Cond::NextToBeeper,
        ),
        Stmt::sequence(Vec::new()),
    )]);
    let limits = FfiLimits {
        max_internal_ops: 20,
        max_language_instructions: 20,
        max_pedagogical_steps: 20,
        ..default_limits()
    };

    let session = KarelSession::new(world, program_json(&prog), Some(limits)).unwrap();
    let first = session.step_forward().unwrap().expect("branch event");
    assert!(matches!(
        first,
        FfiStepEvent::Branch {
            ref cond_summary,
            result: true,
            ..
        } if cond_summary == "And(FrontIsClear, Not(NextToBeeper))"
    ));

    let end = session.run_to_end().unwrap();
    match end.status {
        FfiVmStatus::Finished {
            reason: FfiStopReason::BudgetExceeded { error },
        } => {
            assert!(matches!(
                error.kind,
                FfiBudgetKind::InternalOps
                    | FfiBudgetKind::LanguageInstructions
                    | FfiBudgetKind::PedagogicalSteps
            ));
        }
        other => panic!("expected BudgetExceeded, got {other:?}"),
    }
}

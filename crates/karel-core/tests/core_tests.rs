use karel_core::{
    ActionKind, BeeperCount, BudgetKind, Cond, Coord, CoreError, Direction, Limits, NodeId,
    Program, RuntimeError, RuntimeErrorKind, Session, StepEvent, Stmt, StopReason,
    ValidatedProgram, ValidationError, ValidatorConfig, VmStatus, World, WorldBounds, WorldEdit,
    run_fast, validate_program,
};

fn corridor(length: u32) -> World {
    World::new(
        length,
        1,
        Coord::new(1, 1),
        Direction::East,
        BeeperCount::Finite(0),
    )
    .expect("valid corridor")
}

#[test]
fn world_dimensions_and_coordinates_are_validated() {
    assert!(matches!(
        World::new(
            0,
            3,
            Coord::new(1, 1),
            Direction::East,
            BeeperCount::Finite(0)
        ),
        Err(CoreError::InvalidWorldDimensions { .. })
    ));
    assert!(matches!(
        World::new(
            3,
            0,
            Coord::new(1, 1),
            Direction::East,
            BeeperCount::Finite(0)
        ),
        Err(CoreError::InvalidWorldDimensions { .. })
    ));
    assert!(matches!(
        World::new_with_bounds(
            5,
            5,
            Coord::new(1, 1),
            Direction::East,
            BeeperCount::Finite(0),
            WorldBounds {
                max_width: 4,
                max_height: 4,
            }
        ),
        Err(CoreError::InvalidWorldDimensions { .. })
    ));
    assert!(matches!(
        World::new(
            3,
            3,
            Coord::new(0, 1),
            Direction::East,
            BeeperCount::Finite(0)
        ),
        Err(CoreError::InvalidCoordinate { .. })
    ));
    assert!(matches!(
        World::new(
            3,
            3,
            Coord::new(4, 1),
            Direction::East,
            BeeperCount::Finite(0)
        ),
        Err(CoreError::InvalidCoordinate { .. })
    ));

    let mut world = corridor(3);
    let snapshot = world.clone();
    assert!(matches!(
        world.beepers_at(Coord::new(4, 1)),
        Err(CoreError::InvalidCoordinate { .. })
    ));
    assert!(matches!(
        world.set_beepers(Coord::new(0, 1), BeeperCount::Finite(2)),
        Err(CoreError::InvalidCoordinate { .. })
    ));
    assert!(matches!(
        world.set_karel(Coord::new(1, 2), Direction::North),
        Err(CoreError::InvalidCoordinate { .. })
    ));
    assert_eq!(world, snapshot);
}

#[test]
fn perimeter_blocks_all_directions_and_internal_walls_are_bilateral() {
    let mut world = World::new(
        3,
        3,
        Coord::new(1, 1),
        Direction::West,
        BeeperCount::Finite(0),
    )
    .unwrap();

    // Outer borders are implicitly blocked.
    assert!(world.is_blocked(Coord::new(1, 1), Direction::West));
    assert!(world.is_blocked(Coord::new(1, 1), Direction::South));
    assert!(world.is_blocked(Coord::new(3, 3), Direction::East));
    assert!(world.is_blocked(Coord::new(3, 3), Direction::North));

    // Cannot place internal walls on outer perimeter.
    let before = world.clone();
    assert!(matches!(
        world.add_wall(Coord::new(1, 1), Direction::West),
        Err(CoreError::InvalidWall { .. })
    ));
    assert!(matches!(
        world.add_wall(Coord::new(3, 3), Direction::North),
        Err(CoreError::InvalidWall { .. })
    ));
    assert_eq!(world, before);

    // Add wall from (2,1) East and verify it blocks (3,1) West as well.
    world.add_wall(Coord::new(2, 1), Direction::East).unwrap();
    assert!(world.is_blocked(Coord::new(2, 1), Direction::East));
    assert!(world.is_blocked(Coord::new(3, 1), Direction::West));
    assert!(
        world
            .has_internal_wall(Coord::new(2, 1), Direction::East)
            .unwrap()
    );
    assert!(
        world
            .has_internal_wall(Coord::new(3, 1), Direction::West)
            .unwrap()
    );

    // Adding the opposite side deduplicates to a single canonical edge.
    world.add_wall(Coord::new(3, 1), Direction::West).unwrap();
    assert_eq!(world.all_walls().len(), 1);

    // Removing from the opposite side clears both directions.
    assert!(
        world
            .remove_wall(Coord::new(3, 1), Direction::West)
            .unwrap()
    );
    assert!(!world.is_blocked(Coord::new(2, 1), Direction::East));
    assert!(!world.is_blocked(Coord::new(3, 1), Direction::West));
    assert!(world.all_walls().is_empty());

    // Attempting to walk through an internal wall produces BlockedByWall and leaves state intact.
    world.add_wall(Coord::new(1, 1), Direction::East).unwrap();
    world.set_karel(Coord::new(1, 1), Direction::East).unwrap();
    let before_move = world.clone();
    assert_eq!(world.try_move(), Err(RuntimeErrorKind::BlockedByWall));
    assert_eq!(world, before_move);

    // Same wall hit from the opposite side.
    world.set_karel(Coord::new(2, 1), Direction::West).unwrap();
    let before_west = world.clone();
    assert_eq!(world.try_move(), Err(RuntimeErrorKind::BlockedByWall));
    assert_eq!(world, before_west);
}

#[test]
fn beeper_errors_and_overflow_leave_world_unmodified() {
    let mut world = corridor(2);

    // Pick from empty cell.
    let before = world.clone();
    assert_eq!(
        world.try_pick_beeper(),
        Err(RuntimeErrorKind::EmptyBeeperCell)
    );
    assert_eq!(world, before);

    // Put with empty bag.
    assert_eq!(
        world.try_put_beeper(),
        Err(RuntimeErrorKind::EmptyBeeperBag)
    );
    assert_eq!(world, before);

    // Cell overflow when putting.
    world
        .set_beepers(Coord::new(1, 1), BeeperCount::Finite(u32::MAX))
        .unwrap();
    world.set_bag(BeeperCount::Finite(1));
    let before_put = world.clone();
    assert_eq!(
        world.try_put_beeper(),
        Err(RuntimeErrorKind::BeeperOverflow)
    );
    assert_eq!(world, before_put);

    // add_beepers overflow.
    assert!(matches!(
        world.add_beepers(Coord::new(1, 1), 1),
        Err(CoreError::BeeperOverflow { .. })
    ));
    assert_eq!(world, before_put);

    // Bag overflow when picking.
    world.set_bag(BeeperCount::Finite(u32::MAX));
    let before_pick = world.clone();
    assert_eq!(world.try_pick_beeper(), Err(RuntimeErrorKind::BagOverflow));
    assert_eq!(world, before_pick);

    // Setting Finite(0) removes canonical map entry.
    world
        .set_beepers(Coord::new(1, 1), BeeperCount::Finite(0))
        .unwrap();
    assert!(world.all_beepers().is_empty());

    // Infinite beepers remain infinite on pick and put.
    world
        .set_beepers(Coord::new(1, 1), BeeperCount::Infinite)
        .unwrap();
    world.set_bag(BeeperCount::Infinite);
    world.try_pick_beeper().unwrap();
    assert_eq!(
        world.beepers_at(Coord::new(1, 1)).unwrap(),
        BeeperCount::Infinite
    );
    assert_eq!(world.karel_bag(), BeeperCount::Infinite);
    world.try_put_beeper().unwrap();
    assert_eq!(world.karel_bag(), BeeperCount::Infinite);
    assert_eq!(world.total_ground_beepers_finite(), None);
}

#[test]
fn validator_enforces_depth_nodes_repeat_and_unique_ids() {
    // Nesting depth exceeded.
    let mut deep = Stmt::mv();
    for _ in 0..5 {
        deep = Stmt::sequence(vec![deep]);
    }
    let err = validate_program(
        Program::new(vec![deep]),
        ValidatorConfig {
            max_nesting_depth: 4,
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(matches!(err, ValidationError::NestingDepthExceeded { .. }));

    // Condition depth exceeded.
    let cond = !(!(!Cond::FrontIsClear));
    let err = validate_program(
        Program::new(vec![Stmt::if_then(cond, Stmt::mv())]),
        ValidatorConfig {
            max_condition_depth: 2,
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ValidationError::ConditionDepthExceeded { .. }
    ));

    // Program too large.
    let err = validate_program(
        Program::new(vec![Stmt::mv(), Stmt::mv(), Stmt::mv()]),
        ValidatorConfig {
            max_nodes: 2,
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(matches!(err, ValidationError::ProgramTooLarge { .. }));

    // Repeat count exceeds max.
    let err = validate_program(
        Program::new(vec![Stmt::repeat(11, Stmt::mv())]),
        ValidatorConfig {
            max_repeat_count: 10,
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(matches!(err, ValidationError::InvalidRepeatCount { .. }));

    // Zero repeat rejected when disallowed.
    let err = validate_program(
        Program::new(vec![Stmt::repeat(0, Stmt::mv())]),
        ValidatorConfig {
            allow_zero_repeat: false,
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(matches!(err, ValidationError::InvalidRepeatCount { .. }));

    // Duplicate NodeId rejected.
    let err = ValidatedProgram::new(Program::new(vec![
        Stmt::Move {
            node_id: Some(NodeId(42)),
        },
        Stmt::TurnLeft {
            node_id: Some(NodeId(42)),
        },
    ]))
    .unwrap_err();
    assert_eq!(
        err,
        ValidationError::DuplicateNodeId {
            node_id: NodeId(42)
        }
    );
}

#[test]
fn corridor_acceptance_oracles() {
    let three_moves = ValidatedProgram::new(Program::new(vec![
        Stmt::Move {
            node_id: Some(NodeId(1)),
        },
        Stmt::Move {
            node_id: Some(NodeId(2)),
        },
        Stmt::Move {
            node_id: Some(NodeId(3)),
        },
    ]))
    .unwrap();
    let limits = Limits::default();

    // 1. Pasillo de 4, 3 moves -> pos 4 without error.
    let r4 = run_fast(&three_moves, corridor(4), &limits);
    assert_eq!(r4.stop_reason, StopReason::HaltedNormally);
    assert_eq!(r4.world.karel_pos(), Coord::new(4, 1));
    assert_eq!(r4.counters.moves, 3);

    // 2. Pasillo de 2, 3 moves -> failure attempting 2nd move, pos 2.
    let r2 = run_fast(&three_moves, corridor(2), &limits);
    assert_eq!(
        r2.stop_reason,
        StopReason::RuntimeError(RuntimeError {
            kind: RuntimeErrorKind::BlockedByBorder,
            position: Coord::new(2, 1),
            direction: Direction::East,
            node_id: Some(NodeId(2)),
        })
    );
    assert_eq!(r2.world.karel_pos(), Coord::new(2, 1));
    assert_eq!(r2.counters.moves, 1);

    // 3. Pasillo de 6, 3 moves -> pos 4 with HaltedNormally (goal failure lives in karel-lessons).
    let r6 = run_fast(&three_moves, corridor(6), &limits);
    assert_eq!(r6.stop_reason, StopReason::HaltedNormally);
    assert_eq!(r6.world.karel_pos(), Coord::new(4, 1));
    assert_eq!(r6.counters.moves, 3);

    // 4. Pasillos 1, 2, 4, 6 with while front_is_clear { move } -> 0, 1, 3, 5 moves.
    let walk_to_wall = ValidatedProgram::new(Program::new(vec![Stmt::while_do(
        Cond::FrontIsClear,
        Stmt::mv(),
    )]))
    .unwrap();
    for (len, expected_moves) in [(1, 0), (2, 1), (4, 3), (6, 5)] {
        let res = run_fast(&walk_to_wall, corridor(len), &limits);
        assert_eq!(res.stop_reason, StopReason::HaltedNormally);
        assert_eq!(res.world.karel_pos(), Coord::new(len, 1));
        assert_eq!(res.counters.moves, expected_moves);
    }

    // 5. Pasillo de 5 with beeper at 3, 1, 5 -> 2, 0, 4 moves and beeper intact.
    let walk_to_beeper = ValidatedProgram::new(Program::new(vec![Stmt::while_do(
        !Cond::NextToBeeper,
        Stmt::mv(),
    )]))
    .unwrap();
    for (beeper_x, expected_moves) in [(3, 2), (1, 0), (5, 4)] {
        let mut w = corridor(5);
        w.set_beepers(Coord::new(beeper_x, 1), BeeperCount::Finite(1))
            .unwrap();
        let res = run_fast(&walk_to_beeper, w, &limits);
        assert_eq!(res.stop_reason, StopReason::HaltedNormally);
        assert_eq!(res.world.karel_pos(), Coord::new(beeper_x, 1));
        assert_eq!(res.counters.moves, expected_moves);
        assert_eq!(
            res.world.beepers_at(Coord::new(beeper_x, 1)).unwrap(),
            BeeperCount::Finite(1)
        );
    }
}

#[test]
fn wall_failure_step_backward_and_replay_do_not_duplicate_counters() {
    let prog = ValidatedProgram::new(Program::new(vec![
        Stmt::Move {
            node_id: Some(NodeId(1)),
        },
        Stmt::Move {
            node_id: Some(NodeId(2)),
        },
        Stmt::Move {
            node_id: Some(NodeId(3)),
        },
    ]))
    .unwrap();
    let mut session = Session::new(prog, corridor(2), Limits::default());

    let ev1 = session.step_forward().unwrap();
    assert!(matches!(
        ev1,
        StepEvent::Action {
            kind: ActionKind::Moved,
            position: Coord { x: 2, y: 1 },
            ..
        }
    ));
    let counters_after_first = *session.state().counters();

    let ev2 = session.step_forward().unwrap();
    let counters_at_error = *session.state().counters();
    let status_at_error = session.state().status().clone();
    assert!(matches!(
        ev2,
        StepEvent::Halted {
            reason: StopReason::RuntimeError(RuntimeError {
                kind: RuntimeErrorKind::BlockedByBorder,
                position: Coord { x: 2, y: 1 },
                node_id: Some(NodeId(2)),
                ..
            }),
            ..
        }
    ));

    // Stepping forward again after finishing returns SessionFinished.
    assert!(matches!(
        session.step_forward(),
        Err(CoreError::SessionFinished { .. })
    ));

    // Step backward restores exact pre-error state and counters.
    let restored = session.step_backward().unwrap();
    assert_eq!(restored.status(), &VmStatus::Running);
    assert_eq!(restored.counters(), &counters_after_first);
    assert_eq!(restored.world().karel_pos(), Coord::new(2, 1));

    // Replaying produces exact same error and exact same counters.
    let ev2_replay = session.step_forward().unwrap();
    assert_eq!(ev2_replay, ev2);
    assert_eq!(session.state().status(), &status_at_error);
    assert_eq!(session.state().counters(), &counters_at_error);
}

#[test]
fn noop_infinite_loop_exhausts_budget_cleanly() {
    let infinite_noop = ValidatedProgram::new(Program::new(vec![Stmt::while_do(
        Cond::FrontIsClear,
        Stmt::sequence(vec![]),
    )]))
    .unwrap();
    let limits = Limits {
        max_pedagogical_steps: 25,
        max_language_instructions: 100,
        max_internal_ops: 200,
        ..Default::default()
    };
    let res = run_fast(&infinite_noop, corridor(4), &limits);
    assert!(matches!(
        res.stop_reason,
        StopReason::BudgetExceeded(b) if b.kind == BudgetKind::PedagogicalSteps && b.limit == 25
    ));
    assert_eq!(res.counters.moves, 0);
    assert_eq!(res.counters.pedagogical_steps, 25);

    // Repeat with empty body also exhausts budget.
    let repeat_noop = ValidatedProgram::new(Program::new(vec![Stmt::repeat(
        1000,
        Stmt::sequence(vec![]),
    )]))
    .unwrap();
    let res2 = run_fast(&repeat_noop, corridor(4), &limits);
    assert!(matches!(
        res2.stop_reason,
        StopReason::BudgetExceeded(b) if b.kind == BudgetKind::PedagogicalSteps
    ));
}

#[test]
fn run_fast_equals_step_forward_until_done() {
    let prog = ValidatedProgram::new(Program::new(vec![
        Stmt::while_do(
            Cond::and(Cond::FrontIsClear, !Cond::NextToBeeper),
            Stmt::sequence(vec![Stmt::mv()]),
        ),
        Stmt::if_else(
            Cond::NextToBeeper,
            Stmt::while_do(Cond::NextToBeeper, Stmt::pick_beeper()),
            Stmt::turn_left(),
        ),
        Stmt::turn_off(),
    ]))
    .unwrap();

    let mut world = corridor(5);
    world
        .set_beepers(Coord::new(4, 1), BeeperCount::Finite(3))
        .unwrap();
    let limits = Limits::default();

    let batch = run_fast(&prog, world.clone(), &limits);
    let mut session = Session::new(prog, world, limits);
    while !session.state().is_finished() {
        let _ = session.step_forward().unwrap();
    }

    assert_eq!(session.state().world(), &batch.world);
    assert_eq!(session.state().counters(), &batch.counters);
    assert_eq!(
        session.state().status(),
        &VmStatus::Finished(batch.stop_reason)
    );
}

#[test]
fn edit_world_invalidates_history_and_bounded_history_evicts_oldest() {
    let prog = ValidatedProgram::new(Program::new(vec![
        Stmt::mv(),
        Stmt::mv(),
        Stmt::mv(),
        Stmt::mv(),
    ]))
    .unwrap();
    let limits = Limits {
        max_history_entries: 2,
        ..Default::default()
    };
    let mut session = Session::new(prog, corridor(5), limits);

    for _ in 0..4 {
        let _ = session.step_forward().unwrap();
    }
    assert_eq!(session.history_len(), 2);
    assert!(session.can_step_backward());
    let _ = session.step_backward().unwrap();
    let _ = session.step_backward().unwrap();
    assert!(!session.can_step_backward());
    assert!(matches!(
        session.step_backward(),
        Err(CoreError::NoHistoryToStepBack)
    ));

    // Advance again, then verify invalid edit does NOT wipe history.
    let _ = session.step_forward().unwrap();
    let rev_before = session.world_revision();
    let hist_before = session.history_len();
    assert!(matches!(
        session.edit_world(WorldEdit::AddWall {
            from: Coord::new(1, 1),
            direction: Direction::West,
        }),
        Err(CoreError::InvalidWall { .. })
    ));
    assert_eq!(session.world_revision(), rev_before);
    assert_eq!(session.history_len(), hist_before);

    // Valid edit clears history, resets state to edited world, and bumps revision.
    session
        .edit_world(WorldEdit::SetBeepers {
            coord: Coord::new(2, 1),
            count: BeeperCount::Finite(7),
        })
        .unwrap();
    assert_eq!(session.world_revision(), rev_before + 1);
    assert_eq!(session.history_len(), 0);
    assert!(!session.can_step_backward());
    assert_eq!(session.state().world().karel_pos(), Coord::new(1, 1));
    assert_eq!(
        session
            .state()
            .world()
            .beepers_at(Coord::new(2, 1))
            .unwrap(),
        BeeperCount::Finite(7)
    );
    assert_eq!(session.state().counters().moves, 0);
}

#[test]
fn ruta_del_faro_base_and_exhaustive_counts() {
    let path = [
        Coord::new(1, 1),
        Coord::new(2, 1),
        Coord::new(3, 1),
        Coord::new(4, 1),
        Coord::new(4, 2),
        Coord::new(4, 3),
        Coord::new(3, 3),
        Coord::new(2, 3),
        Coord::new(1, 3),
    ];
    let base_beepers = [0u32, 1, 0, 2, 0, 1, 0, 0, 1];

    let build_faro_world = |beepers: &[u32; 9]| -> World {
        let mut w = World::new(
            4,
            3,
            Coord::new(1, 1),
            Direction::East,
            BeeperCount::Finite(0),
        )
        .unwrap();
        for (coord, &count) in path.iter().zip(beepers.iter()) {
            w.set_beepers(*coord, BeeperCount::Finite(count)).unwrap();
        }
        w
    };

    let build_program = |cell_rule: Stmt, check_last: bool| -> ValidatedProgram {
        let mut body = vec![
            cell_rule.clone(),
            Stmt::repeat(3, Stmt::sequence(vec![Stmt::mv(), cell_rule.clone()])),
            Stmt::turn_left(),
            Stmt::repeat(2, Stmt::sequence(vec![Stmt::mv(), cell_rule.clone()])),
            Stmt::turn_left(),
            Stmt::repeat(2, Stmt::sequence(vec![Stmt::mv(), cell_rule.clone()])),
            Stmt::mv(),
        ];
        if check_last {
            body.push(cell_rule);
        }
        body.push(Stmt::turn_off());
        ValidatedProgram::new(Program::new(body)).unwrap()
    };

    let prog_pick_one = build_program(Stmt::if_then(Cond::NextToBeeper, Stmt::pick_beeper()), true);
    let prog_pick_all = build_program(
        Stmt::while_do(Cond::NextToBeeper, Stmt::pick_beeper()),
        true,
    );
    let prog_skip_last = build_program(
        Stmt::while_do(Cond::NextToBeeper, Stmt::pick_beeper()),
        false,
    );

    let limits = Limits::default();

    // Base map oracle checks.
    let w0 = build_faro_world(&base_beepers);
    let r1 = run_fast(&prog_pick_one, w0.clone(), &limits);
    assert_eq!(r1.stop_reason, StopReason::HaltedNormally);
    assert_eq!(r1.world.karel_pos(), Coord::new(1, 3));
    assert_eq!(r1.world.karel_dir(), Direction::West);
    assert_eq!(r1.world.karel_bag(), BeeperCount::Finite(4));
    assert_eq!(
        r1.world.beepers_at(Coord::new(4, 1)).unwrap(),
        BeeperCount::Finite(1)
    );

    let r2 = run_fast(&prog_pick_all, w0.clone(), &limits);
    assert_eq!(r2.stop_reason, StopReason::HaltedNormally);
    assert_eq!(r2.world.karel_pos(), Coord::new(1, 3));
    assert_eq!(r2.world.karel_dir(), Direction::West);
    assert_eq!(r2.world.karel_bag(), BeeperCount::Finite(5));
    assert_eq!(r2.world.total_ground_beepers_finite(), Some(0));

    let r3 = run_fast(&prog_skip_last, w0, &limits);
    assert_eq!(r3.stop_reason, StopReason::HaltedNormally);
    assert_eq!(r3.world.karel_pos(), Coord::new(1, 3));
    assert_eq!(r3.world.karel_dir(), Direction::West);
    assert_eq!(r3.world.karel_bag(), BeeperCount::Finite(4));
    assert_eq!(
        r3.world.beepers_at(Coord::new(1, 3)).unwrap(),
        BeeperCount::Finite(1)
    );

    // Exhaustive check across all 3^9 = 19,683 maps.
    let mut pass_pick_one = 0usize;
    let mut pass_pick_all = 0usize;
    let mut pass_skip_last = 0usize;
    let mut beepers = [0u32; 9];

    let is_faro_success = |res: &karel_core::RunResult, expected_total: u32| -> bool {
        res.stop_reason == StopReason::HaltedNormally
            && res.world.karel_pos() == Coord::new(1, 3)
            && res.world.karel_dir() == Direction::West
            && res.world.karel_bag() == BeeperCount::Finite(expected_total)
            && res.world.total_ground_beepers_finite() == Some(0)
    };

    for mut code in 0..19_683u32 {
        let mut total = 0u32;
        for slot in &mut beepers {
            let v = code % 3;
            *slot = v;
            total += v;
            code /= 3;
        }
        let w = build_faro_world(&beepers);
        if is_faro_success(&run_fast(&prog_pick_one, w.clone(), &limits), total) {
            pass_pick_one += 1;
        }
        if is_faro_success(&run_fast(&prog_pick_all, w.clone(), &limits), total) {
            pass_pick_all += 1;
        }
        if is_faro_success(&run_fast(&prog_skip_last, w, &limits), total) {
            pass_skip_last += 1;
        }
    }

    assert_eq!(pass_pick_one, 512);
    assert_eq!(pass_pick_all, 19_683);
    assert_eq!(pass_skip_last, 6_561);
}

#[test]
fn all_sensors_and_boolean_combinators_work() {
    let mut world = World::new(
        3,
        3,
        Coord::new(2, 2),
        Direction::North,
        BeeperCount::Finite(1),
    )
    .unwrap();
    world.add_wall(Coord::new(2, 2), Direction::East).unwrap();
    world
        .set_beepers(Coord::new(2, 2), BeeperCount::Finite(1))
        .unwrap();

    let combined = Cond::and(
        Cond::and(Cond::FrontIsClear, Cond::LeftIsClear),
        Cond::and(
            Cond::RightIsBlocked,
            Cond::and(
                Cond::NextToBeeper,
                Cond::and(
                    Cond::AnyBeepersInBeeperBag,
                    Cond::and(
                        Cond::FacingNorth,
                        Cond::or(Cond::FacingSouth, Cond::NotFacingEast),
                    ),
                ),
            ),
        ),
    );
    let prog = ValidatedProgram::new(Program::new(vec![Stmt::if_then(
        combined,
        Stmt::pick_beeper(),
    )]))
    .unwrap();
    let res = run_fast(&prog, world, &Limits::default());
    assert_eq!(res.stop_reason, StopReason::HaltedNormally);
    assert_eq!(res.world.karel_bag(), BeeperCount::Finite(2));
}

#[test]
fn deep_ast_rejected_iteratively_and_json_roundtrip_works() {
    let mut deep = Stmt::mv();
    for _ in 0..400 {
        deep = Stmt::sequence(vec![deep]);
    }
    let err = ValidatedProgram::new(Program::new(vec![deep])).unwrap_err();
    assert!(matches!(err, ValidationError::NestingDepthExceeded { .. }));

    let mut world = corridor(3);
    world.add_wall(Coord::new(1, 1), Direction::East).unwrap();
    world
        .set_beepers(Coord::new(2, 1), BeeperCount::Finite(2))
        .unwrap();
    let json = serde_json::to_string(&world).unwrap();
    let decoded: World = serde_json::from_str(&json).unwrap();
    assert_eq!(world, decoded);
    assert!(decoded.validate().is_ok());
}

#[test]
fn reject_invalid_world_before_execution() {
    for input in [
        r#"{"width":0,"height":1,"karel_pos":{"x":1,"y":1},"karel_dir":"East","karel_bag":{"Finite":0},"beepers":[],"walls":[]}"#,
        r#"{"width":3,"height":1,"karel_pos":{"x":4,"y":1},"karel_dir":"East","karel_bag":{"Finite":0},"beepers":[],"walls":[]}"#,
        r#"{"width":3,"height":1,"karel_pos":{"x":1,"y":1},"karel_dir":"East","karel_bag":{"Finite":0},"beepers":[{"coord":{"x":3,"y":2},"count":{"Finite":1}}],"walls":[]}"#,
        r#"{"width":3,"height":1,"karel_pos":{"x":1,"y":1},"karel_dir":"East","karel_bag":{"Finite":0},"beepers":[],"walls":[{"coord":{"x":3,"y":1},"side":"East"}]}"#,
    ] {
        assert!(serde_json::from_str::<World>(input).is_err());
    }
}

#[test]
fn replace_world_rejects_oversized_world_without_clearing_history() {
    let prog = ValidatedProgram::new(Program::new(vec![Stmt::mv(), Stmt::mv()])).unwrap();
    let mut session = Session::new(prog, corridor(3), Limits::default());
    let _ = session.step_forward().unwrap();
    let rev_before = session.world_revision();
    let hist_before = session.history_len();
    let state_before = session.state().clone();

    let oversized = World::new_with_bounds(
        101,
        1,
        Coord::new(1, 1),
        Direction::East,
        BeeperCount::Finite(0),
        karel_core::WorldBounds {
            max_width: 101,
            max_height: 1,
        },
    )
    .unwrap();
    assert!(matches!(
        session.edit_world(WorldEdit::ReplaceWorld(oversized)),
        Err(CoreError::InvalidWorldDimensions { .. })
    ));
    // Session state, revision, and history remain untouched after every rejected edit.
    assert_eq!(session.world_revision(), rev_before);
    assert_eq!(session.history_len(), hist_before);
    assert_eq!(session.state(), &state_before);
}

#[test]
fn fast_observed_and_reversible_runs_agree_even_at_limits() {
    let condition = Cond::or(
        !Cond::FacingEast,
        Cond::and(Cond::FrontIsClear, Cond::NextToBeeper),
    );
    let program = ValidatedProgram::new(Program::new(vec![
        Stmt::if_then(condition.clone(), Stmt::pick_beeper()),
        Stmt::repeat(
            2,
            Stmt::sequence(vec![Stmt::turn_left(), Stmt::turn_left()]),
        ),
        Stmt::put_beeper(),
        Stmt::while_do(Cond::NextToBeeper, Stmt::pick_beeper()),
        Stmt::mv(),
        Stmt::turn_off(),
    ]))
    .unwrap();
    let mut world = corridor(2);
    world
        .set_beepers(Coord::new(1, 1), BeeperCount::Finite(1))
        .unwrap();

    let normal = Limits::default();
    for limits in [
        normal,
        Limits {
            max_turns: 2,
            ..normal
        },
        Limits {
            max_pedagogical_steps: 1,
            ..normal
        },
        Limits {
            max_internal_ops: 0,
            ..normal
        },
        Limits {
            max_stack_depth: 1,
            ..normal
        },
    ] {
        let fast = run_fast(&program, world.clone(), &limits);
        let mut events = Vec::new();
        let observed = karel_core::run_observed(&program, world.clone(), &limits, |ev| {
            events.push(ev.clone())
        });
        assert_eq!(observed, fast);
        if limits == normal {
            assert!(
                matches!(&events[0], StepEvent::Branch {cond, result: true, ..} if cond == &condition)
            );
            assert_eq!(fast.stop_reason, StopReason::HaltedNormally);
        } else {
            assert!(matches!(fast.stop_reason, StopReason::BudgetExceeded(_)));
        }
        for capacity in [0, normal.max_history_entries] {
            let mut session = Session::new(
                program.clone(),
                world.clone(),
                Limits {
                    max_history_entries: capacity,
                    ..limits
                },
            );
            let initial = session.state().clone();
            for event in &events {
                assert_eq!(&session.step_forward().unwrap(), event);
                assert_eq!(session.last_event(), Some(event));
            }
            assert_eq!(session.state().world(), &fast.world);
            assert_eq!(session.state().counters(), &fast.counters);
            assert_eq!(
                session.state().status(),
                &VmStatus::Finished(fast.stop_reason.clone())
            );
            if capacity == 0 {
                assert_eq!(session.step_backward(), Err(CoreError::NoHistoryToStepBack));
            } else {
                for i in (0..events.len()).rev() {
                    session.step_backward().unwrap();
                    assert_eq!(session.last_event(), events[..i].last());
                }
                assert_eq!(session.state(), &initial);
            }
        }
    }
}

#[test]
fn nested_repeats_preserve_every_turn_and_the_exact_budget_boundary() {
    let program = ValidatedProgram::new(Program::new(vec![
        Stmt::repeat(10, Stmt::repeat(1000, Stmt::turn_left())),
        Stmt::turn_off(),
    ]))
    .unwrap();
    let mut limits = Limits {
        max_internal_ops: 20_024,
        max_language_instructions: 20_011,
        max_pedagogical_steps: 20_011,
        max_turns: 10_000,
        ..Limits::default()
    };
    let mut turns = 0;
    let observed = karel_core::run_observed(&program, corridor(1), &limits, |event| {
        if matches!(
            event,
            StepEvent::Action {
                kind: ActionKind::TurnedLeft,
                ..
            }
        ) {
            turns += 1;
        }
    });
    let result = run_fast(&program, corridor(1), &limits);
    assert_eq!(result, observed);
    assert_eq!(turns, 10_000);
    assert_eq!(result.counters.turns, 10_000);
    assert_eq!(result.counters.internal_ops, 20_024);
    assert_eq!(result.counters.pedagogical_steps, 20_011);
    assert_eq!(result.world.karel_dir(), Direction::East);
    assert_eq!(result.stop_reason, StopReason::HaltedNormally);

    limits.max_turns -= 1;
    let capped = run_fast(&program, corridor(1), &limits);
    assert!(
        matches!(capped.stop_reason,StopReason::BudgetExceeded(b) if b.kind==BudgetKind::Turns && b.used==9_999)
    );
    assert_eq!(capped.world.karel_dir(), Direction::South);
}

#[test]
fn wrapped_rotation_budgets_and_stack_restore() {
    let p = ValidatedProgram::new(Program::new(vec![
        Stmt::repeat(
            3,
            Stmt::sequence(vec![Stmt::turn_left(), Stmt::turn_left()]),
        ),
        Stmt::sequence(vec![
            Stmt::pick_beeper(),
            Stmt::put_beeper(),
            Stmt::turn_off(),
        ]),
    ]))
    .unwrap();
    let mut w = corridor(4);
    w.set_beepers(Coord::new(1, 1), BeeperCount::Finite(1))
        .unwrap();
    let mut walls = w.clone();
    walls.add_wall(Coord::new(1, 1), Direction::East).unwrap();
    assert!(w.is_front_clear() && !walls.is_front_clear());
    for n in 0..40 {
        let l = Limits {
            max_history_entries: 4,
            ..Limits::default()
        };
        for b in [
            Limits {
                max_internal_ops: n,
                ..l
            },
            Limits { max_turns: n, ..l },
            Limits {
                max_stack_depth: n as usize,
                ..l
            },
            Limits {
                max_language_instructions: n,
                ..l
            },
            Limits {
                max_pedagogical_steps: n,
                ..l
            },
        ] {
            let expected = karel_core::run_observed(&p, w.clone(), &b, |_| {});
            assert_eq!(run_fast(&p, w.clone(), &b), expected, "{b:?}");
            let mut s = Session::new(p.clone(), w.clone(), b);
            let mut trace = vec![];
            while !s.state().is_finished() {
                trace.push(s.state().clone());
                s.step_forward().unwrap();
            }
            for state in trace.iter().rev().take(4) {
                assert_eq!(s.step_backward().unwrap(), state);
            }
            assert!(!s.can_step_backward());
        }
    }
}

#[test]
fn session_nested_turnoff_rewinds_and_replays_cleanly() {
    let prog = ValidatedProgram::new(Program::new(vec![
        Stmt::repeat(
            2,
            Stmt::sequence(vec![Stmt::sequence(vec![
                Stmt::pick_beeper(),
                Stmt::sequence(vec![Stmt::turn_off(), Stmt::mv()]),
                Stmt::turn_left(),
            ])]),
        ),
        Stmt::mv(),
    ]))
    .unwrap();
    let mut w = corridor(4);
    w.set_beepers(Coord::new(1, 1), BeeperCount::Finite(2))
        .unwrap();

    for cap in [2usize, 16] {
        let limits = Limits {
            max_history_entries: cap,
            ..Limits::default()
        };
        let mut s = Session::new(prog.clone(), w.clone(), limits);
        let mut trace = Vec::new();
        let mut events = Vec::new();
        while !s.state().is_finished() {
            trace.push(s.state().clone());
            events.push(s.step_forward().unwrap());
        }
        let final_state = s.state().clone();
        assert_eq!(
            final_state.status(),
            &VmStatus::Finished(StopReason::HaltedNormally)
        );
        assert_eq!(final_state.counters().picks, 1);
        assert_eq!(final_state.counters().moves, 0);

        let rewound = trace.len().min(cap);
        for prev in trace.iter().rev().take(rewound) {
            assert_eq!(s.step_backward().unwrap(), prev);
        }
        assert!(!s.can_step_backward());

        // Replaying from the rewound point reproduces the exact final state and events.
        let mut replayed = Vec::new();
        while !s.state().is_finished() {
            replayed.push(s.step_forward().unwrap());
        }
        assert_eq!(replayed, events[events.len() - rewound..]);
        assert_eq!(s.state(), &final_state);
    }
}

#[test]
fn dense_world_json_preserves_order_and_last_nonzero_entry() {
    let mut w = corridor(100);
    for x in 1..=100 {
        w.set_beepers(Coord::new(x, 1), BeeperCount::Finite(x))
            .unwrap();
    }
    let original = serde_json::to_string(&w).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&original).unwrap();
    let cells = v["beepers"].as_array_mut().unwrap();
    cells.reverse();
    let mut first = cells.last().unwrap().clone();
    first["count"] = serde_json::json!({"Finite":12});
    cells.push(first.clone());
    first["count"] = serde_json::json!({"Finite":0});
    cells.push(first);
    let mut decoded: World = serde_json::from_value(v).unwrap();
    assert_eq!(decoded.beepers_at_karel(), BeeperCount::Finite(12));
    decoded
        .set_beepers(Coord::new(1, 1), BeeperCount::Finite(1))
        .unwrap();
    assert_eq!(serde_json::to_string(&decoded).unwrap(), original);
}

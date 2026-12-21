use karel_core::{
    BeeperCount::*,
    Direction::*,
    language::{Budget, Dialect, compile, legacy},
    *,
};

fn world() -> World {
    World::new(3, 2, Coord::new(2, 1), North, Finite(1)).unwrap()
}
fn aula(stmt: Stmt, w: World) -> Session {
    Session::new(
        validate_program(
            Program::new(vec![stmt, Stmt::turn_off()]),
            ValidatorConfig::default(),
        )
        .unwrap(),
        w,
        Limits::default(),
    )
}
#[test]
fn bounded_history_is_an_exact_suffix() {
    let code=compile("class program {void f(n){if(iszero(n))return;putbeeper();pickbeeper();f(pred(n));turnleft();}program(){f(16);turnoff();}}",Dialect::Java).unwrap();
    let result = code.run(world(), Budget::default());
    assert_eq!(result.counters.turns, 16);
    for cap in (0..600)
        .step_by(5)
        .chain([1, 128, 192, 256, 512, 1024, 8192, 65536])
    {
        let mut d = code.session(world(), Budget::default(), usize::MAX);
        d.set_history_byte_limit(cap);
        let mut prior = vec![];
        while d.report() != &result {
            prior.push(d.report().clone());
            assert!(d.step_forward());
            assert!(d.history_bytes() <= cap);
        }
        if cap == 65536 {
            assert_eq!(d.history_len(), prior.len());
        }
        let retained = d.history_len();
        while d.step_backward() {
            assert_eq!(d.report(), &prior.pop().unwrap());
        }
        assert_eq!(
            retained,
            (result.counters.pedagogical_steps as usize).saturating_sub(prior.len())
        );
        d.resume();
        assert_eq!(d.report(), &result);
        d.set_history_byte_limit(cap / 2);
        assert!(d.history_bytes() <= cap / 2);
        d.reset();
        assert_eq!(d.history_bytes(), 0);
        assert_eq!(d.history_byte_limit(), cap / 2);
        let mut a = aula(
            Stmt::repeat(
                20,
                Stmt::if_else(
                    Cond::and(Cond::FrontIsClear, !Cond::FacingNorth),
                    Stmt::turn_left(),
                    Stmt::turn_left(),
                ),
            ),
            world(),
        );
        a.set_history_byte_limit(cap);
        let mut prior = vec![];
        while !a.state().is_finished() {
            prior.push(a.state().clone());
            a.step_forward().unwrap();
            assert!(a.history_bytes() <= cap);
        }
        if cap == 65536 {
            assert_eq!(a.history_len(), prior.len());
        }
        a.set_history_byte_limit(cap / 2);
        assert!(a.history_bytes() <= cap / 2);
        while a.can_step_backward() {
            assert_eq!(a.step_backward().unwrap(), &prior.pop().unwrap());
        }
        a.reset();
        assert_eq!(a.history_bytes(), 0);
        assert_eq!(a.history_byte_limit(), cap / 2);
    }
}

#[test]
fn legacy_roundtrip_and_intermediate_limits() {
    let code = compile(
        "class program {program(){putbeeper();pickbeeper();turnoff();}}",
        Dialect::Java,
    )
    .unwrap();
    for dir in Direction::all() {
        let mut w = world();
        let p = w.karel_pos();
        w.set_karel(p, dir).unwrap();
        w.add_wall(p, North).unwrap();
        w.set_beepers(Coord::new(1, 2), Infinite).unwrap();
        let m = legacy::write_world(&w).unwrap();
        assert_eq!(legacy::read_world(&m).unwrap(), w);
        let mut bad = m.clone();
        bad[22] = 5;
        assert!(legacy::read_world(&bad).is_err());
        let mut bad = m.clone();
        bad[26] = 2;
        bad.extend_from_slice(&m[m.len() - 6..]);
        assert!(legacy::read_world(&bad).is_err());
        let mut rules = legacy::Rules {
            position: Some(p),
            direction: Some(dir),
            cells: vec![(p, Finite(0))],
            max_bag: Some(1),
            ..Default::default()
        };
        let k = rules.encode(&w).unwrap();
        assert_eq!(legacy::Rules::decode(&w, &k).unwrap(), rules);
        assert!(rules.matches(&code, w.clone()).unwrap());
        rules.cells[0].1 = Finite(1);
        assert!(!rules.matches(&code, w.clone()).unwrap());
        rules.cells.clear();
        rules.max_cell = Some(0);
        w.set_beepers(Coord::new(1, 2), Finite(0)).unwrap();
        assert!(!rules.matches(&code, w.clone()).unwrap());
        rules.max_cell = Some(1);
        assert!(rules.matches(&code, w.clone()).unwrap());
        assert!(legacy::import(&m, Some(&k)).is_err());
        rules.cells = vec![(p, Finite(0)), (p, Infinite)];
        assert!(rules.encode(&w).is_err());
        w.set_beepers(p, Finite(65535)).unwrap();
        assert!(legacy::write_world(&w).is_err());
    }
}

#[test]
fn classroom_and_source_agree_on_classic_sensors() {
    for (cond, name) in [
        (Cond::FrontIsClear, "frontIsClear"),
        (Cond::FrontIsBlocked, "frontIsBlocked"),
        (Cond::LeftIsClear, "leftIsClear"),
        (Cond::LeftIsBlocked, "leftIsBlocked"),
        (Cond::RightIsClear, "rightIsClear"),
        (Cond::RightIsBlocked, "rightIsBlocked"),
        (Cond::NextToBeeper, "nextToABeeper"),
        (Cond::NotNextToBeeper, "notNextToABeeper"),
        (Cond::AnyBeepersInBeeperBag, "anyBeepersInBeeperBag"),
        (Cond::NoBeepersInBeeperBag, "noBeepersInBeeperBag"),
        (Cond::FacingNorth, "facingNorth"),
        (Cond::FacingSouth, "facingSouth"),
        (Cond::FacingEast, "facingEast"),
        (Cond::FacingWest, "facingWest"),
        (Cond::NotFacingNorth, "notFacingNorth"),
        (Cond::NotFacingSouth, "notFacingSouth"),
        (Cond::NotFacingEast, "notFacingEast"),
        (Cond::NotFacingWest, "notFacingWest"),
    ] {
        let code = compile(
            &format!("class program {{program(){{if({name}())turnleft();turnoff();}}}}"),
            Dialect::Java,
        )
        .unwrap();
        for dir in Direction::all() {
            for bag in [Infinite, Finite(0)] {
                let mut w = world();
                let p = w.karel_pos();
                w.set_karel(p, dir).unwrap();
                w.set_bag(bag);
                w.set_beepers(p, bag).unwrap();
                w.add_wall(p, East).unwrap();
                let mut a = aula(Stmt::if_then(cond.clone(), Stmt::turn_left()), w.clone());
                let StepEvent::Branch { result, .. } = a.step_forward().unwrap() else {
                    panic!()
                };
                assert_eq!(
                    result,
                    code.run(w, Budget::default()).counters.turns == 1,
                    "{name}"
                );
            }
        }
    }
}

#[test]
fn fused_conditions_preserve_fault_location_and_short_circuit() {
    for expr in [
        "iszero(n)",
        "iszero(n) || frontIsClear()",
        "iszero(n) && frontIsClear()",
        "leftIsClear() || frontIsClear()",
        "frontIsClear() && (frontIsBlocked() || facingNorth())",
    ] {
        let code = compile(
            &format!(
                "class program {{
            void f(n){{
                if({expr})
                    move();
                else turnleft();
            }}
            program(){{f(0);f(1);turnoff();}}
        }}"
            ),
            Dialect::Java,
        )
        .unwrap();
        for moves in 0..3 {
            for instructions in 0..10 {
                for operations in 0..40 {
                    for values in 0..4 {
                        let b = Budget {
                            moves,
                            instructions,
                            operations,
                            values,
                            ..Default::default()
                        };
                        let r = code.run(world(), b);
                        let mut d = code.session(world(), b, 2);
                        while d.step_forward() {}
                        assert_eq!(&r, d.report(), "{expr}, {b:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn batch_resume_keeps_the_same_reversible_suffix_as_stepping() {
    let code = compile(
        "class program {program(){iterate(150){turnleft();turnleft();}turnoff();}}",
        Dialect::Java,
    )
    .unwrap();
    for cap in [0, 1, 200, 512, 1024, 4096, 65536] {
        for operations in [2, 23, 300, 901, 1100] {
            let budget = Budget {
                operations,
                ..Default::default()
            };
            let mut fast = code.session(world(), budget, 130);
            let mut scalar = code.session(world(), budget, 130);
            fast.set_history_byte_limit(cap);
            scalar.set_history_byte_limit(cap);
            fast.resume();
            while scalar.step_forward() {}
            loop {
                assert_eq!(fast.report(), scalar.report(), "{cap}, {operations}");
                assert!(fast.history_bytes() <= cap);
                assert_eq!(fast.history_len(), scalar.history_len());
                if !scalar.step_backward() {
                    break;
                }
                assert!(fast.step_backward());
            }
        }
    }
}

#[test]
fn transfer_batches_match_every_scalar_cut_and_rewind() {
    use karel_core::language::{MAX, Status};
    let max = MAX as u32;
    for body in [
        "iterate(7){pickbeeper();putbeeper();}",
        "iterate(7){putbeeper();pickbeeper();}",
        "iterate(7)\n pickbeeper();",
        "iterate(7)\n putbeeper();",
        "while(nextToABeeper())\n pickbeeper();",
        "while(anyBeepersInBeeperBag())\n putbeeper();",
        "iterate(2){iterate(3)putbeeper();while(nextToABeeper())pickbeeper();}",
        "if(frontIsClear()) { while(nextToABeeper()) pickbeeper(); }",
    ] {
        let c = compile(
            &format!("class program {{program(){{\n{body}\n turnoff();}}}}"),
            Dialect::Java,
        )
        .unwrap();
        for (cell, bag) in [
            (Finite(0), Finite(0)),
            (Finite(3), Finite(4)),
            (Finite(8), Finite(9)),
            (Infinite, Infinite),
            (Finite(max - 2), Infinite),
            (Infinite, Finite(max - 2)),
            (Finite(max), Finite(0)),
            (Finite(0), Finite(max)),
        ] {
            let mut w = world();
            w.set_bag(bag);
            w.set_beepers(w.karel_pos(), cell).unwrap();
            for i in 0..64 {
                let base = Budget {
                    instructions: 48,
                    operations: 96,
                    ..Budget::default()
                };
                for b in [
                    Budget {
                        instructions: i,
                        ..base
                    },
                    Budget {
                        operations: i,
                        ..base
                    },
                    Budget {
                        picks: i % 10,
                        puts: i % 10,
                        ..base
                    },
                    Budget {
                        values: (i % 3) as usize,
                        ..base
                    },
                ] {
                    let fast = c.run(w.clone(), b);
                    let mut d = c.session(w.clone(), b, 4);
                    while d.step_forward() {}
                    assert_eq!(&fast, d.report(), "{body} {b:?} {cell:?} {bag:?}");
                    assert_ne!(fast.status, Status::Running);
                    assert!(d.step_backward());
                    d.resume();
                    assert_eq!(&fast, d.report());
                }
            }
        }
    }
}

#[test]
fn large_world_wall_index_is_bilateral_and_copy_on_write() {
    let mut w = World::new_with_bounds(
        100,
        101,
        Coord::new(1, 1),
        East,
        Finite(0),
        language::xml::WORLD_BOUNDS,
    )
    .unwrap();
    for y in 1..=101 {
        w.add_wall(Coord::new(99, y), East).unwrap();
    }
    let saved = w.clone();
    for y in 1..=101 {
        assert!(w.remove_wall(Coord::new(100, y), West).unwrap());
        assert!(!w.has_internal_wall(Coord::new(99, y), East).unwrap());
        assert!(saved.has_internal_wall(Coord::new(100, y), West).unwrap());
    }
}

#[test]
fn large_world_json_requires_explicit_bounds() {
    let bounds = language::xml::WORLD_BOUNDS;
    let mut w =
        World::new_with_bounds(66015, 100, Coord::new(66015, 99), West, Infinite, bounds).unwrap();
    w.add_wall(w.karel_pos(), West).unwrap();
    w.set_beepers(w.karel_pos(), Infinite).unwrap();
    let json = serde_json::to_string(&w).unwrap();
    assert!(serde_json::from_str::<World>(&json).is_err());
    assert_eq!(World::from_json_with_bounds(&json, bounds).unwrap(), w);
    assert!(World::from_json_with_bounds(&json, WorldBounds::default()).is_err());
}

#[test]
fn adjusted_return_comparison_preserves_exact_limits() {
    for literal in [1, 2] {
        let src = format!(
            "class program {{int f(a,b){{return succ(a);}} program(){{iterate(2){{if(f(1,2)=={literal})turnleft();else move();}}turnoff();}}}}"
        );
        let code = compile(&src, Dialect::Java).unwrap();
        for instructions in 0..16 {
            for operations in 0..42 {
                for values in 1..=5 {
                    let budget = Budget {
                        instructions,
                        operations,
                        values,
                        ..Budget::default()
                    };
                    let mut d = code.session(world(), budget, 0);
                    while d.step_forward() {}
                    assert_eq!(code.run(world(), budget), *d.report());
                }
            }
        }
    }
}

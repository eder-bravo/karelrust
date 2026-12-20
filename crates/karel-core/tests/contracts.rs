#[path = "support/oracle.rs"]
mod oracle;
use karel_core::{
    BeeperCount::{Finite, Infinite},
    Coord,
    Direction::{self, *},
    WallEdge, World,
    language::*,
};

fn checked(src: &str) -> CheckedModule {
    CheckedModule::new(parse(src, Dialect::Java).unwrap()).unwrap()
}

fn verify(w: &World) {
    for x in 1..=w.width() {
        for y in 1..=w.height() {
            let p = Coord::new(x, y);
            for d in Direction::all() {
                let edge = WallEdge::canonical(w.width(), w.height(), p, d);
                let internal = edge.is_some_and(|e| w.all_walls().contains(&e));
                assert_eq!(w.has_internal_wall(p, d).unwrap(), internal);
                assert_eq!(w.is_blocked(p, d), edge.is_none() || internal);
            }
        }
    }
}

#[test]
fn walls_remain_bilateral_across_index_edits_and_serialization() {
    let mut w = World::new(100, 100, Coord::new(1, 1), North, Finite(0)).unwrap();
    let mut reverse = vec![];
    for x in 1..=100 {
        for y in 1..=100 {
            let p = Coord::new(x, y);
            for (d, other) in [(North, South), (East, West)] {
                if (x + 3 * y) % 7 != 0 {
                    continue;
                }
                if let Some(q) = w.neighbor(p, d) {
                    w.add_wall(p, d).unwrap();
                    w.add_wall(q, other).unwrap();
                    reverse.push((q, other));
                    if matches!(reverse.len(), 7..=9) {
                        verify(&w)
                    }
                }
            }
        }
    }
    assert_eq!(w.all_walls().len(), reverse.len());
    let original = w.clone();
    let mut restored: World = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
    verify(&restored);
    while let Some((p, d)) = reverse.pop() {
        assert!(w.remove_wall(p, d).unwrap());
        assert!(!w.remove_wall(p, d).unwrap());
        if reverse.len() == 5 {
            verify(&w);
            let sparse: World = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
            assert_eq!(w, sparse);
            assert_eq!(
                serde_json::to_string(&w).unwrap(),
                serde_json::to_string(&sparse).unwrap()
            );
        }
    }
    assert!(w.all_walls().is_empty());
    verify(&w);
    verify(&original);
    restored.add_wall(Coord::new(1, 1), North).unwrap();
    assert!(!original.is_blocked(Coord::new(1, 1), North));
    verify(&restored);
}

#[test]
fn rotation_at_budget_boundaries() {
    for k in [1, 2, 3, 4, 7] {
        let m = checked(&format!(
            "class program {{program(){{iterate(9){{{}}} turnoff();}}}}",
            "turnleft();".repeat(k)
        ));
        for dir in Direction::all() {
            let w = World::new(1, 1, Coord::new(1, 1), dir, Finite(0)).unwrap();
            for n in 0..=160 {
                for b in [
                    Budget {
                        instructions: n,
                        ..Default::default()
                    },
                    Budget {
                        turns: n,
                        instructions: 200,
                        ..Default::default()
                    },
                    Budget {
                        operations: n,
                        instructions: 200,
                        ..Default::default()
                    },
                ] {
                    let fast = m.code().run(w.clone(), b);
                    let mut slow = m.code().session(w.clone(), b, 0);
                    while slow.step_forward() {}
                    assert_eq!(slow.report(), &fast, "k={k}, {b:?}");
                    let mut resumed = m.code().session(w.clone(), b, 3);
                    resumed.resume();
                    assert_eq!(resumed.report(), &fast);
                    if b.operations == Budget::default().operations {
                        oracle::check(m.module(), w.clone(), b, &fast).unwrap();
                    }
                }
            }
        }
    }
}

#[test]
fn transfer_limit_and_infinite_sources() {
    let p = Coord::new(1, 1);
    let counts = [
        Finite(0),
        Finite(1),
        Finite(MAX as u32 - 1),
        Finite(MAX as u32),
        Infinite,
    ];
    for action in ["pickbeeper", "putbeeper"] {
        let m = checked(&format!(
            "import rekarel.debug; class program {{program(){{{action}();snapshot();turnoff();}}}}"
        ));
        for bag in counts {
            for floor in counts {
                let mut w = World::new(1, 1, p, North, bag).unwrap();
                w.set_beepers(p, floor).unwrap();
                let b = Budget {
                    instructions: 10,
                    ..Default::default()
                };
                let r = m.code().run(w.clone(), b);
                oracle::check(m.module(), w.clone(), b, &r).unwrap();
                if matches!(r.status, Status::Failed(_)) {
                    assert_eq!(w, r.world);
                    assert_eq!(r.counters.language_instructions, 0);
                } else if let (Finite(a), Finite(b), Finite(c), Finite(d)) =
                    (bag, floor, r.world.karel_bag(), r.world.beepers_at_karel())
                {
                    assert_eq!(a + b, c + d);
                }
            }
        }
    }
}

#[test]
fn tree_checks_calls_short_circuit_control_and_snapshots() {
    let m=checked("import rekarel.debug; class program {
      bool probe(n){if(iszero(n))return frontIsClear();turnleft();return probe(pred(n));}
      void walk(a,b){iterate(a){if(probe(b) && frontIsClear()){move();continue;}else break;}snapshot();}
      program(){walk(4,2);while(frontIsClear())move();turnoff();}}");
    for d in Direction::all() {
        let w = World::new(5, 5, Coord::new(3, 3), d, Finite(0)).unwrap();
        for n in 0..80 {
            for b in [
                Budget {
                    instructions: n,
                    ..Default::default()
                },
                Budget {
                    instructions: 100,
                    depth: n as u32,
                    ..Default::default()
                },
                Budget {
                    instructions: 100,
                    memory: n as u32,
                    ..Default::default()
                },
            ] {
                let r = m.code().run(w.clone(), b);
                oracle::check(m.module(), w.clone(), b, &r).unwrap();
            }
        }
    }
}

#[test]
fn navigation_uses_the_same_edges_as_the_tree() {
    let m=checked("class program {program(){
        iterate(150){if(leftIsClear())turnleft();
        if(frontIsClear())move();else if(rightIsClear())iterate(3)turnleft();else iterate(2)turnleft();}
        turnoff();}}");
    for seed in 1..=100u32 {
        let mut w = World::new(17, 19, Coord::new(9, 10), East, Finite(0)).unwrap();
        let mut state = seed;
        for x in 1..=17 {
            for y in 1..=19 {
                for d in [North, East] {
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    let p = Coord::new(x, y);
                    if state >> 30 == 0 && w.neighbor(p, d).is_some() {
                        w.add_wall(p, d).unwrap();
                    }
                }
            }
        }
        let b = Budget {
            instructions: 3000,
            ..Default::default()
        };
        let r = m.code().run(w.clone(), b);
        assert_eq!(r.status, Status::Finished);
        oracle::check(m.module(), w, b, &r).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
    }
}

#[test]
fn sensor_branch_matches_scalar_at_every_budget_boundary() {
    for body in [
        "if(frontIsClear())move();else turnleft();",
        "while(frontIsClear())move();",
        "iterate(2){if(frontIsBlocked() || leftIsClear())turnleft();else move();}",
        "if(nextToABeeper() && anyBeepersInBeeperBag())pickbeeper();",
        "if(facingWest()){}else{}",
    ] {
        let m = checked(&format!("class program {{program(){{{body}turnoff();}}}}"));
        for d in Direction::all() {
            let p = Coord::new(1, 1);
            let mut w = World::new(3, 2, p, d, Finite(1)).unwrap();
            w.set_beepers(p, Finite(1)).unwrap();
            for values in 0..=3 {
                for instructions in 0..=12 {
                    for operations in 0..=34 {
                        let b = Budget {
                            values,
                            instructions,
                            operations,
                            ..Default::default()
                        };
                        let fast = m.code().run(w.clone(), b);
                        let mut slow = m.code().session(w.clone(), b, 4);
                        while slow.step_forward() {}
                        assert_eq!(&fast, slow.report(), "{body} {d:?} {b:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn parameter_pairs_preserve_faults_lines_and_debugger_resume() {
    let w = World::new(1, 1, Coord::new(1, 1), East, Infinite).unwrap();
    for (expr, arg) in [
        ("iszero(n)", "0"),
        ("iszero(n)", "2"),
        ("iszero(pred(n))", "1"),
        ("iszero(succ(n))", "999999999"),
        ("iszero(pred(n,999999999))", "pred(0)"),
        ("isinfinite(succ(n))", "beepersInBeeperBag"),
        ("isinfinite(pred(n))", "beepersInBeeperBag"),
    ] {
        let m = checked(&format!(
            "import rekarel.globals; class program {{
            bool test(n) {{
                return {expr};
            }}
            program() {{
                if(test({arg})) turnleft();
                turnoff();
            }}
        }}"
        ));
        for operations in 0..=24 {
            for values in 0..=4 {
                let b = Budget {
                    operations,
                    values,
                    instructions: 30,
                    ..Default::default()
                };
                let r = m.code().run(w.clone(), b);
                let mut scalar = m.code().session(w.clone(), b, 8);
                while scalar.step_forward() {}
                assert_eq!(&r, scalar.report(), "{expr} {arg} {b:?}");
                let mut resumed = m.code().session(w.clone(), b, 0);
                resumed.step_forward();
                resumed.resume();
                assert_eq!(&r, resumed.report(), "{expr} {arg} {b:?}");
                if operations == 24 && values == 4 {
                    oracle::check(m.module(), w.clone(), b, &r).unwrap();
                }
            }
        }
    }
}

#[test]
fn sensor_branch_handles_offsets_across_u16_boundary() {
    // The branch skips the entire then block. An offset larger than u16
    // must fall back to the original full-width jump without truncation.
    for len in [65534, 65535, 65536] {
        let mut m = parse(
            "class program {program(){if(frontIsClear())turnleft();turnoff();}}",
            Dialect::Java,
        )
        .unwrap();
        let Kind::If(_, body, _) = &mut m.main[0].kind else {
            panic!("expected conditional")
        };
        body.resize(len, body[0].clone());
        let code = m.into_code().unwrap();
        let w = World::new(1, 1, Coord::new(1, 1), East, Finite(0)).unwrap();
        let b = Budget {
            instructions: 4,
            ..Default::default()
        };
        let r = code.run(w.clone(), b);
        let mut scalar = code.session(w, b, 0);
        while scalar.step_forward() {}
        assert_eq!(&r, scalar.report());
        assert_eq!(r.status, Status::Finished);
        assert_eq!(r.counters.turns, 0);
    }
}

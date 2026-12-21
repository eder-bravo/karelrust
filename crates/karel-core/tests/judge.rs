use karel_core::{
    BeeperCount::{Finite, Infinite},
    Coord,
    Direction::{North, West},
    World,
    language::{
        Budget, Code,
        Dialect::Java,
        Fault, Status, compile,
        judge::{Counter, JudgeError, Rule, Stage, Violation, judge},
    },
};

fn java(body: &str) -> Code {
    compile(
        &format!("class program {{ program() {{ {body} turnoff(); }} }}"),
        Java,
    )
    .unwrap()
}

fn stage<'a>(code: &'a Code, rules: &'a [Rule]) -> Stage<'a> {
    Stage {
        code,
        rules,
        budget: Budget::default(),
    }
}

#[test]
fn judge_carries_markers_forward_and_detects_actions_with_identical_final_worlds() {
    let initial = Coord::new(2, 1);
    let turn = Coord::new(2, 2);
    let goal = Coord::new(1, 2);
    let mut world = World::new(2, 2, initial, North, Infinite).unwrap();
    world.set_beepers(goal, Finite(1)).unwrap();
    let scout = java("move(); putbeeper(); iterate(2) turnleft(); move(); iterate(2) turnleft();");
    let follow = java("while(notNextToABeeper) move(); turnleft(); move();");
    let interfere =
        java("while(notNextToABeeper) move(); pickbeeper(); putbeeper(); turnleft(); move();");
    let scout_rules = [
        Rule::ReturnToStart,
        Rule::BeepersAt {
            at: turn,
            count: Finite(1),
        },
    ];
    let follow_rules = [
        Rule::Position { at: goal },
        Rule::Direction { direction: West },
        Rule::Bag { count: Infinite },
        Rule::PreserveBeepers,
        Rule::CounterAtMost {
            counter: Counter::Turns,
            max: 1,
        },
        Rule::CounterAtMost {
            counter: Counter::Picks,
            max: 0,
        },
        Rule::CounterAtMost {
            counter: Counter::Puts,
            max: 0,
        },
    ];

    let good = judge(
        &world,
        &[stage(&scout, &scout_rules), stage(&follow, &follow_rules)],
    )
    .unwrap();
    assert!(good.passed && good.stages[1].passed());
    assert_eq!(good.stages[0].report.counters.puts, 1);
    assert_eq!(good.stages[1].report.counters.puts, 0);
    assert_eq!(world.karel_pos(), initial);
    assert_eq!(world.beepers_at(turn).unwrap(), Finite(0));

    let bad = judge(
        &world,
        &[
            stage(&scout, &scout_rules),
            stage(&interfere, &follow_rules),
            stage(&scout, &[]),
        ],
    )
    .unwrap();
    assert!(!bad.passed);
    assert_eq!(bad.stages.len(), 2);
    assert_eq!(bad.stages[1].report.world, good.stages[1].report.world);
    assert_eq!(
        bad.stages[1].violations,
        [
            Violation::Counter {
                counter: Counter::Picks,
                max: 0,
                actual: 1
            },
            Violation::Counter {
                counter: Counter::Puts,
                max: 0,
                actual: 1
            },
        ]
    );
}

#[test]
fn judge_reports_a_first_changed_cell_and_stops_on_a_fault() {
    let start = Coord::new(1, 1);
    let removed = Coord::new(2, 1);
    let mut world = World::new(2, 2, start, North, Finite(0)).unwrap();
    world.set_beepers(removed, Finite(1)).unwrap();
    let code = java(
        "iterate(3) turnleft(); move(); pickbeeper(); iterate(2) turnleft(); move(); putbeeper();",
    );
    let result = judge(&world, &[stage(&code, &[Rule::PreserveBeepers])]).unwrap();
    assert!(!result.passed);
    assert_eq!(
        result.stages[0].violations,
        [Violation::Beepers {
            at: start,
            expected: Finite(0),
            actual: Finite(1),
        }]
    );

    let result = judge(
        &world,
        &[
            Stage {
                code: &code,
                rules: &[Rule::ReturnToStart],
                budget: Budget {
                    instructions: 0,
                    ..Budget::default()
                },
            },
            stage(&code, &[]),
        ],
    )
    .unwrap();
    assert!(!result.passed);
    assert_eq!(result.stages.len(), 1);
    assert_eq!(
        result.stages[0].report.status,
        Status::Failed(Fault::Instructions)
    );
    assert!(result.stages[0].violations.is_empty());
}

#[test]
fn judge_validates_rule_coordinates_before_any_stage() {
    let world = World::new(2, 2, Coord::new(1, 1), North, Infinite).unwrap();
    let code = java("");
    let at = Coord::new(3, 1);
    let invalid = [Rule::Position { at }];
    let stages = [
        stage(
            &code,
            &[Rule::CounterAtMost {
                counter: Counter::Instructions,
                max: 0,
            }],
        ),
        stage(&code, &invalid),
    ];
    assert_eq!(judge(&world, &[]), Err(JudgeError::NoStages));
    assert_eq!(
        judge(&world, &stages),
        Err(JudgeError::InvalidCoordinate {
            stage: 2,
            rule: 1,
            at
        })
    );
}

#[test]
fn each_rule_rejects_its_own_counterexample() {
    use Violation as V;
    let start = Coord::new(1, 1);
    let goal = Coord::new(1, 2);
    let mut world = World::new(2, 2, start, North, Finite(0)).unwrap();
    world.set_beepers(goal, Finite(3)).unwrap();
    let move_only = java("move();");
    let turn_only = java("turnleft();");
    let pickup = java("move(); pickbeeper();");
    let cases = [
        (
            &move_only,
            Rule::Position { at: start },
            V::Position {
                expected: start,
                actual: goal,
            },
        ),
        (
            &turn_only,
            Rule::Direction { direction: North },
            V::Direction {
                expected: North,
                actual: West,
            },
        ),
        (
            &move_only,
            Rule::ReturnToStart,
            V::Position {
                expected: start,
                actual: goal,
            },
        ),
        (
            &turn_only,
            Rule::ReturnToStart,
            V::Direction {
                expected: North,
                actual: West,
            },
        ),
        (
            &pickup,
            Rule::Bag { count: Infinite },
            V::Bag {
                expected: Infinite,
                actual: Finite(1),
            },
        ),
        (
            &pickup,
            Rule::BeepersAt {
                at: goal,
                count: Finite(3),
            },
            V::Beepers {
                at: goal,
                expected: Finite(3),
                actual: Finite(2),
            },
        ),
        (
            &pickup,
            Rule::PreserveBeepers,
            V::Beepers {
                at: goal,
                expected: Finite(3),
                actual: Finite(2),
            },
        ),
    ];
    for (code, rule, violation) in cases {
        let result = judge(&world, &[stage(code, &[rule])]).unwrap();
        assert!(!result.passed, "{rule:?}");
        assert_eq!(result.stages[0].violations, [violation]);
    }
}

#[test]
fn counter_rules_use_distinct_costs_and_allow_exact_limits() {
    let world = World::new(2, 3, Coord::new(1, 1), North, Infinite).unwrap();
    let code = java(
        "move();move();turnleft();putbeeper();putbeeper();putbeeper();putbeeper();pickbeeper();pickbeeper();pickbeeper();",
    );
    for (counter, actual) in [
        (Counter::Instructions, 10),
        (Counter::Moves, 2),
        (Counter::Turns, 1),
        (Counter::Picks, 3),
        (Counter::Puts, 4),
    ] {
        for max in [actual - 1, actual, actual + 1] {
            let rule = Rule::CounterAtMost { counter, max };
            let result = judge(&world, &[stage(&code, &[rule])]).unwrap();
            assert_eq!(result.passed, max >= actual, "{rule:?}");
            if max < actual {
                assert_eq!(
                    result.stages[0].violations,
                    [Violation::Counter {
                        counter,
                        max,
                        actual
                    }]
                );
            }
        }
    }
}

#[test]
fn consumed_inputs_match_borrowed_inputs_for_all_stages() {
    use karel_core::language::judge::judge_owned;
    let start = Coord::new(1, 1);
    let world = World::new(100, 100, start, North, Infinite).unwrap();
    let move_only = java("move();");
    let place = java("putbeeper();");
    for rules in [&[Rule::ReturnToStart][..], &[Rule::PreserveBeepers], &[]] {
        for stages in [
            vec![stage(&place, rules)],
            vec![stage(&move_only, &[]), stage(&place, rules)],
        ] {
            assert_eq!(judge_owned(world.clone(), &stages), judge(&world, &stages));
        }
    }
}

//! Local release-mode medians in ns per operation, excluding I/O and compilation unless named.
use karel_core::{BeeperCount, Coord, Direction, World, language::*};
use std::{hint::black_box, time::Instant};
fn measure<T>(name: &str, n: u32, mut f: impl FnMut() -> T) {
    for _ in 0..3 {
        black_box(f());
    }
    let mut samples = [0; 21];
    for t in &mut samples {
        let start = Instant::now();
        for _ in 0..n {
            black_box(f());
        }
        *t = start.elapsed().as_nanos() / u128::from(n);
    }
    samples.sort_unstable();
    println!("{name},{},{},{}", samples[10], samples[5], samples[15])
}
fn main() {
    let b = Budget::default();
    let w = World::new(
        100,
        100,
        Coord::new(1, 1),
        Direction::East,
        BeeperCount::Infinite,
    )
    .unwrap();
    let src = include_str!("../../../fixtures/competition/recursion.pas");
    let xml = include_str!("../../../fixtures/competition/recursion.in");
    let case = xml::input(xml).unwrap();
    let parsed = parse(src, Dialect::Pascal).unwrap();
    let code = parsed.compile().unwrap();
    let r = code.run(case.world.clone(), b);
    assert_eq!(r.world.karel_bag(), BeeperCount::Finite(3));
    println!("case,median_ns,q1_ns,q3_ns");
    measure("parse_pascal", 250, || {
        parse(black_box(src), Dialect::Pascal).unwrap()
    });
    measure("link", 500, || black_box(&parsed).compile().unwrap());
    measure("read_xml", 100, || xml::input(black_box(xml)).unwrap());
    measure("write_xml", 250, || case.output(black_box(&r)).unwrap());
    measure("corridor", 500, || {
        code.run(black_box(&case.world).clone(), b)
    });
    for (name, functions, body, n) in [
        (
            "turn_10000",
            "",
            "iterate(10){iterate(1000)turnleft();}",
            12,
        ),
        ("move_99", "", "while(frontIsClear())move();", 500),
        (
            "sensors_1000",
            "",
            "iterate(1000)if(frontIsClear() && facingEast())turnleft();",
            45,
        ),
        (
            "beepers_1000",
            "",
            "iterate(1000){putbeeper();pickbeeper();}",
            30,
        ),
        (
            "recursion_1000",
            "void walk(n){if(iszero(n))return;turnleft();walk(pred(n));}",
            "walk(1000);",
            50,
        ),
        (
            "returns_1000",
            "int f(a,b){return succ(a);}",
            "iterate(1000)if(f(1,2)==2)turnleft();",
            35,
        ),
        ("history_1000", "", "iterate(1000)turnleft();", 15),
    ] {
        let src = format!("class program{{ {functions} program(){{ {body} turnoff(); }} }}");
        let code = compile(&src, Dialect::Java).unwrap();
        let expected = code.run(w.clone(), b);
        assert_eq!(expected.status, Status::Finished);
        if name == "history_1000" {
            let mut trial = code.session(w.clone(), b, 1000);
            trial.resume();
            assert_eq!(trial.report(), &expected);
            measure("resume_no_history", 100, || {
                let mut s = code.session(w.clone(), b, 0);
                s.resume();
                s
            });
            measure(name, n, || {
                let mut s = code.session(w.clone(), b, 1000);
                s.resume();
                s
            });
            measure("rewind_100", 10, || {
                let mut s = code.session(w.clone(), b, 1000);
                s.resume();
                for _ in 0..100 {
                    assert!(s.step_backward());
                }
                s
            });
        } else {
            measure(name, n, || code.run(black_box(&w).clone(), b))
        }
    }
    {
        use karel_core::{Limits, Program, Stmt, ValidatedProgram, run_fast};
        let repeated = Stmt::repeat(1000, Stmt::sequence(vec![Stmt::turn_left(); 10]));
        let program =
            ValidatedProgram::new(Program::new(vec![repeated, Stmt::turn_off()])).unwrap();
        let limits = Limits {
            max_turns: 10000,
            max_internal_ops: 40000,
            max_pedagogical_steps: 16000,
            max_language_instructions: 16000,
            ..Limits::default()
        };
        let expected = run_fast(&program, w.clone(), &limits);
        assert_eq!(expected.counters.turns, 10000);
        assert_eq!(expected.stop_reason, karel_core::StopReason::HaltedNormally);
        measure("wrapped_turns_10000", 20, || {
            run_fast(&program, black_box(&w).clone(), &limits)
        });
    }
    let limited = compile(
        "class program{program(){iterate(999999999)turnleft();}}",
        Dialect::Java,
    )
    .unwrap();
    let budget = Budget {
        instructions: 300_001,
        ..b
    };
    let result = limited.run(w.clone(), budget);
    assert_eq!(result.status, Status::Failed(Fault::Instructions));
    assert_eq!(result.counters.turns, 100_000);
    measure("turns_instruction_limit", 5, || {
        limited.run(black_box(&w).clone(), budget)
    });
    measure("turns_limit_history", 2, || {
        let mut session = limited.session(w.clone(), budget, 128);
        session.resume();
        assert_eq!(session.report(), &result);
        session
    });
    let mut dense = w;
    for x in 1..=100 {
        for y in 1..=100 {
            dense
                .set_beepers(Coord::new(x, y), BeeperCount::Finite(2))
                .unwrap()
        }
    }
    // Includes session creation, forward execution and 100 reverse steps.
    // Use a non-rotation body so a batch optimization cannot skip writes.
    let logged = compile(
        "class program{program(){iterate(200){pickbeeper();putbeeper();}turnoff();}}",
        Dialect::Java,
    )
    .unwrap();
    let mut maze = walled_world();
    maze.set_beepers(Coord::new(1, 1), BeeperCount::Finite(1))
        .unwrap();
    for (name, world) in [("maze_rewind", &maze), ("dense_rewind", &dense)] {
        let expected = logged.run(world.clone(), b);
        assert_eq!(expected.status, Status::Finished);
        measure(name, 2, || {
            let mut s = logged.session(world.clone(), b, 256);
            s.resume();
            for _ in 0..100 {
                assert!(s.step_backward());
            }
            s
        });
    }
    let json = serde_json::to_vec(&dense).unwrap();
    measure("dense_json_write", 3, || {
        serde_json::to_vec(black_box(&dense)).unwrap()
    });
    measure("dense_json_read", 2, || {
        serde_json::from_slice::<World>(black_box(&json)).unwrap()
    });
    let mut dense2 = dense.clone();
    measure("dense_pick_put", 20000, || {
        dense2.try_pick_beeper().unwrap();
        dense2.try_put_beeper().unwrap();
        black_box(&dense2);
    });
    let mut empty = World::new(
        2,
        2,
        Coord::new(1, 1),
        Direction::East,
        BeeperCount::Infinite,
    )
    .unwrap();
    measure("sparse_put_pick", 20000, || {
        empty.try_put_beeper().unwrap();
        empty.try_pick_beeper().unwrap();
        black_box(&empty);
    });
}

fn walled_world() -> World {
    let mut w = World::new(
        100,
        100,
        Coord::new(1, 1),
        Direction::East,
        BeeperCount::Finite(0),
    )
    .unwrap();
    for x in 1..=99 {
        for y in 1..=10 {
            w.add_wall(Coord::new(x, y), Direction::East).unwrap();
        }
    }
    w
}

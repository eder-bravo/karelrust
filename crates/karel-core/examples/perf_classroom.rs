//! Reproduce the original classroom workloads. Each sample verifies the complete result.
use karel_core::*;
use std::{hint::black_box, time::Instant};

fn fixture(case: &str) -> (World, ValidatedProgram, Limits) {
    let mut w = World::new(
        7,
        7,
        Coord::new(1, 1),
        Direction::East,
        BeeperCount::Finite(0),
    )
    .unwrap();
    let mut limits = Limits {
        max_internal_ops: 10000,
        max_language_instructions: 2000,
        max_moves: 500,
        max_turns: 500,
        max_picks: 1000,
        max_puts: 1000,
        max_pedagogical_steps: 500,
        max_stack_depth: 128,
        max_history_entries: 1000,
    };
    let mut body = vec![];
    if case == "turn" {
        limits.max_turns = 10000;
        limits.max_pedagogical_steps = 50000;
        limits.max_language_instructions = 50000;
        limits.max_internal_ops = 200000;
        body.push(Stmt::repeat(10, Stmt::repeat(1000, Stmt::turn_left())));
    } else {
        for (x, y, n) in [
            (3, 1, 1),
            (5, 2, 1),
            (3, 3, 2),
            (2, 5, 1),
            (5, 5, 1),
            (7, 7, 1),
            (4, 7, 1),
        ] {
            w.set_beepers(Coord::new(x, y), BeeperCount::Finite(n))
                .unwrap();
        }
        let check = || {
            if case == "if" {
                Stmt::if_then(Cond::NextToBeeper, Stmt::pick_beeper())
            } else {
                Stmt::while_do(Cond::NextToBeeper, Stmt::pick_beeper())
            }
        };
        for (turns, moves) in [(0, 4), (1, 2), (1, 3), (3, 2), (3, 5), (1, 2), (1, 6)] {
            for _ in 0..turns {
                body.push(Stmt::turn_left());
            }
            for _ in 0..moves {
                body.extend([check(), Stmt::mv()]);
            }
        }
        body.push(check());
    }
    body.push(Stmt::turn_off());
    let p = ValidatedProgram::new(Program::new(body)).unwrap();
    (w, p, limits)
}
fn main() {
    for case in ["if", "while", "turn"] {
        let (world, prog, l) = fixture(case);
        let n = if case == "turn" { 8 } else { 128 };
        let expected = run_fast(&prog, world.clone(), &l);
        let mut final_world = World::new(
            7,
            7,
            Coord::new(1, if case == "turn" { 1 } else { 7 }),
            if case == "turn" {
                Direction::East
            } else {
                Direction::West
            },
            BeeperCount::Finite(match case {
                "turn" => 0,
                "if" => 7,
                _ => 8,
            }),
        )
        .unwrap();
        if case == "if" {
            final_world
                .set_beepers(Coord::new(3, 3), BeeperCount::Finite(1))
                .unwrap();
        }
        assert_eq!(expected.world, final_world);
        assert_eq!(expected.stop_reason, StopReason::HaltedNormally);
        assert_eq!(
            expected.counters.turns,
            if case == "turn" { 10000 } else { 10 }
        );
        eprintln!("{case} {:?}", expected.counters);
        for round in -5..21 {
            let (mut exec, mut total) = (0u128, 0u128);
            for _ in 0..n {
                let start = Instant::now();
                let world = black_box(&world).clone();
                let t = Instant::now();
                let r = black_box(run_fast(black_box(&prog), world, black_box(&l)));
                exec += t.elapsed().as_nanos();
                total += start.elapsed().as_nanos();
                assert_eq!(r, expected);
            }
            if round >= 0 {
                println!("{case},{round},{},{}", exec / n, total / n);
            }
        }
    }
}

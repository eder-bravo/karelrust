//! Median cost of constructing a world and querying internal edges.
use karel_core::language::{Budget, Dialect, Status, compile};
use karel_core::{Coord, Direction::East, World};
use std::{hint::black_box, time::Instant};
fn main() {
    let code = compile(
        "class program { program() {
        iterate(10000) { if(frontIsClear()) move(); else turnleft(); }
        turnoff();
    }}",
        Dialect::Java,
    )
    .unwrap();
    for (side, stride) in [(7, 0), (7, 10), (7, 5), (100, 500), (100, 2), (50, 3)] {
        let make = || {
            let mut w = World::new(side, side, Coord::new(1, 1), East, Default::default()).unwrap();
            if stride != 0 {
                for i in (0..side * (side - 1)).step_by(stride) {
                    w.add_wall(Coord::new(i % (side - 1) + 1, i / (side - 1) + 1), East)
                        .unwrap();
                }
            }
            w
        };
        let w = make();
        let mut builds = vec![];
        let mut executions = vec![];
        let mut queries = vec![];
        for _ in 0..9 {
            let n = 1 + 30000 / (1 + w.all_walls().len());
            let start = Instant::now();
            for _ in 0..n {
                black_box(make());
            }
            builds.push(start.elapsed().as_nanos() / n as u128);
            let start = Instant::now();
            for i in 0..250000u32 {
                let j = i.wrapping_mul(7919);
                black_box(w.is_blocked(
                    black_box(Coord::new(j % (side - 1) + 1, j / (side - 1) % side + 1)),
                    East,
                ));
            }
            queries.push(start.elapsed().as_secs_f64() * 1e9 / 250000.);
            let start = Instant::now();
            for _ in 0..25 {
                let r = black_box(code.run(w.clone(), Budget::default()));
                assert_eq!(r.status, Status::Finished);
                assert_eq!(r.counters.moves + r.counters.turns, 10000);
            }
            executions.push(start.elapsed().as_nanos() / 25);
        }
        builds.sort();
        executions.sort();
        queries.sort_by(f64::total_cmp);
        println!(
            "side={side} walls={} build_ns={} query_ns={:.2} vm_ns={}",
            w.all_walls().len(),
            builds[4],
            queries[4],
            executions[4]
        );
    }
}

//! Synthetic transfer and large navigation cases. Compile before measuring.
use karel_core::{
    BeeperCount::*,
    Coord,
    Direction::*,
    World,
    language::{Budget, Dialect, compile, xml},
};
use std::{hint::black_box, time::Instant};
fn main() {
    for (name, body, cell, bag) in [
        (
            "put_100k",
            "iterate(100000)putbeeper();",
            Finite(0),
            Infinite,
        ),
        (
            "pick_100k",
            "iterate(100000)pickbeeper();",
            Finite(100000),
            Finite(0),
        ),
        (
            "empty_cell",
            "while(nextToABeeper())pickbeeper();",
            Finite(100000),
            Finite(0),
        ),
        (
            "empty_bag",
            "while(anyBeepersInBeeperBag())putbeeper();",
            Finite(0),
            Finite(100000),
        ),
        (
            "wall_100x101",
            "iterate(10000){if(frontIsClear())move();else turnleft();}",
            Finite(0),
            Finite(0),
        ),
    ] {
        let code = compile(
            &format!("class program {{program(){{{body}turnoff();}}}}"),
            Dialect::Java,
        )
        .unwrap();
        let mut world =
            World::new_with_bounds(100, 101, Coord::new(1, 1), East, bag, xml::WORLD_BOUNDS)
                .unwrap();
        world.set_beepers(world.karel_pos(), cell).unwrap();
        if name.starts_with("wall") {
            for x in 1..=100 {
                world.add_wall(Coord::new(x, 99), North).unwrap();
            }
            for i in 0..4950 {
                let a = i * 7919 % 9900;
                world
                    .add_wall(Coord::new(a % 99 + 1, a / 99 + 1), East)
                    .unwrap();
            }
        }
        let mut reference = code.session(world.clone(), Budget::default(), 0);
        while reference.step_forward() {}
        let mut times = [0; 21];
        for time in &mut times {
            let start = Instant::now();
            for _ in 0..10 {
                let r = code.run(black_box(world.clone()), Budget::default());
                assert_eq!(&r, reference.report());
            }
            *time = start.elapsed().as_nanos() / 10;
        }
        times.sort_unstable();
        println!("{name},{}", times[10]);
    }
}

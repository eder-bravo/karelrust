//! Produce the Rust half of scripts/verify-lean.sh in deterministic order.
use karel_core::{
    BeeperCount::{self, Finite, Infinite},
    Coord,
    Direction::*,
    RuntimeErrorKind::*,
    World,
    language::{Budget, Dialect, Fault, MAX, Status, compile},
};

fn amount(n: BeeperCount) -> String {
    n.as_finite()
        .map_or_else(|| "inf".into(), |v| v.to_string())
}
fn main() {
    let p = Coord::new(1, 1);
    let counts = [
        Finite(0),
        Finite(1),
        Finite(2),
        Finite(MAX as u32 - 1),
        Finite(MAX as u32),
        Infinite,
    ];
    let pick = compile(
        "class program {program(){pickbeeper();turnoff();}}",
        Dialect::Java,
    )
    .unwrap();
    let put = compile(
        "class program {program(){putbeeper();turnoff();}}",
        Dialect::Java,
    )
    .unwrap();
    for src in counts {
        for dst in counts {
            let mut w = World::new(1, 1, p, North, dst).unwrap();
            w.set_beepers(p, src).unwrap();
            let r = pick.run(w, Budget::default());
            let mut reverse = World::new(1, 1, p, North, src).unwrap();
            reverse.set_beepers(p, dst).unwrap();
            let other = put.run(reverse, Budget::default());
            let status = match (r.status, other.status) {
                (Status::Finished, Status::Finished) => "ok",
                (
                    Status::Failed(Fault::Action(EmptyBeeperCell)),
                    Status::Failed(Fault::Action(EmptyBeeperBag)),
                ) => "empty",
                (
                    Status::Failed(Fault::Action(BagOverflow)),
                    Status::Failed(Fault::Action(BeeperOverflow)),
                ) => "full",
                pair => panic!("unexpected transfer {pair:?}"),
            };
            let (a, b) = (r.world.beepers_at_karel(), r.world.karel_bag());
            assert_eq!(
                (a, b),
                (other.world.karel_bag(), other.world.beepers_at_karel())
            );
            println!(
                "{} {} {status} {} {}",
                amount(src),
                amount(dst),
                amount(a),
                amount(b)
            );
        }
    }
    for mask in 0..256u32 {
        let mut w = World::new(7, 5, p, North, Finite(0)).unwrap();
        for y in 1..=5 {
            for x in 1..=7 {
                for (dir, shift, valid) in [(East, 0, x < 7), (North, 5, y < 5)] {
                    if valid && mask & (1 << ((x + 3 * y + shift) % 8)) != 0 {
                        w.add_wall(Coord::new(x, y), dir).unwrap();
                    }
                }
            }
        }
        for y in 1..=5 {
            for x in 1..=7 {
                for (id, d) in [("N", North), ("E", East), ("S", South), ("W", West)] {
                    let pos = Coord::new(x, y);
                    w.set_karel(pos, d).unwrap();
                    let clear = w.is_front_clear();
                    let result = w.try_move();
                    assert_eq!(clear, result.is_ok());
                    if result.is_err() {
                        assert_eq!(pos, w.karel_pos())
                    }
                    let q = w.karel_pos();
                    let out = match result {
                        Ok(()) => format!("{} {}", q.x, q.y),
                        Err(BlockedByBorder) => "border".into(),
                        Err(BlockedByWall) => "wall".into(),
                        Err(e) => panic!("{e:?}"),
                    };
                    println!("{mask} {x} {y} {id} {out}");
                }
            }
        }
    }

    let recursive = compile(
        "class program {
        void walk(n,k){if(iszero(n))return;walk(pred(n),k);}
        void start(){walk(7,0);}
        program(){start();start();turnoff();}
    }",
        Dialect::Java,
    )
    .unwrap();
    for depth in 1..12 {
        for memory in 0..22 {
            for arguments in 0..4 {
                let w = World::new(1, 1, p, North, Finite(0)).unwrap();
                let r = recursive.run(
                    w,
                    Budget {
                        depth,
                        memory,
                        arguments,
                        ..Budget::default()
                    },
                );
                assert!(matches!(
                    r.status,
                    Status::Finished
                        | Status::Failed(Fault::Stack | Fault::Memory | Fault::Arguments)
                ));
                println!(
                    "{depth} {memory} {arguments} {} {} {}",
                    r.status == Status::Finished,
                    r.max_depth,
                    r.max_memory
                );
            }
        }
    }
}

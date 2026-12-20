use karel_core::language::*;
use std::{hint::black_box, time::Instant};
fn main() {
    let module = parse(
        include_str!("../../../fixtures/competition/recursion.pas"),
        Dialect::Pascal,
    )
    .unwrap();
    for round in 0..12 {
        let start = Instant::now();
        for _ in 0..25000 {
            black_box(black_box(&module).compile().unwrap());
        }
        if round > 0 {
            println!("{}", start.elapsed().as_nanos() / 25000);
        }
    }
}

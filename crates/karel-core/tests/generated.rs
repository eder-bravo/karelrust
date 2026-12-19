mod support;

#[test]
fn regression_corpus() {
    for (name, run) in [
        ("source", support::source as fn(&[u8])),
        ("vm", support::vm),
        ("xml", support::xml),
        ("json", support::json),
    ] {
        let dir = format!("{}/../../fuzz/seeds/{name}", env!("CARGO_MANIFEST_DIR"));
        for file in std::fs::read_dir(dir).unwrap() {
            let path = file.unwrap().path();
            if path.is_file() {
                eprintln!("seed {}", path.display());
                run(&std::fs::read(path).unwrap());
            }
        }
    }
}

#[test]
fn generated_execution_and_rewind() {
    for seed in 1..=1024u32 {
        let mut n = seed;
        let bytes: [u8; 96] = std::array::from_fn(|_| {
            n ^= n << 13;
            n ^= n >> 17;
            n ^= n << 5;
            (n >> 16) as u8
        });
        support::vm(&bytes);
    }
}

#[test]
fn snapshot_is_observational_inside_iterate() {
    use karel_core::{BeeperCount, Coord, Direction, World, language::*};
    let src = include_str!("../../../fuzz/seeds/source/snapshots.java");
    let w = World::new(
        2,
        2,
        Coord::new(1, 1),
        Direction::East,
        BeeperCount::Finite(0),
    )
    .unwrap();
    let execute = |s: &str| {
        compile(s, Dialect::Java)
            .unwrap()
            .run(w.clone(), Budget::default())
    };
    let observed = execute(src);
    let plain = execute(&src.replace("snapshot();", ""));
    assert_eq!(observed.status, Status::Finished);
    assert_eq!(observed.world, plain.world);
    assert_eq!(
        observed.counters.language_instructions,
        plain.counters.language_instructions
    );
    assert_eq!(observed.counters.turns, 3);
    let turns: Vec<_> = observed.captures.iter().map(|c| c.counters.turns).collect();
    assert_eq!(turns, [1, 2, 3]);
}

#[test]
fn boolean_chain_at_depth_limit_round_trips() {
    use karel_core::language::*;
    let src = include_str!("../../../fuzz/seeds/source/chain48.java");
    let m = parse(src, Dialect::Java).unwrap();
    for dialect in [Dialect::Java, Dialect::Pascal] {
        let text = format_source(&m, dialect).unwrap();
        compile(&text, dialect).unwrap();
    }
    let too_long = src.replacen("frontIsClear()", "frontIsClear() && frontIsClear()", 1);
    assert!(compile(&too_long, Dialect::Java).is_err());
}

#[test]
fn explicit_empty_else_charges_only_the_taken_jump() {
    use karel_core::{BeeperCount, Coord, Direction, World, language::*};
    let w = World::new(
        3,
        2,
        Coord::new(1, 1),
        Direction::East,
        BeeperCount::Finite(0),
    )
    .unwrap();
    for (condition, otherwise, ic) in [
        ("frontIsClear()", "else {}", 3),
        ("frontIsClear()", "", 2),
        ("frontIsBlocked()", "else {}", 1),
    ] {
        let src = format!(
            "class program{{program(){{if({condition})turnleft();{otherwise}turnoff();}}}}"
        );
        let parsed = parse(&src, Dialect::Java).unwrap();
        let m: Module = serde_json::from_str(&serde_json::to_string(&parsed).unwrap()).unwrap();
        for dialect in [Dialect::Pascal, Dialect::Java] {
            let text = format_source(&m, dialect).unwrap();
            let c = compile(&text, dialect).unwrap();
            let r = c.run(w.clone(), Budget::default());
            assert_eq!(r.counters.language_instructions, ic);
            let r = c.run(
                w.clone(),
                Budget {
                    instructions: 3,
                    ..Budget::default()
                },
            );
            assert_eq!(
                r.status,
                if ic == 3 {
                    Status::Failed(Fault::Instructions)
                } else {
                    Status::Finished
                }
            );
        }
    }
}

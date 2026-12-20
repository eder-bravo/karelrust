// Standalone client. Only the public dependency and its serialization format are visible.
use karel_core::{
    BeeperCount::*,
    Coord, Direction, World,
    language::{Budget, CheckedModule, Dialect, Module, Status, compile, legacy, parse, xml},
};
use std::{
    fs,
    io::{BufWriter, Write},
};

fn main() {
    let src = fs::read_to_string("fixtures/competition/recursion.pas").unwrap();
    let input = fs::read_to_string("fixtures/competition/recursion.in").unwrap();
    let expected = fs::read_to_string("fixtures/competition/recursion.out").unwrap();
    let case = xml::input_strict(&input).unwrap();
    assert_eq!(xml::input_strict(&case.to_xml()).unwrap(), case);
    let checked = CheckedModule::new(parse(&src, Dialect::Pascal).unwrap()).unwrap();
    let encoded = serde_json::to_vec(checked.module()).unwrap();
    let module: Module = serde_json::from_slice(&encoded).unwrap();
    let code = module.into_code().unwrap();
    let result = code.run(case.world.clone(), case.budget);
    assert!(case.matches(&result, &expected).unwrap());
    assert!(
        !case
            .matches(&result, &expected.replace("FIN PROGRAMA", "STACK OVERFLOW"))
            .unwrap()
    );
    let java = compile(&checked.render(Dialect::Java), Dialect::Java).unwrap();
    assert!(
        case.matches(&java.run(case.world.clone(), case.budget), &expected)
            .unwrap()
    );
    let mut d = code.session(case.world.clone(), case.budget, 256);
    d.breakpoints().insert(5);
    d.run_steps(100);
    assert!(d.paused_at_breakpoint());
    assert!(d.stack().count() > 0);
    d.breakpoints().clear();
    d.step_over();
    d.step_out();
    d.resume();
    assert_eq!(d.report(), &result);
    assert!(d.step_backward());
    d.resume();
    assert_eq!(d.report(), &result);
    d.reset();
    assert!(!d.can_step_backward());
    let mdo = legacy::write_world(&case.world).unwrap();
    let mut w = legacy::read_world(&mdo).unwrap();
    assert_eq!(w, case.world);
    let rules = legacy::Rules {
        position: Some(result.world.karel_pos()),
        direction: Some(result.world.karel_dir()),
        cells: vec![(Coord::new(2, 1), Finite(0))],
        ..Default::default()
    };
    let saved = rules.encode(&w).unwrap();
    let tests = legacy::Rules::decode(&w, &saved).unwrap();
    assert!(tests.matches(&code, w.clone()).unwrap());
    w.add_wall(Coord::new(1, 1), Direction::East).unwrap();
    assert!(!tests.matches(&code, w.clone()).unwrap());
    d.replace_world(w);
    d.resume();
    assert_ne!(d.report().world, result.world);

    let program = compile(
        "import rekarel.debug; import rekarel.globals; class program {
        bool even(n){if(iszero(n)) return true; else return odd(pred(n));}
        bool odd(n){if(iszero(n)) return false; else return even(pred(n));}
        int inc(n){return succ(n);}
        void travel(n){
            if(iszero(n))return;
            if(nextToABeeper())pickbeeper();
            if(anyBeepersInBeeperBag() && even(n))putbeeper();
            if(frontIsClear())move();else turnleft();
            snapshot();
            travel(pred(n));
        }
        program(){iterate(inc(2)){travel(4);}while(frontIsClear())move();turnoff();}
    }",
        Dialect::Java,
    )
    .unwrap();
    let mut output = BufWriter::new(std::io::stdout().lock());
    for i in 0..4096u32 {
        let mut w = World::new(
            7,
            7,
            Coord::new(1 + i % 7, 1 + i / 7 % 7),
            Direction::all()[i as usize % 4],
            if i % 3 == 0 { Infinite } else { Finite(i % 5) },
        )
        .unwrap();
        for n in 0..12 {
            let p = Coord::new(1 + n % 6, 1 + n / 6);
            if i & (1 << n) != 0 {
                w.add_wall(p, Direction::East).unwrap();
            }
            if (i + n) % 5 == 0 {
                w.set_beepers(p, Finite(n + 1)).unwrap();
            }
        }
        let mut budget = Budget::default();
        match i % 8 {
            1 => budget.instructions = u64::from(i % 50),
            2 => budget.operations = u64::from(i % 120),
            3 => budget.depth = i % 12,
            4 => budget.memory = i % 8,
            5 => budget.values = (i % 12) as usize,
            6 => budget.snapshots = (i % 10) as usize,
            7 => budget.moves = u64::from(i % 6),
            _ => {}
        }
        let mut dbg = program.session(w.clone(), budget, 24);
        let report = program.run(w, budget);
        if i % 8 == 0 {
            assert_eq!(report.status, Status::Finished);
        }
        while dbg.step_forward() {}
        assert_eq!(dbg.report(), &report);
        for _ in 0..8 {
            if !dbg.step_backward() {
                break;
            }
        }
        dbg.resume();
        assert_eq!(dbg.report(), &report);
        serde_json::to_writer(&mut output, &report).unwrap();
        writeln!(output).unwrap();
    }
    output.flush().unwrap();
}

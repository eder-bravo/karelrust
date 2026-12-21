//! Shared properties for the stable regression tests and the four libFuzzer targets.
use karel_core::{language::*, *};
use std::collections::VecDeque;

fn budget() -> Budget {
    Budget {
        instructions: 96,
        operations: 384,
        depth: 16,
        memory: 32,
        values: 64,
        snapshots: 4,
        ..Budget::default()
    }
}

fn initial() -> World {
    World::new(
        4,
        4,
        Coord::new(2, 2),
        Direction::East,
        BeeperCount::Finite(2),
    )
    .unwrap()
}

fn check_code(code: &Code, w: World, b: Budget, cap: usize) -> Report {
    let expected = code.run(w.clone(), b);
    let mut stepped = code.session(w.clone(), b, 0);
    let mut trace = VecDeque::new();
    // Independent full snapshots for the last cap steps check the delta journal.
    while stepped.report().status == Status::Running {
        if cap != 0 {
            if trace.len() == cap {
                trace.pop_front();
            }
            trace.push_back((stepped.report().clone(), stepped.line()));
        }
        assert!(stepped.step_forward());
        assert!(stepped.report().counters.internal_ops <= b.operations);
    }
    assert_eq!(stepped.report(), &expected);
    let mut d = code.session(w, b, cap);
    d.resume();
    assert_eq!(d.report(), &expected);
    for (report, line) in trace.into_iter().rev() {
        assert!(d.step_backward());
        assert_eq!(d.report(), &report);
        assert_eq!(d.line(), line);
        for frame in d.stack() {
            assert_eq!(frame.values.len(), frame.params.len());
        }
    }
    assert!(!d.step_backward());
    d.resume();
    assert_eq!(d.report(), &expected);
    expected
}

fn check_module(m: Module) {
    let Ok(checked) = CheckedModule::new(m) else {
        return;
    };
    let encoded = serde_json::to_string(checked.module()).unwrap();
    assert_eq!(&Module::from_json(&encoded).unwrap(), checked.module());
    let mut expected = check_code(checked.code(), initial(), budget(), 8);
    // Formatting changes physical lines, never the logical result.
    expected.line = 0;
    for dialect in [Dialect::Java, Dialect::Pascal] {
        let out = checked.render(dialect);
        let c = compile(&out, dialect).unwrap_or_else(|e| panic!("{e}\n{out}"));
        let mut r = c.run(initial(), budget());
        r.line = 0;
        assert_eq!(r, expected, "{out}");
    }
}

pub fn source(data: &[u8]) {
    if let Ok(s) = std::str::from_utf8(data) {
        for lang in [Dialect::Pascal, Dialect::Java] {
            if let Ok(m) = parse(s, lang) {
                check_module(m)
            }
        }
    }
}

pub fn xml(data: &[u8]) {
    if data.starts_with(b"KAREL OMI.") {
        // Binary corpus entries concatenate an MDO with an optional KEC.
        let _ = legacy::import(data, None);
        if data.len() >= 30 {
            let word = |i| usize::from(u16::from_le_bytes([data[i], data[i + 1]]));
            let end = 30 + 6 * (word(24) + word(26));
            if let Some((world, settings)) = data.split_at_checked(end) {
                if let Ok(w) = legacy::read_world(world) {
                    if w.width() <= 100 && w.height() <= 100 {
                        assert_eq!(
                            legacy::read_world(&legacy::write_world(&w).unwrap()).unwrap(),
                            w
                        );
                    }
                    if let Ok(rules) = legacy::Rules::decode(&w, settings) {
                        assert_eq!(
                            legacy::Rules::decode(&w, &rules.encode(&w).unwrap()).unwrap(),
                            rules
                        );
                    }
                }
                if let Ok(case) = legacy::import(world, (!settings.is_empty()).then_some(settings))
                {
                    assert_eq!(xml::input_strict(&case.to_xml()).unwrap(), case);
                }
            }
        }
        return;
    }
    let Ok(s) = std::str::from_utf8(data) else {
        return;
    };
    let _ = xml::parse_output(s);
    let normal = xml::input(s);
    let strict = xml::input_strict(s);
    if let Ok(case) = &strict {
        assert_eq!(normal.as_ref().unwrap(), case);
    }
    // A declaration forces roxmltree, bypassing the optimized scanner.
    if s.trim_start_matches([' ', '\n', '\r', '\t'])
        .starts_with("<ejecucion")
    {
        let dom = format!("<?xml version=\"1.0\"?>{s}");
        assert_eq!(normal.as_ref().ok(), xml::input(&dom).ok().as_ref());
        assert_eq!(strict.ok(), xml::input_strict(&dom).ok());
    }
    if let Ok(case) = normal {
        if case.world.all_walls().len() < 20_000 {
            assert_eq!(xml::input_strict(&case.to_xml()).unwrap(), case);
        }
        let code = compile("class program{program(){turnoff();}}", Dialect::Java).unwrap();
        let r = code.run(case.world.clone(), budget());
        let out = case.output(&r).unwrap();
        assert!(case.matches(&r, &out).unwrap());
    }
}

pub fn json(data: &[u8]) {
    if let Ok(w) = serde_json::from_slice::<World>(data) {
        w.validate().unwrap();
        assert_eq!(
            serde_json::from_slice::<World>(&serde_json::to_vec(&w).unwrap()).unwrap(),
            w
        );
    }
    if let Ok(text) = std::str::from_utf8(data)
        && let Ok(m) = Module::from_json(text)
    {
        check_module(m)
    }
    if let Ok(p) = serde_json::from_slice::<Program>(data)
        && let Ok(p) = ValidatedProgram::new(p)
    {
        classroom(p, initial(), Limits::default());
    }
}

fn classroom(p: ValidatedProgram, w: World, b: Limits) {
    let fast = run_fast(&p, w.clone(), &b);
    let mut events = Vec::new();
    let observed = run_observed(&p, w.clone(), &b, |e| events.push(e.clone()));
    assert_eq!(fast, observed);
    let mut session = Session::new(p, w, b);
    let mut trace = VecDeque::new();
    for event in events {
        if b.max_history_entries != 0 {
            if trace.len() == b.max_history_entries {
                trace.pop_front();
            }
            trace.push_back(session.state().clone());
        }
        assert_eq!(session.step_forward().unwrap(), event);
    }
    assert_eq!(session.state().world(), &fast.world);
    assert_eq!(session.state().counters(), &fast.counters);
    assert_eq!(
        session.state().status(),
        &VmStatus::Finished(fast.stop_reason)
    );
    for prev in trace.into_iter().rev() {
        assert_eq!(session.step_backward().unwrap(), &prev);
    }
    assert!(!session.can_step_backward());
    while !session.state().is_finished() {
        session.step_forward().unwrap();
    }
    assert_eq!(session.state().world(), &fast.world);
    assert_eq!(session.state().counters(), &fast.counters);
}

// Decode short byte streams into valid, bounded programs rather than waiting
// for a byte mutator to invent a whole AST or a working recursive function.
struct Bytes<'a>(std::slice::Iter<'a, u8>);
impl Bytes<'_> {
    fn byte(&mut self) -> u8 {
        self.0.next().copied().unwrap_or(0)
    }
    fn stmt(&mut self, depth: u8) -> Stmt {
        let op = self.byte() % if depth == 0 { 5 } else { 11 };
        match op {
            0 => Stmt::turn_left(),
            1 => Stmt::mv(),
            2 => Stmt::pick_beeper(),
            3 => Stmt::put_beeper(),
            4 => Stmt::turn_off(),
            5 => Stmt::repeat(self.byte().into(), self.stmt(depth - 1)),
            6 => Stmt::sequence(vec![self.stmt(depth - 1), self.stmt(depth - 1)]),
            7 => Stmt::repeat(
                self.byte().into(),
                Stmt::sequence(vec![Stmt::turn_left(); usize::from(self.byte() % 5)]),
            ),
            _ => {
                let cond = match self.byte() % 5 {
                    0 => Cond::FrontIsClear,
                    1 => Cond::NextToBeeper,
                    2 => Cond::AnyBeepersInBeeperBag,
                    3 => Cond::and(Cond::LeftIsClear, !Cond::FacingSouth),
                    _ => Cond::or(Cond::FacingEast, Cond::RightIsBlocked),
                };
                if op == 8 {
                    Stmt::while_do(cond, self.stmt(depth - 1))
                } else {
                    Stmt::if_else(cond, self.stmt(depth - 1), self.stmt(depth - 1))
                }
            }
        }
    }
}
pub fn vm(data: &[u8]) {
    let mut bytes = Bytes(data.iter());
    let mut w = initial();
    let pos = w.karel_pos();
    let count = |n: u8| {
        if n % 8 == 7 {
            BeeperCount::Infinite
        } else {
            BeeperCount::Finite(u32::from(n % 5))
        }
    };
    w.set_bag(count(bytes.byte()));
    w.set_beepers(pos, count(bytes.byte())).unwrap();
    for dir in Direction::all() {
        if bytes.byte() & 1 == 1 {
            w.add_wall(pos, dir).unwrap();
        }
    }
    let cap = usize::from(bytes.byte() % 17);
    let b = Budget {
        instructions: bytes.byte().into(),
        operations: u64::from(bytes.byte()) * 2,
        turns: bytes.byte().into(),
        depth: u32::from(bytes.byte() % 19),
        values: usize::from(bytes.byte() % 20),
        memory: u32::from(bytes.byte() % 24),
        picks: u64::from(bytes.byte() % 9),
        puts: u64::from(bytes.byte() % 9),
        ..budget()
    };
    let n = bytes.byte();
    let body = match bytes.byte() % 5 {
        0 => format!("iterate({n}){{turnleft();turnleft();turnleft();}}"),
        1 => format!("f({n});"),
        2 => {
            format!("iterate({n}){{if(nextToABeeper())pickbeeper();else putbeeper();snapshot();}}")
        }
        3 => format!("if(g({n},2)==2 || frontIsClear())move();"),
        _ => format!(
            "iterate({n}){{if(frontIsClear()){{move();continue;}}turnleft();if(facingEast())break;}}"
        ),
    };
    let src = format!(
        "import rekarel.debug; class program{{void f(n){{if(iszero(n))return;turnleft();f(pred(n));}} int g(a,b){{iterate(a){{if(iszero(b))return a;return g(pred(a),pred(b));}}return b;}} program(){{{body}turnoff();}}}}"
    );
    let c = compile(&src, Dialect::Java).unwrap();
    check_code(&c, w.clone(), b, cap);
    let limits = Limits {
        max_internal_ops: b.operations,
        max_language_instructions: b.instructions,
        max_pedagogical_steps: bytes.byte().into(),
        max_stack_depth: b.depth as usize,
        max_turns: b.turns,
        max_moves: bytes.byte().into(),
        max_picks: b.picks,
        max_puts: b.puts,
        max_history_entries: cap,
    };
    let p = Program::new((0..5).map(|_| bytes.stmt(4)).collect());
    classroom(ValidatedProgram::new(p).unwrap(), w, limits);
}

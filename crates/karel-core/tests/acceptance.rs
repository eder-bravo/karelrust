use karel_core::{
    BeeperCount::*,
    Direction::*,
    language::{self as lang, Budget, Dialect::*, Fault, Status, legacy, xml},
    *,
};

const XML: &str = include_str!("../../../fixtures/competition/recursion.in");
fn read_both(s: &str) -> Result<xml::Case, String> {
    let fast = xml::input_strict(s);
    let dom = xml::input_strict(&format!("<?xml version=\"1.0\"?>{s}"));
    assert_eq!(fast.as_ref().ok(), dom.as_ref().ok(), "{s}");
    fast
}
#[test]
fn invalid_xml_in_both_readers() {
    for (from, to) in [
        ("1.1", "2.0"),
        ("ejecucion", "otro"),
        ("condiciones", "condiciones error='1'"),
        ("<mundos>", "<mundos/><mundos>"),
        ("<programas>", "<programas/><programas>"),
        ("<condiciones ", "<condiciones/><condiciones "),
        ("</mundo>", "<invalido/></mundo>"),
        ("</mundos>", "<mundo/></mundos>"),
        ("</programas>", "<programa/></programas>"),
        ("</programa>", "<error/></programa>"),
        ("ancho=\"5\"", "ancho='0'"),
        ("ancho=\"5\"", "ancho='4294967296'"),
        ("alto=\"3\"", "alto='-1'"),
        ("alto=\"3\"", "alto=''"),
        ("xKarel=\"1\"", "xKarel='0'"),
        ("ESTE", "A"),
        ("mochilaKarel=\"0\"", "mochilaKarel='-2'"),
        ("mundoDeEjecucion=\"pasillo\"", "mundoDeEjecucion='nada'"),
        ("10000000", "18446744073709551616"),
        ("10000000", ""),
        ("10000000", "123!"),
        ("llamadaMaxima=\"5\"", "llamadaMaxima='3.1'"),
        ("<monton x=\"2\"", "<monton x='6'"),
        ("UNIVERSO", "INEXISTENTE"),
        ("y2=\"1\"", ""),
        ("y2=\"1\"", "y2='0'"),
        ("y2=\"1\"", "y2='2' x2='2'"),
        ("y2=\"1\"", "y2='4'"),
        ("y2=\"1\"", "y2='a'"),
        ("x2=\"1\"", "x2='a'"),
        ("x2=\"1\"", "x2='6'"),
        (
            "llamadaMaxima=\"5\"/>",
            "llamadaMaxima='5'><otro/></condiciones>",
        ),
        (
            "llamadaMaxima=\"5\"/>",
            "llamadaMaxima='5'><comando nombre='INVALIDO' maximoNumeroDeEjecuciones='7'/></condiciones>",
        ),
    ] {
        assert!(XML.contains(from));
        assert!(read_both(&XML.replace(from, to)).is_err(), "{from} -> {to}");
    }
    for s in [
        "<ejecucion/>",
        "<ejecucion><mundos/></ejecucion>",
        "<ejecucion><mundos><mundo ancho='2' alto='1'/></mundos></ejecucion>",
        "<ejecucion><mundos><mundo ancho='2' alto='1'/></mundos><programas/></ejecucion>",
    ] {
        assert!(read_both(s).is_err());
    }
    let huge = " ".repeat(16 * 1024 * 1024 + 1);
    assert!(xml::input(&huge).is_err());
    assert!(xml::parse_output(&huge).is_err());
    assert!(xml::parse_output(&format!("<resultados><programas><programa resultadoEjecucion='OK'/></programas>{}{}</resultados>","<a>".repeat(10),"</a>".repeat(10))).is_err());
}
#[test]
fn xml_exports_preserve_dumps_walls_and_budgets() {
    let mut case = xml::input_strict(XML).unwrap();
    case.world_name = "A<&\"'\tB\r\n>".into();
    case.program_name = case.world_name.clone();
    case.budget.moves = 1;
    case.budget.picks = 2;
    case.budget.puts = 3;
    case.budget.turns = 4;
    case.budget.instructions = u64::MAX - 1;
    case.cells.insert(Coord::new(1, 2));
    for d in Direction::all() {
        case.world.set_karel(Coord::new(1, 1), d).unwrap();
        for name in [
            "GIRA_IZQUIERDA",
            "DEJA_ZUMBADOR",
            "INSTRUCCIONES",
            "MUNDO",
            "MOCHILA",
            "POSICION",
            "ORIENTACION",
        ] {
            case.dumps.clear();
            case.dumps.insert(name.into());
            let x = case.to_xml();
            assert_eq!(read_both(&x).unwrap(), case);
            let r = lang::compile("class program{program(){turnoff();}}", Java)
                .unwrap()
                .run(case.world.clone(), case.budget);
            let out = case.output(&r).unwrap();
            assert!(case.matches(&r, &out).unwrap());
        }
    }
    for wall in [
        "x1='0' y1='1' y2='0'",
        "x1='5' y1='3' y2='0'",
        "x1='5' y1='0' x2='0'",
        "x1='5' y1='3' x2='0'",
    ] {
        let s = XML.replace("</mundo>", &format!("<pared {wall}/></mundo>"));
        assert_eq!(read_both(&s).unwrap(), xml::input(XML).unwrap());
    }
    let s = XML.replace(
        "llamadaMaxima=\"5\"/>",
        "llamadaMaxima='5'><comando nombre='AVANZA' maximoNumeroDeEjecuciones='-1'/></condiciones>",
    );
    assert_eq!(read_both(&s).unwrap().budget.moves, u64::MAX);
    let a = "<resultados><programas><programa resultadoEjecucion='OK'/></programas><a><x/><y/></a><a><x/></a><a><z/></a></resultados>";
    let b = "<resultados><programas><programa resultadoEjecucion='OK'/></programas><a><z/></a><a><x/></a><a><y/><x/></a></resultados>";
    assert_eq!(xml::parse_output(a).unwrap(), xml::parse_output(b).unwrap());
}
#[test]
fn xml_verdicts() {
    use Fault::*;
    use RuntimeErrorKind::*;
    let case = xml::input(XML).unwrap();
    let code = lang::compile("class program{program(){turnoff();}}", Java).unwrap();
    let mut report = code
        .session(case.world.clone(), case.budget, 0)
        .report()
        .clone();
    assert!(case.output(&report).is_err());
    for (f, reason) in [
        (Action(BlockedByBorder), "MOVIMIENTO INVALIDO"),
        (Action(BlockedByWall), "MOVIMIENTO INVALIDO"),
        (Action(EmptyBeeperCell), "ZUMBADOR INVALIDO MUNDO"),
        (Action(EmptyBeeperBag), "ZUMBADOR INVALIDO MOCHILA"),
        (Action(BeeperOverflow), "DEMASIADOS ZUMBADORES (MUNDO)"),
        (Action(BagOverflow), "DEMASIADOS ZUMBADORES (MOCHILA)"),
        (Overflow, "INTEGER OVERFLOW"),
        (Underflow, "INTEGER UNDERFLOW"),
        (Stack, "STACK OVERFLOW"),
        (Memory, "LIMITE DE MEMORIA DEL STACK"),
        (Arguments, "LIMITE DE LONGITUD DE LLAMADA"),
        (Instructions, "LIMITE DE INSTRUCCIONES GENERAL"),
        (Moves, "LIMITE DE INSTRUCCIONES AVANZA"),
        (Turns, "LIMITE DE INSTRUCCIONES IZQUIERDA"),
        (Picks, "LIMITE DE INSTRUCCIONES COGE_ZUMBADOR"),
        (Puts, "LIMITE DE INSTRUCCIONES DEJA_ZUMBADOR"),
    ] {
        report.status = Status::Failed(f);
        assert!(
            case.output(&report)
                .unwrap()
                .contains(&format!("resultadoEjecucion=\"{reason}\""))
        );
    }
    for f in [Snapshots, Operations, Values] {
        report.status = Status::Failed(f);
        assert!(case.output(&report).is_err());
    }
}

fn sample() -> World {
    World::new(2, 2, Coord::new(1, 1), North, Finite(1)).unwrap()
}

#[test]
fn binary_rejects_malformed_coordinates_counts_and_flags() {
    let mut w = sample();
    let p = w.karel_pos();
    w.set_beepers(p, Infinite).unwrap();
    let data = legacy::write_world(&w).unwrap();
    for (i, n) in [
        (6, 0),
        (7, 1001),
        (9, 0),
        (10, 3),
        (15, 0),
        (16, 3),
        (17, 16),
        (data.len() / 2 - 3, 3),
    ] {
        let mut bad = data.clone();
        bad[2 * i..2 * i + 2].copy_from_slice(&u16::to_le_bytes(n));
        assert!(legacy::read_world(&bad).is_err(), "{i}");
    }
    let rules = legacy::Rules {
        direction: Some(East),
        position: Some(p),
        cells: vec![(p, Infinite)],
        ..Default::default()
    };
    let bytes = rules.encode(&w).unwrap();
    for i in [0, 3, 6, 9, 12, 15, 18, 21, 24, 27, 22, 23, 25, 28, 30, 31] {
        let mut bad = bytes.clone();
        bad[i * 2] = 4;
        assert!(legacy::Rules::decode(&w, &bad).is_err(), "{i}");
    }
    assert!(legacy::Rules::decode(&w, &vec![0; 800000]).is_err());
    let code = lang::compile("class program{program(){pickbeeper();turnoff();}}", Java).unwrap();
    let mut r = legacy::Rules::default();
    assert!(r.matches(&code, w.clone()).unwrap());
    r.position = Some(Coord::new(1, 2));
    assert!(!r.matches(&code, w.clone()).unwrap());
    r.position = None;
    r.direction = Some(East);
    assert!(!r.matches(&code, w.clone()).unwrap());
    r.direction = None;
    r.max_bag = Some(0);
    assert!(!r.matches(&code, w.clone()).unwrap());
    r.max_bag = Some(1);
    assert!(!r.matches(&code, w.clone()).unwrap());
    r.max_bag = Some(2);
    r.max_cell = Some(2);
    assert!(!r.matches(&code, w.clone()).unwrap());
    r.max_cell = Some(u16::MAX);
    assert!(r.matches(&code, w.clone()).unwrap());
    r.picks = Some(0);
    assert!(!r.matches(&code, w).unwrap());
}

#[test]
fn dialect_edges_and_source_limits() {
    let pas = "iniciar-programa {áéíóú} (*comentario*) inicia-ejecución si frente-libre e orientado-al-norte u frente-bloqueado entonces avanza si-no gira-izquierda; apágate; termina-ejecución finalizar-programa;";
    let code = lang::compile(pas, Pascal).unwrap();
    assert_eq!(code.run(sample(), Budget::default()).counters.moves, 1);
    let good = "\u{feff}class program { // comment\n void Áéíóú() { if(1<=1 & frontIsClear()) move(); } program(){;{Áéíóú();}turnoff();}}";
    let m = lang::parse(good, Java).unwrap();
    assert_eq!(
        m.compile()
            .unwrap()
            .run(sample(), Budget::default())
            .counters
            .moves,
        1
    );
    for dialect in [Java, Pascal] {
        let text = lang::format_source(&m, dialect).unwrap();
        assert_eq!(
            lang::compile(&text, dialect)
                .unwrap()
                .run(sample(), Budget::default())
                .counters
                .moves,
            1
        );
    }
    for bad in [
        "class program {void 9(){} program(){}}",
        "class program {void f() ;program(){}}",
        "class program {int f(){return 10000000000000000000000;} program(){}}",
        "class program {program(){move;}}",
        "class program {program(){",
        "class program {program(){@}}",
        "import rekarel.wrong; class program {program(){}}",
        "class program {program(){}} trailing",
        "class program {program(){/* missing",
        "class program {program(){if(frontIsClear()<frontIsBlocked())move();}}",
        "class program {program(){if(move()==1)turnoff();}}",
        "class program {void f(){} void f(){} program(){}}",
        "class program {program(){if(iszero(succ(0,1000000000)))turnoff();}}",
    ] {
        assert!(lang::compile(bad, Java).is_err(), "{bad}");
    }
    for bad in [
        "iniciar-programa {",
        "iniciar-programa (*",
        "iniciar-programa define-prototipo-instruccion f; define-prototipo-instruccion f; inicia-ejecucion termina-ejecucion finalizar-programa",
    ] {
        assert!(lang::parse(bad, Pascal).is_err());
    }
    for bad in [
        " ".repeat(2_000_001),
        format!("class program {{program(){{{}}}}}", ";".repeat(300_001)),
        "a".repeat(257),
    ] {
        assert!(lang::parse(&bad, Java).is_err());
    }
    for id in ["1", "", "foo?", "move", "program", &"a".repeat(257)] {
        let mut other = m.clone();
        other.functions[0].name = id.into();
        assert!(other.compile().is_err());
    }
    let mut other = m.clone();
    other.version = 2;
    assert!(other.compile().is_err());
    let mut other = m.clone();
    other.functions[0].params = (0..256).map(|n| format!("a{n}")).collect();
    assert!(other.compile().is_err());
}

#[test]
fn history_boundaries_and_debugger_commands() {
    assert_eq!(NodeId(13).to_string(), "#13");
    assert_eq!(DEFAULT_HISTORY_BYTES, 8_388_608);
    let code=lang::compile("class program {\nvoid f(n){\n if(n<=0)return;\n f(pred(n));\n turnleft();\n}\nprogram(){\n f(3);\n turnoff();}}",Java).unwrap();
    let mut d = code.session(sample(), Budget::default(), 32);
    assert_eq!(d.history_byte_limit(), DEFAULT_HISTORY_BYTES);
    d.breakpoints().insert(8);
    assert_eq!(d.run_steps(0), 0);
    assert_eq!(d.run_steps(100), 0);
    assert!(d.paused_at_breakpoint());
    d.breakpoints().clear();
    assert!(d.step_forward());
    assert!(d.history_bytes() > 0);
    assert_eq!(d.stack().count(), 1);
    d.step_out();
    assert_eq!(d.stack().count(), 0);
    assert_eq!(d.report().counters.turns, 3);
    d.step_out();
    d.resume();
    assert_eq!(d.report().status, Status::Finished);
    let used = d.history_bytes();
    d.set_history_byte_limit(used);
    assert_eq!(d.history_bytes(), used);
    d.set_history_byte_limit(0);
    assert_eq!(d.history_bytes(), 0);
    assert!(!d.step_backward());
    d.reset();
    d.resume();
    assert_eq!(d.report().counters.turns, 3);
}

#[test]
fn classroom_history_charges_each_box_and_releases_it() {
    let mut used = vec![];
    for cond in [
        Cond::FacingNorth,
        !!Cond::FacingNorth,
        Cond::and(!Cond::FacingEast, !!Cond::FacingNorth),
    ] {
        let program =
            ValidatedProgram::new(Program::new(vec![Stmt::if_then(cond, Stmt::turn_left())]))
                .unwrap();
        let mut s = Session::new(program, sample(), Limits::default());
        assert_eq!(s.history_byte_limit(), DEFAULT_HISTORY_BYTES);
        assert_eq!(s.limits(), &Limits::classroom_v1());
        assert_eq!(s.initial_world(), &sample());
        assert!(matches!(
            s.step_forward().unwrap(),
            StepEvent::Branch { result: true, .. }
        ));
        let first = s.history_bytes();
        assert!(first > 0);
        s.step_forward().unwrap();
        used.push(s.history_bytes());
        s.step_backward().unwrap();
        assert_eq!(s.history_bytes(), first);
    }
    assert_eq!(used[1] - used[0], 2 * size_of::<Cond>());
    assert_eq!(used[2] - used[0], 5 * size_of::<Cond>());
}

#[test]
fn world_edit_and_border_contracts() {
    let p = Coord::new(1, 1);
    for (d, opposite) in [(North, South), (South, North), (West, East), (East, West)] {
        assert_eq!(d.opposite(), opposite);
        for q in [
            Coord::new(0, 1),
            Coord::new(1, 0),
            Coord::new(3, 1),
            Coord::new(1, 3),
        ] {
            let mut w = sample();
            assert_eq!(WallEdge::canonical(2, 2, q, d), None);
            assert_eq!(w.neighbor(q, d), None);
            assert!(w.is_blocked(q, d));
            assert!(w.add_wall(q, d).is_err());
            assert!(w.remove_wall(q, d).is_err());
            assert!(w.set_karel(q, d).is_err());
            assert!(w.set_beepers(q, Infinite).is_err());
            assert_eq!(w, sample());
        }
    }
    let prog = ValidatedProgram::new(Program::new(vec![Stmt::turn_left()])).unwrap();
    let mut s = Session::new(prog, sample(), Limits::default());
    for (i, change) in [
        WorldEdit::AddWall {
            from: p,
            direction: North,
        },
        WorldEdit::RemoveWall {
            from: p,
            direction: North,
        },
        WorldEdit::SetBag { bag: Infinite },
        WorldEdit::SetKarel {
            pos: Coord::new(2, 2),
            direction: East,
        },
        WorldEdit::ReplaceWorld(sample()),
    ]
    .into_iter()
    .enumerate()
    {
        s.step_forward().unwrap();
        s.edit_world(change).unwrap();
        assert_eq!(s.world_revision(), i as u64 + 1);
        assert_eq!(s.history_bytes(), 0);
        let w = s.initial_world();
        assert_eq!(w.is_blocked(p, North), i == 0);
        if i == 2 {
            assert_eq!(w.karel_bag(), Infinite)
        }
        if i == 3 {
            assert_eq!((w.karel_pos(), w.karel_dir()), (Coord::new(2, 2), East))
        }
    }
    assert_eq!(s.initial_world(), &sample());
    let mut huge =
        World::new_with_bounds(101, 101, p, South, Finite(0), xml::WORLD_BOUNDS).unwrap();
    for x in 1..=10 {
        huge.add_wall(Coord::new(x, 1), North).unwrap();
    }
    assert_eq!(huge.all_walls().len(), 10);
    for n in [0, 1, 2, 10, u32::MAX] {
        let mut w = sample();
        w.set_beepers(p, Finite(n)).unwrap();
        assert_eq!(w.total_ground_beepers_finite(), Some(u64::from(n)));
        assert_eq!(w.add_beepers(p, 1).is_err(), n == u32::MAX);
        w.set_beepers(p, Infinite).unwrap();
        w.add_beepers(p, u32::MAX).unwrap();
        assert_eq!(w.total_ground_beepers_finite(), None);
    }
}
#[test]
fn faults_at_first_operation_and_stack_boundaries() {
    let c = lang::compile(
        "class program{void f(a,b){turnleft();}program(){f(2,3);turnoff();}}",
        Java,
    )
    .unwrap();
    for (depth, memory, arguments, instructions, operations, fault) in [
        (0, 0, 0, 0, 0, Fault::Instructions),
        (0, 0, 0, 1, 0, Fault::Operations),
        (0, 0, 0, 1, 1, Fault::Stack),
        (1, 2, 1, 30, 30, Fault::Stack),
        (2, 2, 1, 30, 30, Fault::Memory),
        (2, 3, 1, 30, 30, Fault::Arguments),
    ] {
        let b = Budget {
            depth,
            memory,
            arguments,
            instructions,
            operations,
            ..Default::default()
        };
        let r = c.run(sample(), b);
        assert_eq!(r.status, Status::Failed(fault));
        let mut d = c.session(sample(), b, 100);
        d.run_steps(100);
        assert_eq!(d.report(), &r);
    }
    let d = Budget {
        depth: 2,
        memory: 3,
        arguments: 2,
        ..Default::default()
    };
    assert_eq!(c.run(sample(), d).status, Status::Finished);
}

#[test]
fn exact_validation_statistics_and_inclusive_bounds() {
    let leaf = Stmt::turn_off();
    let atom = Cond::FrontIsClear;
    for parent in [
        Stmt::sequence(vec![leaf.clone()]),
        Stmt::if_then(atom.clone(), leaf.clone()),
        Stmt::if_else(atom.clone(), leaf.clone(), Stmt::turn_left()),
        Stmt::repeat(1, leaf.clone()),
        Stmt::while_do(atom.clone(), leaf.clone()),
    ] {
        let count = if matches!(parent, Stmt::IfElse { .. }) {
            3
        } else {
            2
        };
        let p = Program::new(vec![parent]);
        let cfg = ValidatorConfig {
            max_nodes: count,
            max_nesting_depth: 2,
            ..Default::default()
        };
        let valid = validate_program(p.clone(), cfg).unwrap();
        assert_eq!(valid.program(), &p);
        let stats = valid.stats();
        assert_eq!(stats.node_count, count);
        assert_eq!(stats.max_nesting_depth, 2);
        for small in [
            ValidatorConfig {
                max_nodes: count - 1,
                ..cfg
            },
            ValidatorConfig {
                max_nesting_depth: 1,
                ..cfg
            },
        ] {
            assert!(validate_program(p.clone(), small).is_err());
        }
    }
    for c in [
        Cond::and(!atom.clone(), atom.clone()),
        Cond::and(atom.clone(), !atom.clone()),
        Cond::or(!atom.clone(), atom.clone()),
        Cond::or(atom.clone(), !atom.clone()),
    ] {
        let p = Program::new(vec![Stmt::if_then(c, Stmt::turn_off())]);
        for depth in 0..=4 {
            let r = validate_program(
                p.clone(),
                ValidatorConfig {
                    max_condition_depth: depth,
                    ..Default::default()
                },
            );
            if depth < 3 {
                assert!(matches!(
                    r,
                    Err(ValidationError::ConditionDepthExceeded { .. })
                ));
            } else {
                assert_eq!(r.unwrap().stats().max_condition_depth, 3);
            }
        }
    }
}

#[test]
fn empty_and_tight_programs_match_observed_transitions() {
    let mut options = vec![
        vec![],
        vec![Stmt::sequence(vec![])],
        vec![Stmt::repeat(0, Stmt::turn_left())],
        vec![Stmt::while_do(Cond::FacingNorth, Stmt::turn_left())],
        vec![Stmt::if_then(Cond::FacingNorth, Stmt::turn_left())],
        vec![Stmt::repeat(2, Stmt::turn_left())],
        vec![Stmt::repeat(
            2,
            Stmt::sequence(vec![Stmt::turn_left(), Stmt::turn_left()]),
        )],
    ];
    options.push(vec![
        Stmt::repeat(2, Stmt::sequence(vec![])),
        Stmt::turn_off(),
    ]);
    for body in options {
        let program = ValidatedProgram::new(Program::new(body)).unwrap();
        for depth in 0..=5 {
            for budget in 0..=12 {
                for limits in [
                    Limits {
                        max_stack_depth: depth,
                        max_internal_ops: budget,
                        ..Default::default()
                    },
                    Limits {
                        max_stack_depth: depth,
                        max_language_instructions: budget,
                        ..Default::default()
                    },
                    Limits {
                        max_stack_depth: depth,
                        max_pedagogical_steps: budget,
                        ..Default::default()
                    },
                ] {
                    let r = run_fast(&program, sample(), &limits);
                    let o = run_observed(&program, sample(), &limits, |_| {});
                    assert_eq!(r, o, "{:?} {limits:?}", program.program());
                    let mut s = Session::new(program.clone(), sample(), limits);
                    let mut steps = 0;
                    while !s.state().is_finished() {
                        s.step_forward().unwrap();
                        steps += 1;
                        assert!(steps < 30);
                    }
                    assert_eq!(s.state().world(), &r.world);
                    assert_eq!(s.state().counters(), &r.counters);
                }
            }
        }
    }
}

#[test]
fn xml_lexical_boundaries_are_consistent() {
    let orig = xml::input_strict(XML).unwrap();
    for (from, to) in [
        ("</mundos>", "</mundos  >"),
        ("</mundo>", "</mundo\n>"),
        ("</ejecucion>", "</ejecucion\t>"),
        ("</programas>", "</programas >"),
        ("</programa>", "</programa >"),
        ("<mundos>", "<mundos prueba='1'>"),
        ("<mundos>", "<mundos atribúto='á'>"),
        ("ancho=\"5\"", "ancho = '5'"),
        ("ancho=\"5\"", "ancho = \"0000000005\""),
        ("AVANZA", "avanza"),
        ("10000000", "0000000000010000000"),
        (
            "<pared x1=\"4\" y1=\"0\" y2=\"1\"/>",
            "<pared x1='4' y1='0' y2='1'>  </pared >",
        ),
    ] {
        assert_eq!(
            read_both(&XML.replace(from, to)).unwrap(),
            orig,
            "{from} -> {to}"
        );
    }
    for frag in [
        "<",
        "<a",
        "<a x",
        "<a x ",
        "<a x=",
        "<a x='",
        "<a x=1",
        "</a",
        "</a/",
        "<a:b/>",
        "<a x:y='1'/>",
        "<a x=\"<\"/>",
        "<a x=\"&\"/>",
        "<a \0>",
        "<a x='z'",
        "<a x='z'/",
        "<a x='z'y='z'/>",
        "<a x=\"z\" x='a'/>",
    ] {
        let broken = XML.replace("<mundos>", &format!("{frag}<mundos>"));
        assert!(read_both(&broken).is_err(), "{frag:?}");
    }
    for prefix in [
        "<ejecucion",
        "<ejecucion ",
        "<ejecucion ver",
        "<ejecucion version",
        "<ejecucion version =",
        "<ejecucion version ='",
        "<ejecucion version =\"",
        "<ejecucion version =0",
        "<ejecucion version ='1.0'/",
        "<ejecucion><mundos><mundo",
        "<ejecucion><mundos></mundos h>",
    ] {
        assert!(read_both(prefix).is_err());
    }
    for (idx, _) in XML.char_indices() {
        if idx < XML.trim_end().len() {
            assert!(read_both(&XML[..idx]).is_err());
        }
    }
}

#[test]
fn symbol_table_checks_names_before_linking() {
    let m = lang::parse("class program {void f(){}program(){turnoff();}}", Java).unwrap();
    for n in [255, 256, 257] {
        let mut other = m.clone();
        other.functions[0].name = "f".repeat(n);
        assert_eq!(other.compile().is_ok(), n <= 256);
        let mut other = m.clone();
        other.functions[0].params = (0..n).map(|i| format!("arg{i}")).collect();
        assert_eq!(other.compile().is_ok(), n <= 255);
    }
    for id in [
        "", "1ok", "_a?", "f😃", "turnleft", "bool", "void", "class", "define", "import", "int",
        "program",
    ] {
        let mut other = m.clone();
        other.functions[0].name = id.into();
        assert!(other.compile().is_err(), "{id}");
    }
    for n in [1, 2, 3, 4, 5, 8, 9, 12, 16, 17] {
        let mut other = m.clone();
        other.functions[0].params = (0..n).map(|i| format!("arg{i}")).collect();
        assert!(other.compile().is_ok());
        other.functions[0].params.push("arg0".into());
        assert!(other.compile().is_err());
    }
    assert_eq!(Coord::new(17, 2).to_string(), "(17, 2)");
    let mut a = sample();
    let mut b = sample();
    a.add_wall(Coord::new(1, 1), North).unwrap();
    b.add_wall(Coord::new(1, 1), East).unwrap();
    assert_ne!(a, b);
}

#[test]
fn rejection_of_deep_owned_trees_on_small_thread_stack() {
    std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(|| {
            let mut binary = Cond::FacingEast;
            for _ in 0..20_000 {
                binary = Cond::And(Box::new(binary), Box::new(Cond::FacingNorth));
            }
            assert!(
                ValidatedProgram::new(Program::new(vec![Stmt::if_then(binary, Stmt::turn_off())]))
                    .is_err()
            );
            for depth in [256, 257] {
                let condition = (1..depth).fold(Cond::FacingWest, |c, _| !c);
                let p = Program::new(vec![Stmt::if_then(condition, Stmt::turn_off())]);
                assert_eq!(
                    validate_program(
                        p,
                        ValidatorConfig {
                            max_condition_depth: usize::MAX,
                            ..Default::default()
                        }
                    )
                    .is_ok(),
                    depth == 256
                );
            }
            let mut c = Cond::FacingWest;
            let mut s = Stmt::turn_off();
            let mut e = lang::Expr::Name("frontIsClear".into());
            for _ in 0..20_000 {
                c = !c;
                s = Stmt::repeat(1, s);
                e = lang::Expr::Apply("!".into(), vec![e]);
            }
            assert!(ValidatedProgram::new(Program::new(vec![s])).is_err());
            let p = Program::new(vec![Stmt::if_then(c, Stmt::turn_off())]);
            assert!(matches!(
                validate_program(
                    p,
                    ValidatorConfig {
                        max_condition_depth: usize::MAX,
                        ..Default::default()
                    }
                ),
                Err(ValidationError::ConditionDepthExceeded { max: 256, .. })
            ));
            let mut m = lang::parse("class program{program(){turnoff();}}", Java).unwrap();
            m.main[0].kind = lang::Kind::If(e, vec![], vec![]);
            assert!(m.into_code().is_err());
            let mut m = lang::parse(
                "class program{void f(){turnoff();}program(){turnoff();}}",
                Java,
            )
            .unwrap();
            let mut body = std::mem::take(&mut m.functions[0].body);
            for _ in 0..20_000 {
                body = vec![lang::Statement {
                    line: 1,
                    kind: lang::Kind::Repeat(lang::Expr::Number(1), body),
                }];
            }
            m.functions[0].body = body;
            assert!(lang::CheckedModule::new(m).is_err());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn mdo_wall_records_include_perimeter_and_both_sides() {
    let p = Coord::new(2, 2);
    let mut w = World::new(3, 3, p, East, Infinite).unwrap();
    w.add_wall(p, East).unwrap();
    w.add_wall(p, North).unwrap();
    let bytes = legacy::write_world(&w).unwrap();
    let words: Vec<_> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b))
        .collect();
    assert_eq!(&words[5..15], &[1, 3, 3, 65535, 2, 2, 2, 9, 0, 0]);
    let mut edges = words[15..].as_chunks::<3>().0.to_vec();
    edges.sort();
    assert_eq!(
        edges,
        [
            [1, 1, 12],
            [1, 2, 8],
            [1, 3, 9],
            [2, 1, 4],
            [2, 2, 3],
            [2, 3, 5],
            [3, 1, 6],
            [3, 2, 10],
            [3, 3, 3]
        ]
    );
    assert_eq!(legacy::read_world(&bytes).unwrap(), w);
    let mut raw = bytes[..30].to_vec();
    raw[24] = 1;
    raw.extend([2, 0, 2, 0, 15, 0]);
    let w = legacy::read_world(&raw).unwrap();
    for dir in [North, South, East, West] {
        assert!(w.is_blocked(p, dir));
    }
}
#[test]
fn relational_truth_tables_and_debugger_batches() {
    for (cond, pass) in [
        ("1==2", false),
        ("1==1", true),
        ("1<1", false),
        ("1<2", true),
        ("1<=1", true),
        ("2<=1", false),
    ] {
        let src = format!("class program{{program(){{\nif({cond})\nturnleft();\nturnoff();}}}}");
        let code = lang::compile(&src, Java).unwrap();
        let r = code.run(sample(), Budget::default());
        assert_eq!(r.counters.turns, u64::from(pass));
        let mut d = code.session(sample(), Budget::default(), 20);
        assert!(!d.can_step_backward());
        assert!(!d.paused_at_breakpoint());
        assert_eq!(d.run_steps(0), 0);
        assert_eq!(d.run_steps(1), 1);
        assert!(d.can_step_backward());
        assert!(d.step_backward());
        assert!(!d.can_step_backward());
        d.breakpoints().insert(4);
        let steps = d.run_steps(100);
        assert!(steps > 0 && steps < 100);
        assert!(d.paused_at_breakpoint());
        assert_eq!(d.run_steps(100), 2);
        assert_eq!(d.run_steps(1), 0);
        assert_eq!(d.report(), &r);
    }
    for bad in [
        "void f(){return 1;}",
        "int f(){return;}",
        "void f(){snapshot();}",
    ] {
        assert!(
            lang::compile(
                &format!("class program{{{bad} program(){{turnoff();}}}}"),
                Java
            )
            .is_err()
        );
    }
}

#[test]
fn kec_selects_exact_cells_and_checks_remote_piles_before_running() {
    let mut w = World::new(3, 3, Coord::new(1, 1), North, Finite(0)).unwrap();
    w.set_beepers(Coord::new(3, 3), Finite(8)).unwrap();
    let mut k = vec![0u16; 30];
    k[27] = 1;
    k[28] = 2;
    k.extend([2, 2, 0, 3, 3, 8]);
    let bytes: Vec<u8> = k.iter().flat_map(|n| n.to_le_bytes()).collect();
    let mut rules = legacy::Rules::decode(&w, &bytes).unwrap();
    assert_eq!(
        rules.cells,
        [(Coord::new(2, 2), Finite(0)), (Coord::new(3, 3), Finite(8))]
    );
    let m = legacy::write_world(&w).unwrap();
    let case = legacy::import(&m, Some(&bytes)).unwrap();
    assert!(case.dumps.contains("MUNDO"));
    assert_eq!(case.cells.len(), 2);
    assert!(legacy::import(&m, None).unwrap().dumps.is_empty());
    let code = lang::compile("class program{program(){turnoff();}}", Java).unwrap();
    assert!(rules.matches(&code, w.clone()).unwrap());
    rules.max_cell = Some(7);
    assert!(!rules.matches(&code, w).unwrap());
}

#[test]
fn either_arm_of_if_else_counts_towards_nesting() {
    for first in [true, false] {
        let arm = |flag| {
            if flag {
                Stmt::repeat(1, Stmt::turn_off())
            } else {
                Stmt::turn_off()
            }
        };
        let p = Program::new(vec![Stmt::if_else(
            Cond::FacingNorth,
            arm(first),
            arm(!first),
        )]);
        assert_eq!(
            ValidatedProgram::new(p).unwrap().stats().max_nesting_depth,
            3
        );
    }
}

#[test]
fn every_cut_in_fused_programs_agrees_with_single_steps() {
    for body in [
        "if(frontIsClear())move();",
        "if(frontIsClear() && facingNorth())turnleft();",
        "if(frontIsClear() || facingNorth())turnleft();",
        "if(frontIsClear())turnleft();",
        "if(facingNorth())turnleft();",
        "f(3);",
        "if(1==2)move();else turnleft();",
        "if(1==1)turnleft();",
        "if(g(1,2)==2)turnleft();",
        "if(g(2,1)==2)turnleft();",
        "if(g(1,2)==2 && 2==2)turnleft();",
        "while(1==2)turnleft();",
        "while(frontIsClear())move();",
        "if(frontIsClear())move();else turnleft();",
        "while(frontIsClear()){if(frontIsClear())move();break;}",
        "if(2<=2)turnleft();",
        "if(1<2 && 1==1)turnleft();",
        "if(1<2)turnleft();",
    ] {
        let src = format!(
            "class program{{int g(a,b){{return succ(a);}} void f(n){{if(iszero(n))return;f(pred(n));}} program(){{\n{body}\nturnoff();}}}}"
        );
        let code = lang::compile(&src, Java).unwrap();
        for (dir, width) in [(North, 1), (East, 2), (West, 1)] {
            let w = World::new(width, 1, Coord::new(1, 1), dir, Finite(0)).unwrap();
            for cut in 0..=60 {
                for budget in [
                    Budget {
                        values: cut as usize,
                        ..Default::default()
                    },
                    Budget {
                        operations: cut,
                        ..Default::default()
                    },
                    Budget {
                        instructions: cut,
                        ..Default::default()
                    },
                ] {
                    let fast = code.run(w.clone(), budget);
                    let mut debug = code.session(w.clone(), budget, 64);
                    let mut states = vec![debug.report().clone()];
                    while debug.step_forward() {
                        states.push(debug.report().clone());
                        assert!(states.len() < 64);
                    }
                    assert_eq!(debug.report(), &fast, "{body} {budget:?}");
                    states.pop();
                    for previous in states.into_iter().rev() {
                        assert!(debug.step_backward());
                        assert_eq!(debug.report(), &previous);
                    }
                    if body == "if(frontIsClear())move();" && cut == 60 && width == 2 {
                        assert!(debug.step_forward());
                        assert_eq!(debug.report().world.karel_pos(), Coord::new(1, 1));
                    }
                }
            }
        }
    }
}

#[test]
fn syntax_depth_and_source_size_boundaries() {
    for n in [48, 49] {
        let parens = format!("{}true{}", "(".repeat(n), ")".repeat(n));
        let calls = format!("{}true{}", "f(".repeat(n), ")".repeat(n));
        let chain = format!("{}true", "true && ".repeat(n));
        for condition in [parens, calls, chain] {
            let src = format!("class program{{program(){{if({condition})turnoff();}}}}");
            assert_eq!(lang::parse(&src, Java).is_ok(), n == 48, "{condition}");
        }
        for branch in ["if(true)", "if(true)move();else "] {
            let src = format!(
                "class program{{program(){{{}turnoff();}}}}",
                branch.repeat(n)
            );
            assert_eq!(lang::parse(&src, Java).is_ok(), n == 48);
        }
    }
    let mut src = "class program{program(){turnoff();}}".to_owned();
    src.push_str(&" ".repeat(2_000_000 - src.len()));
    assert!(lang::parse(&src, Java).is_ok());
    src.push(' ');
    assert!(lang::parse(&src, Java).is_err());
    assert!(lang::parse("class program{program(){turnoff()}}", Java).is_err());
}

#[test]
fn call_stack_records_call_site_across_lines() {
    let code = lang::compile(
        "class program{\nvoid f(n){\nturnleft();\n}\nprogram(){\nf(7);\nturnoff();\n}}",
        Java,
    )
    .unwrap();
    let mut d = code.session(sample(), Budget::default(), 10);
    d.breakpoints().insert(3);
    d.resume();
    let frame = d.stack().next().unwrap();
    assert_eq!((frame.name, frame.line), ("f", 6));
    assert_eq!(frame.values, [7]);
    d.reset();
    d.breakpoints().clear();
    d.set_history_byte_limit(0);
    d.step_forward();
    assert!(!d.can_step_backward());
    let mut d = code.session(sample(), Budget::default(), 0);
    d.step_forward();
    assert!(!d.can_step_backward());
}

#[test]
fn token_byte_limit_and_lines_after_block_comments() {
    for n in [255, 256, 257] {
        let src = format!(
            "class program{{void {}(){{}}program(){{turnoff();}}}}",
            "x".repeat(n)
        );
        assert_eq!(lang::parse(&src, Java).is_ok(), n <= 256);
    }
    let m = lang::parse("class program{\nprogram(){/* a\nb\nc */turnoff();}}", Java).unwrap();
    assert_eq!(m.main[0].line, 4);
    assert!(lang::parse("class program{program(){@turnoff();}}", Java).is_err());
}

#[test]
fn structured_input_has_its_own_depth_checks() {
    use lang::{Expr::*, Kind, Statement};
    let template = lang::parse("class program{program(){turnoff();}}", Java).unwrap();
    for side in [false, true] {
        let mut m = template.clone();
        for _ in 0..49 {
            let mut body = std::mem::take(&mut m.main);
            let mut other = vec![];
            if side {
                std::mem::swap(&mut body, &mut other);
            }
            m.main.push(Statement {
                line: 1,
                kind: Kind::If(Name("frontIsClear".into()), body, other),
            });
        }
        assert_eq!(m.compile().unwrap_err().message, "program too complex");
        for op in ["&&", "==", "succ"] {
            let lit = || {
                if op == "succ" {
                    Number(1)
                } else {
                    Name("frontIsClear".into())
                }
            };
            let mut e = lit();
            for _ in 0..49 {
                let args = if op == "succ" {
                    vec![e]
                } else if side {
                    vec![e, lit()]
                } else {
                    vec![lit(), e]
                };
                e = Apply(op.into(), args);
            }
            let mut m = template.clone();
            m.main[0].kind = if op == "succ" {
                Kind::Repeat(e, vec![])
            } else {
                Kind::If(e, vec![], vec![])
            };
            assert_eq!(m.compile().unwrap_err().message, "program too complex");
        }
    }
}

#[test]
fn round_trip_control_flow_and_pascal_aliases() {
    let src = "class program{void karel_id_1(){} void Inicio(){turnleft();} void Move(){Inicio();} program(){iterate(3){if(frontIsClear()){Move();continue;}else{break;}}turnoff();}}";
    let m = lang::CheckedModule::new(lang::parse(src, Java).unwrap()).unwrap();
    let expected = m.code().run(sample(), Budget::default());
    for dialect in [Java, Pascal] {
        let text = m.render(dialect);
        let code = lang::compile(&text, dialect).unwrap();
        let actual = code.run(sample(), Budget::default());
        assert_eq!(actual.world, expected.world);
        assert_eq!(actual.status, expected.status);
        assert_eq!(actual.counters, expected.counters);
    }
}

#[test]
fn xml_output_projects_only_selected_cells() {
    let mut case = xml::input_strict(XML).unwrap();
    case.cells.clear();
    case.cells.insert(Coord::new(2, 1));
    case.dumps.clear();
    let report = lang::compile("class program{program(){turnoff();}}", Java)
        .unwrap()
        .run(case.world.clone(), case.budget);
    assert!(!case.output(&report).unwrap().contains("<mundos>"));
    case.dumps.insert("MUNDO".into());
    let selected = case.output(&report).unwrap();
    assert!(selected.contains("(2) 2 "));
    assert!(!selected.contains("(4) 1 "));
    assert!(!selected.contains("fila=\"2\""));
    case.dumps.insert("UNIVERSO".into());
    let all = case.output(&report).unwrap();
    assert!(all.contains("(4) 1 "));
    assert!(all.contains("fila=\"2\""));
    assert!(
        read_both(
            &XML.replace("x2=\"1\"", "x2=\"6\"")
                .replace("y1=\"1\"", "y1=\"0\"")
        )
        .is_err()
    );
}

#[test]
fn batch_end_at_breakpoint_and_precise_diagnostics() {
    let code = lang::compile("class program{program(){\nturnleft();\nturnoff();}}", Java).unwrap();
    let mut d = code.session(sample(), Budget::default(), 4);
    d.breakpoints().insert(3);
    let count = d.run_steps(10);
    assert!(d.paused_at_breakpoint());
    d.reset();
    assert_eq!(d.run_steps(count), count);
    assert!(d.paused_at_breakpoint());
    let src = "class program{\nprogram(){/* one\ntwo\nthree\nfour */turnoff();}}";
    assert_eq!(lang::parse(src, Java).unwrap().main[0].line, 5);
    let e = lang::parse("class program{program(){@turnoff();}}", Java).unwrap_err();
    assert!(e.message.contains("invalid symbol"));
    let e = lang::parse("class program{program(){turnoff()}}", Java).unwrap_err();
    assert!(e.message.contains(";"));
}

#[test]
fn qualified_names_cannot_shadow_a_verdict_or_a_world_attribute() {
    let case = xml::input(XML).unwrap();
    let r = lang::compile("class program{program(){turnoff();}}", Java)
        .unwrap()
        .run(case.world.clone(), case.budget);
    let out = case.output(&r).unwrap();
    for replacement in [
        r#"xmlns:x="urn:x" resultadoEjecucion="ERROR" x:resultadoEjecucion="#,
        r#"xmlns:x="urn:x" x:resultadoEjecucion="#,
    ] {
        let altered = out.replace("resultadoEjecucion=", replacement);
        assert!(case.matches(&r, &altered).is_err());
    }
    assert!(
        xml::parse_output(&out.replace("<resultados>", r#"<resultados xmlns="urn:test">"#))
            .is_err()
    );
    let altered = XML.replace("ancho=", r#"xmlns:x="urn:x" ancho="1" x:ancho="#);
    assert!(xml::input(&altered).is_err());
    assert!(xml::input_strict(&altered).is_err());
}

#[test]
fn printable_sources_with_unicode_and_heavy_indentation() {
    let src = "class program{void İ(){turnleft();} program(){İ();}}";
    let m = lang::CheckedModule::new(lang::parse(src, Java).unwrap()).unwrap();
    let pas = m.try_render(Pascal).unwrap();
    assert_eq!(
        lang::compile(&pas, Pascal)
            .unwrap()
            .run(sample(), Budget::default())
            .counters
            .turns,
        1
    );
    let src = format!(
        "class program{{program(){{{}{}{} }}}}",
        "if(frontIsClear){".repeat(35),
        "move();".repeat(16_000),
        "}".repeat(35)
    );
    let m = lang::parse(&src, Java).unwrap();
    let text = lang::format_source(&m, Java).unwrap();
    assert!(text.len() <= 2_000_000);
    assert_eq!(
        lang::compile(&text, Java).unwrap().op_count(),
        m.compile().unwrap().op_count()
    );
}

#[test]
fn export_reports_an_error_if_compaction_cannot_fit_the_source() {
    let id = "f".repeat(200);
    let mut module = lang::parse(
        &format!("class program{{ void {id}(){{}} program(){{{id}();}}}}"),
        Java,
    )
    .unwrap();
    module.main.resize(10000, module.main[0].clone());
    let checked = lang::CheckedModule::new(module).unwrap();
    assert!(checked.try_render(Java).is_err());
    assert!(lang::format_source(checked.module(), Pascal).is_err());
}

#[test]
fn exactly_two_million_bytes_keep_indentation_and_are_accepted() {
    let long = "f".repeat(200);
    let short = &long[..199];
    let src = format!(
        "class program{{void {long}(){{}} void {short}(){{}} program(){{{long}();{short}();}}}}"
    );
    let mut m = lang::parse(&src, Java).unwrap();
    let shorter = m.main.pop().unwrap();
    let longer = m.main.pop().unwrap();
    let base = lang::format_source(&m, Java).unwrap().len();
    m.main.push(longer.clone());
    let width = lang::format_source(&m, Java).unwrap().len() - base;
    let count = (2_000_000 - base).div_ceil(width);
    m.main.resize(count, longer);
    let surplus = base + count * width - 2_000_000;
    m.main[..surplus].fill(shorter);
    let text = lang::format_source(&m, Java).unwrap();
    assert_eq!(text.len(), 2_000_000);
    assert!(lang::compile(&text, Java).is_ok());
}

#[test]
fn java_token_limit_applies_when_exporting_large_pascal_programs() {
    let text = format!(
        "iniciar-programa inicia-ejecucion {} termina-ejecucion finalizar-programa",
        "avanza;".repeat(75000)
    );
    let m = lang::CheckedModule::new(lang::parse(&text, Pascal).unwrap()).unwrap();
    assert!(m.render(Java).len() < 2_000_000);
    assert_eq!(m.try_render(Java).unwrap_err().message, "too many tokens");
    assert_eq!(
        lang::format_source(m.module(), Java).unwrap_err().message,
        "too many tokens"
    );
}

#[test]
fn simple_integer_returns_preserve_faults_arguments_and_call_costs() {
    for (expr, call) in [
        ("succ(a)", "g(1,2)"),
        ("pred(b)", "g(0,1)"),
        ("succ(b,3)", "g(5,999999999)"),
        ("pred(a,3)", "g(pred(0,999999999),5)"),
        ("succ(b)", "g(1,g(1,2))"),
        ("pred(b)", "g(0,beepersInBeeperBag)"),
        ("succ(succ(b))", "g(0,3)"),
        ("a", "g(0,3)"),
    ] {
        let src = format!(
            "import rekarel.*; class program{{\nint g(a,b){{\nreturn {expr};\n}}\nprogram(){{\nif({call}==2)turnleft();\nturnoff();}}}}"
        );
        let code = lang::compile(&src, Java).unwrap();
        let w = World::new(1, 1, Coord::new(1, 1), North, Infinite).unwrap();
        for cut in 0..=28 {
            for budget in [
                Budget {
                    operations: cut,
                    ..Default::default()
                },
                Budget {
                    instructions: cut,
                    ..Default::default()
                },
                Budget {
                    arguments: cut as u32,
                    ..Default::default()
                },
                Budget {
                    values: cut as usize,
                    ..Default::default()
                },
                Budget {
                    memory: cut as u32,
                    ..Default::default()
                },
                Budget {
                    depth: cut as u32,
                    ..Default::default()
                },
            ] {
                let mut scalar = code.session(w.clone(), budget, 16);
                while scalar.step_forward() {}
                assert_eq!(
                    code.run(w.clone(), budget),
                    *scalar.report(),
                    "{expr} {call} {budget:?}"
                );
            }
        }
    }
}

#[test]
fn exact_token_count_ignores_trailing_comments_and_space() {
    // Wrapper 9, conditional 7, each method invocation 4.
    let src = format!(
        "class program{{program(){{if(!frontIsClear()){} }}}}",
        "move();".repeat(74996)
    );
    assert!(lang::parse(&src, Java).is_ok());
    assert!(lang::parse(&format!("{src} \n/* after */ // end"), Java).is_ok());
    assert_eq!(
        lang::parse(&format!("{src}x"), Java).unwrap_err().message,
        "too many tokens"
    );
}

#[test]
fn mutual_recursion_and_infinite_arguments_preserve_debugger_values() {
    let src = "import rekarel.*;class program{
        bool even(n){if(iszero(n))return true;return odd(pred(n));}
        bool odd(n){if(iszero(n))return false;return even(pred(n));}
        void f(n){
          turnleft();
        }
        program(){if(even(20))f(beepersInBeeperBag);turnoff();}}";
    let code = lang::compile(src, Java).unwrap();
    let w = World::new(1, 1, Coord::new(1, 1), North, Infinite).unwrap();
    let report = code.run(w.clone(), Budget::default());
    assert_eq!(report.max_depth, 21);
    assert_eq!(report.counters.turns, 1);
    let mut dbg = code.session(w, Budget::default(), 100);
    dbg.breakpoints().insert(5);
    dbg.resume();
    assert_eq!(dbg.stack().next().unwrap().values, [i32::MAX]);
    dbg.resume();
    assert_eq!(dbg.report(), &report);
}

#[test]
fn adjusted_return_still_exposes_the_callee_before_stepping() {
    let c = lang::compile(
        "class program{
        int next(n){
           return succ(n);
        }
        program(){
          if(next(7)==8)turnleft();
          turnoff();
        }}",
        Java,
    )
    .unwrap();
    let mut d = c.session(sample(), Budget::default(), 32);
    d.breakpoints().insert(3);
    d.resume();
    assert!(d.paused_at_breakpoint());
    let frame = d.stack().next().unwrap();
    assert_eq!((frame.name, frame.line), ("next", 6));
    assert_eq!(frame.values, [7]);
    let before = d.report().clone();
    assert!(d.step_forward());
    assert!(d.step_backward());
    assert_eq!(d.report(), &before);
    d.breakpoints().clear();
    d.resume();
    assert_eq!(d.report(), &c.run(sample(), Budget::default()));
}

#[test]
fn nested_pascal_call_may_omit_semicolon_before_end_and_else() {
    let source = "iniciar-programa
        define-nueva-instruccion f como inicio gira-izquierda fin;
        inicia-ejecucion
        si frente-libre entonces f sino gira-izquierda;
        apagate
        termina-ejecucion finalizar-programa";
    let code = lang::compile(source, Pascal).unwrap();
    for direction in [North, East, South, West] {
        let world = World::new(2, 2, Coord::new(1, 1), direction, Finite(0)).unwrap();
        let result = code.run(world, Budget::default());
        assert_eq!(result.status, Status::Finished);
        assert_eq!(result.counters.turns, 1);
    }
    assert!(
        lang::compile(
            "class program{program(){if(frontIsClear())turnleft() else move();}}",
            Java
        )
        .is_err()
    );
}

#[test]
fn procedure_cannot_return_an_action_as_an_expression() {
    let source = "class program{void f(){return turnleft();}program(){f();turnoff();}}";
    let error = lang::compile(source, Java).unwrap_err();
    assert_eq!(error.message, "wrong return type");
}

#[test]
fn debugger_resumes_from_the_erased_history_at_the_correct_position() {
    let source = "class program{int next(n){return succ(n);} program(){
        if(iszero(pred(next(0))) && frontIsClear()){move();}
        iterate(16)turnleft();turnoff();}}";
    let code = lang::compile(source, Java).unwrap();
    let world = World::new(3, 2, Coord::new(1, 1), East, Finite(0)).unwrap();
    let expected = code.run(world.clone(), Budget::default());
    for limit in [0, 1, 32, 128, 192, 256, 400, 512] {
        for partial in 0..28 {
            let mut debugger = code.session(world.clone(), Budget::default(), 20);
            assert!(debugger.run_steps(partial) <= partial);
            debugger.set_history_byte_limit(limit);
            debugger.resume();
            assert_eq!(
                debugger.report(),
                &expected,
                "limit {limit} after {partial} steps"
            );
            let mut rewound = 0;
            while debugger.step_backward() {
                rewound += 1;
                assert!(rewound <= 20);
                assert!(debugger.history_bytes() <= limit);
            }
            debugger.resume();
            assert_eq!(debugger.report(), &expected);
        }
    }
}

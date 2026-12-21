use karel_core::{BeeperCount, Coord, Direction, World, language::*};
const INPUT: &str = include_str!("../../../fixtures/competition/recursion.in");
const EXPECTED: &str = include_str!("../../../fixtures/competition/recursion.out");
const PASCAL: &str = include_str!("../../../fixtures/competition/recursion.pas");
fn world() -> World {
    World::new(
        10,
        10,
        Coord::new(1, 1),
        Direction::East,
        BeeperCount::Finite(0),
    )
    .unwrap()
}
fn java(src: &str) -> Code {
    compile(&format!("class program {{ {src} }}"), Dialect::Java).unwrap()
}
fn run(src: &str) -> Report {
    java(src).run(world(), Budget::default())
}
fn exercise(code: &Code, w: World, b: Budget) {
    let fast = code.run(w.clone(), b);
    let mut session = code.session(w, b, 2000);
    let mut trace = vec![session.report().clone()];
    while session.step_forward() {
        trace.push(session.report().clone());
        assert!(trace.len() < 2000)
    }
    assert_eq!(&fast, session.report());
    trace.pop();
    for prev in trace.iter().rev() {
        assert!(session.step_backward());
        assert_eq!(prev, session.report())
    }
    assert!(!session.step_backward());
    session.resume();
    assert_eq!(session.report(), &fast);
}
#[test]
fn xml_pascal_java_json_round_trip() {
    let c = xml::input(INPUT).unwrap();
    assert_eq!(c, xml::input(&c.to_xml()).unwrap());
    let m = parse(PASCAL, Dialect::Pascal).unwrap();
    let encoded = serde_json::to_string(&m).unwrap();
    let restored: Module = serde_json::from_str(&encoded).unwrap();
    assert_eq!(m, restored);
    for lang in [Dialect::Java, Dialect::Pascal] {
        let text = format_source(&m, lang).unwrap();
        let code = compile(&text, lang).unwrap();
        let r = code.run(c.world.clone(), c.budget);
        assert_eq!(r.status, Status::Finished);
        assert_eq!(r.max_depth, 4);
        assert!(
            c.matches(&r, EXPECTED).unwrap(),
            "{}",
            c.output(&r).unwrap()
        );
        assert!(
            !c.matches(&r, &EXPECTED.replace("mochila=\"3\"", "mochila=\"2\""))
                .unwrap()
        );
        exercise(&code, c.world.clone(), c.budget);
    }
}
#[test]
fn nested_calls_multiple_args_returns_and_loop_cleanup() {
    let src = "int amount(a,b){iterate(2){return succ(a,2);}return b;} bool even(n){if(iszero(n))return iszero(0);else return odd(pred(n));} bool odd(n){if(iszero(n))return iszero(1);else return even(pred(n));} program(){iterate(amount(1,amount(2,3))){ if(even(6)) move(); else turnleft(); }}";
    let r = run(src);
    assert_eq!(r.world.karel_pos().x, 4);
    assert_eq!(r.max_depth, 7);
    exercise(&java(src), world(), Budget::default());
}
#[test]
fn stack_is_iterative_and_failure_is_typed() {
    let c = java("void recurse(){recurse();} program(){recurse();}");
    let r = c.run(world(), Budget::default());
    assert_eq!(r.status, Status::Failed(Fault::Stack));
    assert_eq!(r.max_depth, 64999);
    let b = Budget {
        depth: 20,
        ..Budget::default()
    };
    exercise(&c, world(), b);
    let c = java("void f(a,b){f(a,b);} program(){f(1,2);}");
    for (b, e) in [
        (
            Budget {
                memory: 4,
                ..Budget::default()
            },
            Fault::Memory,
        ),
        (
            Budget {
                arguments: 1,
                ..Budget::default()
            },
            Fault::Arguments,
        ),
        (
            Budget {
                values: 1,
                ..Budget::default()
            },
            Fault::Values,
        ),
        (
            Budget {
                operations: 2,
                ..Budget::default()
            },
            Fault::Operations,
        ),
    ] {
        assert_eq!(c.run(world(), b).status, Status::Failed(e));
        exercise(&c, world(), b)
    }
}
#[test]
fn limits_and_counters() {
    let c = java("program(){iterate(10){iterate(1000)turnleft();}turnoff();}");
    let r = c.run(world(), Budget::default());
    assert_eq!(r.counters.turns, 10000);
    assert_eq!(r.counters.language_instructions, 30031);
    for (b, f) in [
        (
            Budget {
                instructions: 3,
                ..Budget::default()
            },
            Fault::Instructions,
        ),
        (
            Budget {
                turns: 3,
                ..Budget::default()
            },
            Fault::Turns,
        ),
    ] {
        let r = c.run(world(), b);
        assert_eq!(r.status, Status::Failed(f));
        exercise(&c, world(), b)
    }
    let r = java("program(){move();}").run(
        world(),
        Budget {
            instructions: 1,
            ..Budget::default()
        },
    );
    assert_eq!(r.status, Status::Failed(Fault::Instructions));
    assert_eq!(r.world.karel_pos().x, 2);
}
#[test]
fn arithmetic_infinity_and_short_circuit() {
    let r = run("program(){iterate(pred(0))move();if(pred(0)<0 && succ(pred(0))==0)turnleft();}");
    assert_eq!(r.counters.turns, 1);
    assert_eq!(r.counters.moves, 0);
    assert_eq!(
        run("program(){iterate(succ(999999999))move();}").status,
        Status::Failed(Fault::Overflow)
    );
    assert_eq!(
        run("program(){iterate(pred(pred(0,999999999)))move();}").status,
        Status::Failed(Fault::Underflow)
    );
    let c=compile("import rekarel.*; class program{bool fail(){pickbeeper();return false;} program(){if(true || fail())snapshot(); if(false && fail())turnleft(); if(isinfinite(pred(beepersInBeeperBag)) && currentColumn==currentRow)putbeeper();}}",Dialect::Java).unwrap();
    let mut w = world();
    w.set_bag(BeeperCount::Infinite);
    let r = c.run(w.clone(), Budget::default());
    assert_eq!(r.status, Status::Finished);
    assert_eq!(r.captures.len(), 1);
    assert_eq!(r.counters.puts, 1);
    assert_eq!(r.world.karel_bag(), BeeperCount::Infinite);
    exercise(&c, w, Budget::default())
}
#[test]
fn loop_control() {
    let c = java(
        "program(){iterate(3){iterate(4){turnleft(); break;}continue; move();} while(frontIsClear()){move();continue;}turnoff();}",
    );
    let r = c.run(world(), Budget::default());
    assert_eq!(r.counters.turns, 3);
    assert_eq!(r.counters.moves, 0);
    exercise(&c, world(), Budget::default());
}
#[test]
fn debugger_stack_breakpoints_and_bounded_rewind() {
    let c = java(
        "void walk(n){\n if(iszero(n))return;\n move();\n walk(pred(n));\n}\nprogram(){\nwalk(3);\nturnleft();}",
    );
    let mut d = c.session(world(), Budget::default(), 4);
    d.breakpoints().insert(3);
    d.resume();
    assert_eq!(d.line(), Some(3));
    assert_eq!(d.stack().next().unwrap().values, &[3]);
    d.breakpoints().clear();
    d.step_out();
    assert_eq!(d.stack().count(), 0);
    assert_eq!(d.report().counters.moves, 3);
    d.reset();
    d.step_over();
    assert_eq!(d.stack().count(), 0);
    assert_eq!(d.report().counters.moves, 3);
    d.resume();
    let expected = d.report().clone();
    for _ in 0..4 {
        assert!(d.step_backward())
    }
    assert!(!d.step_backward());
    d.resume();
    assert_eq!(d.report(), &expected);
    exercise(
        &java("program(){iterate(80)turnleft();}"),
        world(),
        Budget::default(),
    )
}
#[test]
fn invalid_sources() {
    for bad in [
        "program(){break;}",
        "program(){continue;}",
        "program(){bad();}",
        "program(){move(1);}",
        "program(){if(2)move();}",
        "int g(){move();} program(){}",
        "void f(n,n){}program(){}",
        "void f(n){} program(){f();}",
        "program(){iterate(currentRow)move();}",
        "program(){iterate(succ(2,pred(1)))move();}",
        "program(){return 1;}",
        "program(){iterate(1000000000)move();}",
        "program(){/*",
    ] {
        assert!(
            compile(&format!("class program{{{bad}}}"), Dialect::Java).is_err(),
            "{bad}"
        );
    }
    let deep = format!(
        "class program{{program(){{if({}frontIsClear())move();}}}}",
        "!".repeat(10000)
    );
    assert!(compile(&deep, Dialect::Java).is_err());
    for bad in [
        "".to_string(),
        INPUT.replace("ESTE", "UP"),
        INPUT.replace("xKarel=\"1\"", "xKarel=\"0\""),
        INPUT.replace("UNIVERSO", "XYZ"),
        INPUT.replace("INFINITO", "-2"),
    ] {
        assert!(xml::input(&bad).is_err())
    }
}
#[test]
fn batch_equals_single_steps_at_every_rotation_boundary() {
    use karel_core::{Limits, Program, Stmt, ValidatedProgram, run_fast, run_observed};
    for n in 1..=9 {
        let old = ValidatedProgram::new(Program::new(vec![
            Stmt::repeat(n, Stmt::turn_left()),
            Stmt::mv(),
        ]))
        .unwrap();
        let code = java(&format!(
            "program(){{iterate({n}){{turnleft();turnleft();}}move();}}"
        ));
        for limit in 0..=65 {
            for b in [
                Limits {
                    max_stack_depth: limit as usize,
                    ..Limits::default()
                },
                Limits {
                    max_internal_ops: limit,
                    ..Limits::default()
                },
                Limits {
                    max_turns: limit,
                    ..Limits::default()
                },
                Limits {
                    max_language_instructions: limit,
                    ..Limits::default()
                },
                Limits {
                    max_pedagogical_steps: limit,
                    ..Limits::default()
                },
            ] {
                assert_eq!(
                    run_fast(&old, world(), &b),
                    run_observed(&old, world(), &b, |_| {})
                );
            }
            for b in [
                Budget {
                    instructions: limit,
                    ..Budget::default()
                },
                Budget {
                    operations: limit,
                    ..Budget::default()
                },
                Budget {
                    turns: limit,
                    ..Budget::default()
                },
            ] {
                let mut d = code.session(world(), b, 0);
                d.resume();
                assert_eq!(&code.run(world(), b), d.report(), "n={n} {b:?}");
            }
        }
    }
}

#[test]
fn stale_xml_entries_are_clipped_only_in_compatibility_mode() {
    let src = INPUT.replace("UNIVERSO", "MUNDO").replace(
        "</mundo>",
        r#"
    <posicionDump x="100" y="10"/><posicionDump x="1" y="0"/>
    <posicionDump x="1" y="2"/><posicionDump x="1" y="2"/></mundo>"#,
    );
    assert!(xml::input_strict(&src).is_err());
    let extra = INPUT.replace(
        "</mundo>",
        r#"<monton x="2" y="0" zumbadores="1"/></mundo>"#,
    );
    assert!(xml::input_strict(&extra).is_err());
    assert_eq!(xml::input(&extra), xml::input(INPUT));
    let c = xml::input(&src).unwrap();
    assert_eq!(c.cells.len(), 1);
    let result = compile(PASCAL, Dialect::Pascal)
        .unwrap()
        .run(c.world.clone(), c.budget);
    assert!(c.matches(&result, EXPECTED).unwrap());
    assert!(xml::input_strict(&INPUT.replace("monton x=\"1\"", "monton x=\"0\"")).is_err());
}
#[test]
fn pascal_output_preserves_distinct_java_identifiers() {
    let m=parse("class program {void regresa(x,y){iterate(y)turnleft();} void Name(){move();} void name(){turnleft();} program(){ Name(); regresa(0,2);name(); }}",Dialect::Java).unwrap();
    let source = format_source(&m, Dialect::Pascal).unwrap();
    let code = compile(&source, Dialect::Pascal).unwrap();
    let a = m.compile().unwrap().run(world(), Budget::default());
    let b = code.run(world(), Budget::default());
    assert_eq!(a.world, b.world);
    assert_eq!(a.counters, b.counters);
}
#[test]
fn reversible_generated_worlds_and_early_exits() {
    let c = java(
        "void clear(n){while(nextToABeeper())pickbeeper();if(iszero(n)||frontIsBlocked())return;move();clear(pred(n));}program(){clear(9);iterate(2)turnleft();while(anyBeepersInBeeperBag())putbeeper();}",
    );
    for seed in 0..64 {
        let mut w = world();
        let end = seed % 9 + 1;
        w.add_wall(Coord::new(end, 1), Direction::East).unwrap();
        let mut count = 0;
        for x in 1..=10 {
            let n = (seed * x + 3 * x + seed / 3) % 5;
            if x <= end {
                count += n
            }
            w.set_beepers(Coord::new(x, 1), BeeperCount::Finite(n))
                .unwrap();
        }
        let r = c.run(w.clone(), Budget::default());
        assert_eq!(r.status, Status::Finished);
        assert_eq!(r.world.karel_pos().x, end);
        assert_eq!(r.world.beepers_at_karel(), BeeperCount::Finite(count));
        exercise(&c, w.clone(), Budget::default());
        let mut debug = c.session(w, Budget::default(), 128);
        debug.resume();
        for _ in 0..18 {
            debug.step_backward();
        }
        debug.resume();
        assert_eq!(debug.report(), &r);
    }
}

#[test]
fn pascal_underscore_names_and_mixed_case_wall_endpoints() {
    let source = PASCAL.replacen("barre", "_Foo", 1).replace("barre", "_foo");
    let m = parse(&source, Dialect::Pascal).unwrap();
    let rendered = format_source(&m, Dialect::Pascal).unwrap();
    assert!(rendered.contains("_foo"));
    assert!(!rendered.contains("karel_id_"));
    let case = xml::input(&INPUT.replace("x2=", "X2=").replace("y2=", "Y2=")).unwrap();
    assert_eq!(case, xml::input(INPUT).unwrap());
    let report = m.compile().unwrap().run(case.world.clone(), case.budget);
    assert!(case.matches(&report, EXPECTED).unwrap());
}

#[test]
fn step_over_finishes_call_comparison_and_branch() {
    for (value, line) in [(2, 4), (1, 5)] {
        let c = java(&format!(
            "int f(a,b){{return b;}}\nprogram(){{\nif(f(1,2)=={value})\nturnleft();\nelse move();\nturnoff();}}"
        ));
        let mut d = c.session(world(), Budget::default(), 50);
        d.step_over();
        assert_eq!(d.line(), Some(line));
        assert_eq!(d.stack().count(), 0);
        assert_eq!(d.report().counters.moves + d.report().counters.turns, 0);
        d.resume();
        assert_eq!(d.report(), &c.run(world(), Budget::default()));
    }
}

#[test]
fn oversized_coordinates_fail_on_read_without_casting_to_negative() {
    for name in ["currentColumn", "currentRow"] {
        let c = compile(
            &format!(
                "import rekarel.*; class program{{program(){{iterate(succ({name}))turnleft();}}}}"
            ),
            Dialect::Java,
        )
        .unwrap();
        let w = World::new_with_bounds(
            u32::MAX,
            u32::MAX,
            Coord::new(u32::MAX, u32::MAX),
            Direction::West,
            BeeperCount::Finite(0),
            karel_core::WorldBounds {
                max_width: u32::MAX,
                max_height: u32::MAX,
            },
        )
        .unwrap();
        assert_eq!(
            c.run(w.clone(), Budget::default()).status,
            Status::Failed(Fault::Overflow)
        );
        exercise(&c, w, Budget::default());
    }
}

#[test]
fn bounded_resume_matches_manual_steps_even_when_interrupted() {
    let code = java("program(){iterate(12){\nturnleft();\nturnleft();\n}turnoff();}");
    for cap in [0, 1, 2, 3, 7, 32, 100] {
        for limit in 0..100 {
            for b in [
                Budget {
                    operations: limit,
                    ..Budget::default()
                },
                Budget {
                    instructions: limit,
                    ..Budget::default()
                },
                Budget {
                    turns: limit,
                    ..Budget::default()
                },
            ] {
                let mut d = code.session(world(), b, cap);
                let mut manual = code.session(world(), b, cap);
                d.resume();
                while manual.step_forward() {}
                loop {
                    assert_eq!(d.report(), manual.report(), "cap={cap} budget={b:?}");
                    assert_eq!(d.line(), manual.line());
                    let more = manual.step_backward();
                    assert_eq!(d.step_backward(), more);
                    if !more {
                        break;
                    }
                }
            }
        }
    }
}

#[test]
fn reverse_deep_calls_and_cell_changes_across_evictions() {
    let code = java(
        "void f(n){if(iszero(n))return;putbeeper();f(pred(n));pickbeeper();} program(){f(150);turnoff();}",
    );
    let mut w = world();
    w.set_bag(BeeperCount::Infinite);
    for x in 1..=10 {
        for y in 1..=10 {
            w.set_beepers(Coord::new(x, y), BeeperCount::Finite(1))
                .unwrap();
        }
    }
    exercise(&code, w.clone(), Budget::default());
    let mut d = code.session(w.clone(), Budget::default(), 175);
    d.resume();
    for _ in 0..175 {
        assert!(d.step_backward());
    }
    assert!(!d.step_backward());
    assert!(d.stack().count() > 0);
    d.resume();
    assert_eq!(d.report(), &code.run(w, Budget::default()));
}

#[test]
fn resume_after_a_visible_halt_marker_charges_it_once() {
    let c = java("program(){turnoff();}");
    for operations in [1, 2, 3] {
        let b = Budget {
            operations,
            ..Budget::default()
        };
        for history in [0, 4] {
            let mut d = c.session(world(), b, history);
            assert!(d.step_forward());
            assert_eq!(d.report().status, Status::Running);
            assert_eq!(d.report().counters.internal_ops, 1);
            d.resume();
            assert_eq!(d.report(), &c.run(world(), b));
            if history != 0 {
                assert!(d.step_backward());
                d.resume();
                assert_eq!(d.report(), &c.run(world(), b));
            }
        }
    }
}

#[test]
fn indexed_symbols_and_parameters_match_small_program_semantics() {
    let helpers = (0..17)
        .map(|i| format!("void func{i}(){{turnleft();}}"))
        .collect::<String>();
    let params = (0..17)
        .map(|i| format!("p{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let args = (0..17).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    let c = java(&format!(
        "{helpers} int last({params}){{return p16;}} program(){{if(last({args})==16)func16();}}"
    ));
    let b = Budget {
        arguments: 17,
        ..Budget::default()
    };
    let r = c.run(world(), b);
    assert_eq!(r.status, Status::Finished);
    assert_eq!(r.counters.turns, 1);
    exercise(&c, world(), b);
}

#[test]
fn xml_escaping_control_whitespace_and_entities_round_trip() {
    let mut c = xml::input(INPUT).unwrap();
    c.world_name = "mundo & \"<>\t\n\r ñ".into();
    c.program_name = "prog\t'1' & <ok>".into();
    let rendered = c.to_xml();
    assert_eq!(xml::input(&rendered).unwrap(), c);
    assert_eq!(xml::input_strict(&rendered).unwrap(), c);

    // Lowercase mundodeejecucion must still validate world_name parity.
    assert!(
        xml::input(&INPUT.replace(
            r#"mundoDeEjecucion="pasillo""#,
            r#"mundodeejecucion="otro""#
        ))
        .is_err()
    );
    // Reject DTD and oversized input (> 16 MiB).
    assert!(xml::input(&format!("<!DOCTYPE ejecucion>{INPUT}")).is_err());
    let huge = " ".repeat(16 * 1024 * 1024 + 1);
    assert!(xml::input(&huge).is_err());
}

#[test]
fn xml_output_large_worlds_version_mask_and_comment_split_text() {
    let mut w = World::new(
        10,
        10,
        Coord::new(1, 1),
        Direction::East,
        BeeperCount::Infinite,
    )
    .unwrap();
    let mut cells = std::collections::BTreeSet::new();
    // > 32 entries exercises the heap buffer path in Case::output.
    for y in 1..=6 {
        for x in 1..=7 {
            cells.insert(Coord::new(x, y));
            if (x + y) % 2 == 0 {
                w.set_beepers(Coord::new(x, y), BeeperCount::Finite(70_000))
                    .unwrap();
            }
        }
    }
    // Add a row with only zero-beeper selected cells; it must not emit <linea>.
    cells.insert(Coord::new(1, 9));
    cells.insert(Coord::new(2, 9));
    // Add an infinite pile to verify 65535 encoding.
    w.set_beepers(Coord::new(1, 8), BeeperCount::Infinite)
        .unwrap();
    cells.insert(Coord::new(1, 8));

    let code = compile(
        "import rekarel.*; class program{program(){snapshot();turnoff();}}",
        Dialect::Java,
    )
    .unwrap();
    let report = code.run(w.clone(), Budget::default());

    for (version, expected_finite) in [("1.0", 70_000 & 65535), ("1.1", 70_000)] {
        for mode in ["UNIVERSO", "MUNDO"] {
            let mut dumps = std::collections::BTreeSet::new();
            dumps.insert(mode.into());
            dumps.insert("POSICION".into());
            dumps.insert("MOCHILA".into());
            let case = xml::Case {
                world: w.clone(),
                budget: Budget::default(),
                world_name: "w".into(),
                program_name: "p".into(),
                version: version.into(),
                dumps,
                cells: cells.clone(),
            };
            let out = case.output(&report).unwrap();
            assert!(out.contains(&format!("{expected_finite} ")));
            assert!(out.contains(r#"<linea fila="8" compresionDeCeros="true">(1) 65535 </linea>"#));
            assert!(!out.contains(r#"fila="9""#));
            assert!(out.contains(r#"<snapshots><snapshot id="0">"#));
            assert!(case.matches(&report, &out).unwrap());
        }
    }

    // parse_output must combine text chunks split by XML comments and sort equal-attr siblings.
    let a = r#"<resultados><mundos><mundo nombre="w"><linea fila="1" compresionDeCeros="true">(1) <!-- mid --> 3 1<!-- join -->2 </linea></mundo></mundos><programas><programa nombre="p" resultadoEjecucion="FIN PROGRAMA"><nota>b</nota><nota>a</nota></programa></programas></resultados>"#;
    let b = r#"<resultados><mundos><mundo nombre="w"><linea fila="1" compresionDeCeros="true">(1) 3 12</linea></mundo></mundos><programas><programa nombre="p" resultadoEjecucion="FIN PROGRAMA"><nota>a</nota><nota>b</nota></programa></programas></resultados>"#;
    assert_eq!(xml::parse_output(a).unwrap(), xml::parse_output(b).unwrap());
}

#[test]
fn java_return_allows_pascal_terminator_names() {
    let src = "int rango(inicio, fin) { return fin; } void vacia() { return; } program() { vacia(); iterate(rango(1, 3)) move(); turnoff(); }";
    let c = java(src);
    let r = c.run(world(), Budget::default());
    assert_eq!(r.status, Status::Finished);
    assert_eq!(r.world.karel_pos().x, 4);
    assert_eq!(r.counters.moves, 3);
    exercise(&c, world(), Budget::default());

    // Pascal void returns terminated by fin / sino / termina-ejecucion without ';' keep working.
    let pas = "iniciar-programa
        define-nueva-instruccion f como inicio
            si frente-libre entonces regresa sino avanza;
            regresa
        fin;
        inicia-ejecucion
            f;
            regresa
        termina-ejecucion
    finalizar-programa";
    let pc = compile(pas, Dialect::Pascal).unwrap();
    let pr = pc.run(world(), Budget::default());
    assert_eq!(pr.status, Status::Finished);
    assert_eq!(pr.counters.moves, 0);
    exercise(&pc, world(), Budget::default());
}

#[test]
fn pascal_to_java_parenthesizes_zero_arg_functions_without_touching_params_or_globals() {
    let pas = "usa rekarel.globales;
    iniciar-programa
        define-condicion ok como inicio
            regresa frente-libre;
        fin;
        define-calculo paso como inicio
            regresa 2;
        fin;
        define-calculo eco(paso) como inicio
            regresa paso;
        fin;
        define-nueva-instruccion avanzar como inicio
            avanza;
        fin;
        inicia-ejecucion
            si ok entonces inicio
                repetir paso veces avanzar;
                repetir eco(1) veces gira-izquierda;
                repetir fila-actual veces gira-izquierda;
            fin;
            apagate;
        termina-ejecucion
    finalizar-programa";
    let m = parse(pas, Dialect::Pascal).unwrap();
    let rendered_java = format_source(&m, Dialect::Java).unwrap();
    assert!(rendered_java.contains("if (ok())"), "{rendered_java}");
    assert!(
        rendered_java.contains("iterate (paso())"),
        "{rendered_java}"
    );
    assert!(
        rendered_java.contains("eco(karel_arg_0)"),
        "{rendered_java}"
    );
    assert!(
        rendered_java.contains("return karel_arg_0;"),
        "{rendered_java}"
    );
    assert!(!rendered_java.contains("return paso()"), "{rendered_java}");
    assert!(
        rendered_java.contains("iterate (currentRow)"),
        "{rendered_java}"
    );
    assert!(!rendered_java.contains("currentRow()"), "{rendered_java}");
    assert!(rendered_java.contains("avanzar();"), "{rendered_java}");
    assert!(!rendered_java.contains("avanzar()()"), "{rendered_java}");

    let c_pas = m.compile().unwrap();
    let c_java = compile(&rendered_java, Dialect::Java).unwrap();
    let r_pas = c_pas.run(world(), Budget::default());
    let r_java = c_java.run(world(), Budget::default());
    assert_eq!(r_pas.status, Status::Finished);
    assert_eq!(r_pas.world.karel_pos().x, 3);
    assert_eq!(r_pas.counters.moves, 2);
    assert_eq!(r_pas.counters.turns, 2);
    assert_eq!(r_pas.world, r_java.world);
    assert_eq!(r_pas.status, r_java.status);
    assert_eq!(r_pas.counters, r_java.counters);
    assert_eq!(r_pas.max_depth, r_java.max_depth);
    assert_eq!(r_pas.max_memory, r_java.max_memory);
    assert_eq!(r_pas.captures, r_java.captures);
    exercise(&c_java, world(), Budget::default());
}

#[test]
fn debugger_replace_world_op_count_and_early_return_rewind() {
    let src = "int early() {\n iterate(5) {\n  return 42;\n }\n return 0;\n}\nprogram() {\n if (1 == early()) move();\n else turnleft();\n move();\n turnoff();\n}";
    let c = java(src);
    assert!(c.op_count() > 0);
    assert!(c.line(0).is_some());
    assert_eq!(c.line(c.op_count()), None);
    exercise(&c, world(), Budget::default());

    let mut d = c.session(world(), Budget::default(), 32);
    d.breakpoints().insert(10);
    d.resume();
    assert_eq!(d.line(), Some(10));
    assert!(d.step_backward());

    let mut other = world();
    other.set_karel(Coord::new(2, 2), Direction::East).unwrap();
    other
        .set_beepers(Coord::new(2, 2), BeeperCount::Finite(4))
        .unwrap();
    d.replace_world(other.clone());
    assert!(!d.step_backward());
    assert_eq!(d.report().world, other);
    assert_eq!(d.report().counters.moves, 0);
    // Breakpoints survive replace_world.
    d.resume();
    assert_eq!(d.line(), Some(10));
    d.breakpoints().clear();
    d.resume();
    assert_eq!(d.report(), &c.run(other, Budget::default()));
}

#[test]
fn breakpoints_pause_before_first_statement_and_not_inside_returns() {
    let c = java("void f(){\nturnleft();\nreturn;\n}\nprogram(){\nf();\nturnoff();\n}");
    let mut d = c.session(world(), Budget::default(), 16);
    d.breakpoints().extend([3, 6, 7]);
    for _ in 0..2 {
        d.reset();
        d.resume();
        assert_eq!(d.line(), Some(6));
        assert_eq!(d.report().counters.internal_ops, 0);
        assert!(!d.step_backward());
        d.resume();
        assert_eq!(d.line(), Some(3));
        assert_eq!(d.report().counters.turns, 1);
        d.resume();
        assert_eq!(d.line(), Some(7));
        d.resume();
        assert_eq!(d.report(), &c.run(world(), Budget::default()));
    }
}
#[test]
fn breakpoints_revisit_loop_body_and_survive_rewind() {
    let c = java("program(){iterate(3){\nturnleft();\n}turnoff();}");
    let mut d = c.session(world(), Budget::default(), 16);
    d.breakpoints().insert(2);
    for turns in 0..3 {
        d.resume();
        assert_eq!(d.line(), Some(2));
        assert_eq!(d.report().counters.turns, turns);
    }
    d.resume();
    assert_eq!(d.report(), &c.run(world(), Budget::default()));
    assert!(d.step_backward());
    d.resume();
    assert_eq!(d.report(), &c.run(world(), Budget::default()));
}

#[test]
fn formatting_braces_does_not_double_nesting_depth() {
    let src = format!(
        "class program{{program(){{{}move();}}}}",
        "if(frontIsClear())".repeat(40)
    );
    let m = parse(&src, Dialect::Java).unwrap();
    for dialect in [Dialect::Java, Dialect::Pascal] {
        let text = format_source(&m, dialect).unwrap();
        let r = compile(&text, dialect)
            .unwrap()
            .run(world(), Budget::default());
        assert_eq!(r.counters.moves, 1);
    }
    let deep = format!(
        "class program{{program(){{{}move();{}}}}}",
        "{".repeat(80),
        "}".repeat(80)
    );
    assert!(parse(&deep, Dialect::Java).is_err());
}
#[test]
fn prototypes_are_checked_by_name_type_and_arity() {
    let src = "iniciar-programa
        define-prototipo-calculo pasos(n);
        define-prototipo-instruccion andar;
        define-nueva-instruccion andar como inicio repetir pasos(2) veces avanza; fin;
        define-calculo pasos(n) como inicio regresa n; fin;
        inicia-ejecucion andar; termina-ejecucion finalizar-programa";
    assert_eq!(
        compile(src, Dialect::Pascal)
            .unwrap()
            .run(world(), Budget::default())
            .counters
            .moves,
        2
    );
    for bad in ["calculo pasos", "condicion pasos(n)"] {
        let src = src.replace("prototipo-calculo pasos(n)", &format!("prototipo-{bad}"));
        assert_eq!(parse(&src, Dialect::Pascal).unwrap_err().line, 2);
    }

    let unused = src.replace(
        "define-prototipo-calculo pasos(n);",
        "define-prototipo-calculo distancia(n);\n        define-prototipo-instrucción resuelve(n);",
    );
    assert_eq!(
        compile(&unused, Dialect::Pascal)
            .unwrap()
            .run(world(), Budget::default())
            .counters
            .moves,
        2
    );
    let undefined = unused.replace("inicia-ejecucion andar;", "inicia-ejecucion resuelve(1);");
    assert!(parse(&undefined, Dialect::Pascal).is_ok());
    let error = compile(&undefined, Dialect::Pascal).unwrap_err();
    assert!(error.message.contains("resuelve"));

    let duplicate = unused.replace(
        "define-prototipo-instrucción resuelve(n);",
        "define-prototipo-instruccion andar;",
    );
    assert_eq!(
        parse(&duplicate, Dialect::Pascal).unwrap_err().message,
        "duplicate prototype"
    );
}

#[test]
fn java_legacy_empty_parentheses_return_preserves_typed_returns() {
    let bare = java(
        "void f(){move(); return; turnleft();}
        bool g(n){return (n) == 2;}
        program(){if(g(2)) f(); turnoff();}",
    );
    let legacy = java(
        "void f(){move(); return(/* empty */); turnleft();}
        bool g(n){return (n) == 2;}
        program(){if(g(2)) f(); turnoff();}",
    );
    let report = legacy.run(world(), Budget::default());
    assert_eq!(report, bare.run(world(), Budget::default()));
    assert_eq!(report.counters.moves, 1);
    assert_eq!(report.counters.turns, 0);
    for source in [
        "int f() { return(); }",
        "void f() { return() == 2; }",
        "void f() { return() turnoff(); }",
    ] {
        let source = format!("class program{{ {source} program(){{turnoff();}} }}");
        assert!(compile(&source, Dialect::Java).is_err(), "{source}");
    }
}

#[test]
fn translated_calls_stay_distinct_from_parameters_and_generated_names() {
    let src = "class program { int n(){return 3;} int karel_arg_0(){return 1;} int f(n){if(iszero(n))return n();else return n;} program(){iterate(f(0))move();iterate(f(2))turnleft();}}";
    let m = parse(src, Dialect::Java).unwrap();
    for dialect in [Dialect::Pascal, Dialect::Java] {
        let out = format_source(&m, dialect).unwrap();
        assert!(out.contains("f(karel_arg_1)"), "{out}");
        let r = compile(&out, dialect)
            .unwrap()
            .run(world(), Budget::default());
        assert_eq!(r.counters.moves, 3, "{out}");
        assert_eq!(r.counters.turns, 2, "{out}");
    }
}
#[test]
fn translation_of_nested_negations_and_global_values_round_trips() {
    let src = format!(
        "import rekarel.globals; class program {{program(){{if({}true())iterate(currentColumn())turnleft();}}}}",
        "!".repeat(40)
    );
    let m = parse(&src, Dialect::Java).unwrap();
    for dialect in [Dialect::Pascal, Dialect::Java] {
        let out = format_source(&m, dialect).unwrap();
        assert!(!out.contains("true()") && !out.contains("currentColumn()"));
        let r = compile(&out, dialect)
            .unwrap()
            .run(world(), Budget::default());
        assert_eq!(r.counters.turns, 1);
    }
}

#[test]
fn limited_rotation_prefix_preserves_fault_line_and_every_retained_state() {
    let c = java(
        "program(){\nmove();\niterate(999999999){\nturnleft();\nturnleft();\nturnleft();\n}\nturnoff();}",
    );
    for n in 35..56 {
        for budget in [
            Budget {
                instructions: n,
                ..Budget::default()
            },
            Budget {
                operations: n,
                ..Budget::default()
            },
            Budget {
                turns: n,
                ..Budget::default()
            },
            Budget {
                turns: n,
                operations: 2 * n + 18,
                instructions: n + 10,
                ..Budget::default()
            },
        ] {
            let mut manual = c.session(world(), budget, 7);
            while manual.step_forward() {}
            let mut resumed = c.session(world(), budget, 7);
            resumed.resume();
            assert_eq!(manual.report(), &c.run(world(), budget));
            assert!(matches!(manual.report().status, Status::Failed(_)));
            for _ in 0..7 {
                assert_eq!(resumed.report(), manual.report());
                assert_eq!(resumed.line(), manual.line());
                assert!(resumed.step_backward() && manual.step_backward());
            }
            assert_eq!(resumed.report(), manual.report());
            assert!(!resumed.step_backward());
            resumed.resume();
            assert_eq!(resumed.report(), &c.run(world(), budget));
        }
    }
}

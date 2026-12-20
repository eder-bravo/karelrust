use super::*;
use crate::Counters;

#[test]
fn numeric_fast_paths_match_standard_conversions() {
    for word in [
        "",
        "-1",
        "+1",
        "123",
        "000000008",
        "999999999",
        "4294967295",
        "4294967296",
        "10000000000",
        "100000000000000000",
        "999999999999999999",
        "9999999999999999999",
        "18446744073709551615",
        "18446744073709551616",
        "1 0",
        " 15",
        "15.",
        "0x19",
        ":",
        "/",
        "12a",
        "1\n",
    ] {
        assert_eq!(
            parse_u32(word.as_bytes()),
            word.parse::<u32>().ok(),
            "{word}"
        );
        assert_eq!(
            parse_u64(word.as_bytes()),
            word.parse::<u64>().ok(),
            "{word}"
        );
    }
    for value in [0, 1, 9, 10, 11, 100, u32::MAX as u64, u64::MAX] {
        let mut text = String::from("x");
        push_u64(&mut text, value);
        assert_eq!(text, format!("x{value}"));
        let mut text = String::from("x");
        push_u32(&mut text, value as u32);
        assert_eq!(text, format!("x{}", value as u32));
    }
}

#[test]
fn every_dump_combination_emits_only_requested_fields() {
    let names = [
        "MUNDO",
        "UNIVERSO",
        "POSICION",
        "ORIENTACION",
        "MOCHILA",
        "AVANZA",
        "GIRA_IZQUIERDA",
        "COGE_ZUMBADOR",
        "DEJA_ZUMBADOR",
        "INSTRUCCIONES",
    ];
    let f = Capture {
        position: Coord::new(3, 7),
        direction: Direction::West,
        bag: BeeperCount::Infinite,
        counters: Counters {
            moves: 1,
            turns: 2,
            picks: 3,
            puts: 4,
            ..Default::default()
        },
    };
    for mask in 0..1024 {
        let mut expected = BTreeSet::new();
        let mut bits = 0;
        for (i, n) in names.iter().enumerate() {
            if mask & (1 << i) != 0 {
                expected.insert(n.to_string());
                let bit = dump_bit(n.as_bytes()).unwrap();
                assert_eq!(bit, dump_bit(n.to_lowercase().as_bytes()).unwrap());
                bits |= bit;
            }
        }
        assert_eq!(dumps_from_mask(bits), expected);
        let flags = dump_flags(&expected);
        assert_eq!(flags, bits & !DUMP_INSTRUCCIONES);
        let mut text = String::new();
        Case::fields(flags, &mut text, &f);
        for (field, i) in [
            (" x=\"3\"", 2),
            (" y=\"7\"", 2),
            (" direccion=\"OESTE\"", 3),
            (" mochila=\"INFINITO\"", 4),
            (" avanza=\"1\"", 5),
            (" gira_izquierda=\"2\"", 6),
            (" coge_zumbador=\"3\"", 7),
            (" deja_zumbador=\"4\"", 8),
        ] {
            assert_eq!(
                text.contains(field),
                mask & (1 << i) != 0,
                "{mask} {field} {text}"
            );
        }
        assert_eq!(text.contains("<karel"), mask & 28 != 0);
        assert_eq!(text.contains("<instrucciones"), mask & 480 != 0);
    }
}

#[test]
fn compression_respects_gaps_zeros_and_version() {
    use BeeperCount::Finite;
    for (all, v10, expected) in [
        (true, false, "(1) 1 2 (5) 3 (7) 65537 "),
        (false, false, "(1) 1 2 3 (7) 65537 "),
        (true, true, "(1) 1 2 (5) 3 (7) 1 "),
    ] {
        let mut rows = [
            (2, 2, Finite(2)),
            (2, 1, Finite(1)),
            (2, 7, Finite(65537)),
            (2, 6, Finite(0)),
            (2, 5, Finite(3)),
            (3, 1, Finite(0)),
            (1, 1, Finite(9)),
        ];
        let mut s = String::new();
        write_beeper_lines(&mut s, &mut rows, all, v10);
        assert_eq!(
            s,
            format!(
                "<linea fila=\"2\" compresionDeCeros=\"true\">{expected}</linea><linea fila=\"1\" compresionDeCeros=\"true\">(1) 9 </linea>"
            )
        );
    }
}

#[test]
fn token_boundaries_and_fallbacks() {
    let mut scanner = Scanner::new(" \t\nfoo9>");
    assert!(scanner.skip_ws());
    assert!(!scanner.skip_ws());
    assert_eq!(scanner.read_name().ok().unwrap(), b"foo9");
    for invalid in ["1", ":tag", "tag:name", "tagñ", ""] {
        assert!(Scanner::new(invalid).read_name().is_err());
        assert!(
            Scanner::new(&format!("<{invalid}>"))
                .next_child_tag()
                .is_err()
        );
    }
    let mut s = Scanner::new(" <tag9>");
    assert!(matches!(s.next_child_tag(), Ok(NextTag::Open(b"tag9"))));
    assert_eq!((s.nodes, s.pos), (3, 6));
    let mut s = Scanner::new("</r  >tail");
    s.expect_close_tag(b"</r>").ok().unwrap();
    assert_eq!(s.pos, 6);
    for invalid in ["</r", "</r a>", "</R >", "</x>"] {
        assert!(Scanner::new(invalid).expect_close_tag(b"</r>").is_err());
    }
    for invalid in [
        "a='x'>",
        " 1='a'>",
        " a:b='x'>",
        " añ='x'>",
        " a=1>",
        " a=\"x",
        " a='",
        " a='x' a='y'>",
    ] {
        assert!(
            Scanner::new(invalid).parse_attrs(|_, _| Some(0)).is_err(),
            "{invalid}"
        );
    }
    let xml=include_str!("../../../../fixtures/competition/recursion.in")
        .replace("<programas>",r#"<programas tipoEjecucion="CONTINUA" intruccionesCambioContexto="1" milisegundosParaPasoAutomatico="2">"#);
    assert_eq!(
        read_fast(&xml, true).ok().unwrap(),
        read_dom(&xml, true).ok().unwrap()
    );
}

#[test]
fn exact_document_size_and_dtd_policy() {
    let mut xml = format!("<root/>{}", " ".repeat(MAX_XML_BYTES - 7));
    assert!(doc(&xml).is_ok());
    xml.push(' ');
    assert_eq!(doc(&xml).err().as_deref(), Some("XML too large"));
    assert!(doc("<!DOCTYPE root [<!ENTITY val 'a'>]><root>&val;</root>").is_err());
}

#[test]
fn output_preserves_word_boundaries_and_limits_depth() {
    assert_eq!(normalize_ws(" a   b\nc \t d "), "a b c d");
    for count in [8, 9] {
        let data = format!(
            "<resultados><programas><programa resultadoEjecucion='OK'/></programas>{}{}</resultados>",
            "<a>".repeat(count),
            "</a>".repeat(count)
        );
        assert_eq!(parse_output(&data).is_ok(), count == 8);
    }
    let mut data = String::new();
    push_escaped(&mut data, "a>b");
    assert_eq!(data, "a&gt;b");
}

#[test]
fn exact_input_size_preserves_the_world_and_expected_budget() {
    let input = include_str!("../../../../fixtures/competition/recursion.in");
    let expected = input_strict(input).unwrap();
    let mut expanded = String::with_capacity(MAX_XML_BYTES + 1);
    expanded.push_str(input);
    expanded.extend(std::iter::repeat_n(' ', MAX_XML_BYTES - input.len()));
    assert_eq!(input_strict(&expanded).unwrap(), expected);
    expanded.push(' ');
    assert_eq!(input_strict(&expanded).unwrap_err(), "XML too large");
}

#[test]
fn canonical_competition_input_stays_on_the_fast_reader() {
    let source = include_str!("../../../../fixtures/competition/recursion.in")
        .replace("<programas>", r#"<programas tipoEjecucion="CONTINUA" intruccionesCambioContexto="1" milisegundosParaPasoAutomatico="2" autor="prueba" revision="1">"#)
        .replace(r#"<programa nombre="p1""#, r#"<programa nombre="entrega" ruta="{$2$}" autor="prueba" revision="1""#);
    let expected = read_dom(&source, true).unwrap();
    let actual = read_fast(&source, true)
        .ok()
        .expect("canonical XML must avoid the DOM fallback");
    assert_eq!(actual, expected);
    assert_eq!(actual.program_name, "entrega");
    assert_eq!(actual.budget.instructions, 10_000_000);
    assert_eq!(actual.budget.depth, 65_000);
    assert_eq!(actual.budget.memory, 65_000);
    assert_eq!(actual.budget.arguments, 5);
}

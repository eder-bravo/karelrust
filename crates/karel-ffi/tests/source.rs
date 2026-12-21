use karel_ffi::{KarelCode, SourceFormat};
const SRC: &str = include_str!("../../../fixtures/competition/recursion.pas");
const INPUT: &str = include_str!("../../../fixtures/competition/recursion.in");
#[test]
fn compiled_handle_roundtrip() {
    let program = KarelCode::new(SRC.into(), SourceFormat::Pascal).unwrap();
    let output = program.run_xml(INPUT.into()).unwrap();
    for format in [
        SourceFormat::Java,
        SourceFormat::ModuleJson,
        SourceFormat::Pascal,
    ] {
        let other = KarelCode::new(program.render(format).unwrap(), format).unwrap();
        assert_eq!(output, other.run_xml(INPUT.into()).unwrap());
    }
    let d = program.debug_xml(INPUT.into(), 100).unwrap();
    d.set_breakpoints(vec![5]).unwrap();
    d.resume().unwrap();
    assert_eq!(d.next_line().unwrap(), Some(5));
    assert!(d.stack_json(1).unwrap().contains("barre"));
    let before = d.report_json().unwrap();
    assert!(d.step_forward().unwrap());
    assert!(d.step_backward().unwrap());
    assert_eq!(d.report_json().unwrap(), before);
    d.set_breakpoints(vec![]).unwrap();
    d.resume().unwrap();
    assert!(d.report_json().unwrap().contains("Finished"));
}

#[test]
fn classic_edit_save_translate_debug_and_grade() {
    use karel_ffi::*;
    let expected = include_str!("../../../fixtures/competition/recursion.out");
    let file = open_world_xml(INPUT.into()).unwrap();
    let mut edited = file.clone();
    edited.world.width = 66_015;
    edited.world.height = 1000;
    edited.world.beepers.push(FfiCellBeepers {
        coord: FfiCoord { x: 66_015, y: 1000 },
        count: FfiBeeperCount::Infinite,
    });
    edited.world.walls.push(FfiWallEdge {
        coord: FfiCoord { x: 66_014, y: 1000 },
        side: FfiWallSide::East,
    });
    edited.cells.push(FfiCoord { x: 66_015, y: 1000 });
    let text = save_world_xml(edited.clone()).unwrap();
    let reopened = open_world_xml(text.clone()).unwrap();
    assert_eq!(reopened.world, edited.world);
    assert_eq!(reopened.cells, edited.cells);
    let original = KarelCode::new(SRC.into(), SourceFormat::Pascal).unwrap();
    let java = KarelCode::new(
        original.render(SourceFormat::Java).unwrap(),
        SourceFormat::Java,
    )
    .unwrap();
    assert!(java.matches_xml(INPUT.into(), expected.into()).unwrap());
    assert!(!java.matches_xml(text, expected.into()).unwrap());
    let d = java
        .debug_world(reopened.world.clone(), Some(reopened.budget_json), 32)
        .unwrap();
    let start = d.report_json().unwrap();
    assert_eq!(d.run_steps(0).unwrap(), 0);
    assert_eq!(d.report_json().unwrap(), start);
    assert_eq!(d.run_steps(3).unwrap(), 3);
    assert!(d.can_step_backward().unwrap());
    let before = d.report_json().unwrap();
    let mut invalid = edited.world.clone();
    invalid.width = 0;
    assert!(d.replace_world(invalid).is_err());
    assert_eq!(d.report_json().unwrap(), before);
    d.replace_world(file.world.clone()).unwrap();
    assert!(!d.can_step_backward().unwrap());
    while d.run_steps(3).unwrap() != 0 {}
    assert_eq!(
        d.report_json().unwrap(),
        java.run_world(file.world, None).unwrap()
    );
    d.reset().unwrap();
    assert!(!d.can_step_backward().unwrap());
}

#[test]
fn classic_pause_matches_breakpoint_and_preserves_history() {
    let code = KarelCode::new(SRC.into(), SourceFormat::Pascal).unwrap();
    let d = code.debug_xml(INPUT.into(), 2).unwrap();
    d.set_breakpoints(vec![5]).unwrap();
    for _ in 0..100 {
        assert_eq!(d.run_steps(1).unwrap(), 1);
        if d.paused_at_breakpoint().unwrap() {
            break;
        }
    }
    assert!(d.paused_at_breakpoint().unwrap());
    assert_eq!(d.next_line().unwrap(), Some(5));
    assert!(d.stack_json(1).unwrap().contains("barre"));
    let before = d.report_json().unwrap();
    assert_eq!(d.run_steps(1).unwrap(), 1);
    assert!(d.step_backward().unwrap());
    assert_eq!(d.report_json().unwrap(), before);
    d.set_breakpoints(vec![]).unwrap();
    d.resume().unwrap();
    assert!(d.step_backward().unwrap());
    assert!(d.step_backward().unwrap());
    assert!(!d.step_backward().unwrap());
}

#[test]
fn classic_rejects_invalid_document_instead_of_losing_settings() {
    use karel_ffi::*;
    let file = open_world_xml(INPUT.into()).unwrap();
    let mut invalid = file.clone();
    invalid.cells.push(FfiCoord { x: 0, y: 1 });
    assert!(save_world_xml(invalid).is_err());
    let mut invalid = file.clone();
    invalid.budget_json = r#"{"operations":99}"#.into();
    assert!(save_world_xml(invalid).is_err());
    let mut invalid = file.clone();
    invalid.world.karel_bag = FfiBeeperCount::Finite {
        count: 1_000_000_000,
    };
    assert!(save_world_xml(invalid).is_err());
    let mut invalid = file;
    invalid.world.width = karel_core::language::xml::WORLD_BOUNDS.max_width + 1;
    assert!(save_world_xml(invalid).is_err());
}

#[test]
fn old_world_import_and_truncation() {
    use karel_ffi::*;
    let bytes = |v: &[u16]| v.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<_>>();
    let mut m = b"KAREL OMI.".to_vec();
    m.extend(bytes(&[
        1, 4, 3, 65535, 2, 1, 2, 2, 1, 1, 1, 1, 12, 2, 1, 3, 4, 3, 65535,
    ]));
    let mut k = [0u16; 33];
    k[0] = 1;
    k[1] = 111;
    k[3] = 1;
    k[4] = 6;
    k[21] = 1;
    k[22] = 2;
    k[23] = 1;
    k[24] = 1;
    k[27] = 1;
    k[28] = 1;
    k[30] = 4;
    k[31] = 3;
    let kec = bytes(&k);
    let file = import_world_mdo(m.clone(), Some(kec.clone())).unwrap();
    assert_eq!(file.world.walls.len(), 2);
    assert_eq!(file.world.karel_dir, FfiDirection::East);
    assert_eq!(file.world.karel_bag, FfiBeeperCount::Infinite);
    assert_eq!(file.world.beepers[0].count, FfiBeeperCount::Infinite);
    assert_eq!(file.cells, [FfiCoord { x: 4, y: 3 }]);
    assert_eq!(file.dumps, ["MUNDO", "ORIENTACION", "POSICION"]);
    let b: serde_json::Value = serde_json::from_str(&file.budget_json).unwrap();
    assert_eq!(b["instructions"], 111);
    assert_eq!(b["moves"], 6);
    let saved = save_world_xml(file.clone()).unwrap();
    assert_eq!(open_world_xml(saved).unwrap().world, file.world);
    for end in 0..m.len() {
        assert!(import_world_mdo(m[..end].to_vec(), None).is_err());
    }
    for end in 0..kec.len() {
        assert!(import_world_mdo(m.clone(), Some(kec[..end].to_vec())).is_err());
    }
    k[15] = 1;
    assert!(import_world_mdo(m.clone(), Some(bytes(&k))).is_err());
    assert!(import_world_mdo(m, None).is_ok());
}

#[test]
fn binary_document_roundtrip_and_grading() {
    use karel_ffi::{open_legacy, save_legacy};
    let (m, k) = include_bytes!("../../../fuzz/seeds/xml/classic.mdo-kec").split_at(48);
    let doc = open_legacy(m.to_vec(), Some(k.to_vec())).unwrap();
    let pair = save_legacy(doc.clone()).unwrap();
    let mut reopened = open_legacy(pair.mdo, Some(pair.kec)).unwrap();
    assert_eq!(doc.world, reopened.world);
    assert_eq!(doc.rules_json, reopened.rules_json);
    let code = KarelCode::new(
        "class program {program(){turnoff();}}".into(),
        SourceFormat::Java,
    )
    .unwrap();
    assert!(!code.matches_legacy(reopened.clone()).unwrap());
    reopened.rules_json = r#"{"position":{"x":2,"y":1}}"#.into();
    assert!(code.matches_legacy(reopened.clone()).unwrap());
    reopened.rules_json = r#"{"moves_typo":5}"#.into();
    assert!(save_legacy(reopened).is_err());
}

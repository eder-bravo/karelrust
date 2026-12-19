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

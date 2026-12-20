//! Exercise independent code/debugger lifetimes. Suitable for leaks --atExit.
use karel_ffi::{KarelCode, SourceFormat, open_world_xml, save_world_xml};
const SRC: &str = include_str!("../../../fixtures/competition/recursion.pas");
const INPUT: &str = include_str!("../../../fixtures/competition/recursion.in");
const EXPECTED: &str = include_str!("../../../fixtures/competition/recursion.out");

fn main() {
    let cycles = std::env::args()
        .nth(1)
        .map(|s| s.parse::<usize>().unwrap())
        .unwrap_or(10000);
    for _ in 0..cycles {
        let file = open_world_xml(INPUT.into()).unwrap();
        let text = save_world_xml(file).unwrap();
        let code = KarelCode::new(SRC.into(), SourceFormat::Pascal).unwrap();
        assert!(code.matches_xml(text.clone(), EXPECTED.into()).unwrap());
        let debug = code.debug_xml(text, 16).unwrap();
        debug.set_history_byte_limit(512).unwrap();
        debug.set_breakpoints(vec![5]).unwrap();
        debug.run_steps(256).unwrap();
        assert!(debug.paused_at_breakpoint().unwrap());
        debug.set_breakpoints(vec![]).unwrap();
        debug.resume().unwrap();
        assert!(debug.history_bytes().unwrap() <= 512);
        assert!(debug.step_backward().unwrap());
        debug.reset().unwrap();
        debug.resume().unwrap();
        assert!(debug.report_json().unwrap().contains("Finished"));
        let weak = std::sync::Arc::downgrade(&debug);
        drop(debug);
        assert!(weak.upgrade().is_none());
    }
    println!("{cycles} cycles completed");
}

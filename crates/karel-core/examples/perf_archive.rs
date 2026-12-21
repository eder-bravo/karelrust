//! stdin: one source<TAB>world.in pair per line. Files stay outside the repo.
//! stdout: complete deterministic reports for diffing. stderr: execution times.
use karel_core::language::{Dialect, compile, xml};
use std::{
    fs::read_to_string,
    io::{self, BufRead},
    time::Instant,
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut total = 0;
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (source, input) = line.split_once('\t').ok_or("expected source and XML")?;
        let dialect = if source.ends_with(".kj") || source.ends_with(".java") {
            Dialect::Java
        } else {
            Dialect::Pascal
        };
        let code = compile(&read_to_string(source)?, dialect)?;
        let case = xml::input_strict(&read_to_string(input)?)?;
        let expected = code.run(case.world.clone(), case.budget);
        let mut stepped = code.session(case.world.clone(), case.budget, 0);
        while stepped.step_forward() {}
        assert_eq!(&expected, stepped.report(), "{input}");
        let mut times = [0; 11];
        for time in &mut times {
            let w = case.world.clone();
            let start = Instant::now();
            let report = code.run(w, case.budget);
            *time = start.elapsed().as_nanos();
            assert_eq!(report, expected);
        }
        times.sort_unstable();
        total += times[5];
        eprintln!("{}\t{input}", times[5]);
        println!("{}", serde_json::to_string(&expected)?);
    }
    eprintln!("{total}\ttotal_ns");
    Ok(())
}

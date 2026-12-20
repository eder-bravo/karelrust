//! Batch adapter for scripts/differential.cjs. Each JSON line is independent.
#[path = "../tests/support/oracle.rs"]
mod oracle;
use karel_core::language::{CheckedModule, Dialect, compile, parse, xml};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead};

#[derive(Deserialize)]
struct Case {
    source: String,
    input: String,
    expected: String,
    ic: u64,
}

fn compare(test: Case) -> Result<Value, Box<dyn std::error::Error>> {
    let case = xml::input_strict(&test.input)?;
    let checked = CheckedModule::new(parse(&test.source, Dialect::Java)?)?;
    let pascal = checked.render(Dialect::Pascal);
    let mut r = checked.code().run(case.world.clone(), case.budget);
    oracle::check(checked.module(), case.world.clone(), case.budget, &r)?;
    // The generator only emits snapshot() as a statement. Removing it
    // must not change the world, instruction budget, or control flow.
    if test.source.contains("snapshot();") {
        let without = test.source.replace("snapshot();", "{}");
        let plain = compile(&without, Dialect::Java)?.run(case.world.clone(), case.budget);
        let mut observed = r.clone();
        observed.captures.clear();
        observed.counters.internal_ops = plain.counters.internal_ops;
        observed.counters.pedagogical_steps = plain.counters.pedagogical_steps;
        if observed != plain {
            return Err("Rust snapshot changed execution".into());
        }
    }
    let mut debug = checked.code().session(case.world.clone(), case.budget, 16);
    while debug.step_forward() {}
    if debug.report() != &r {
        return Err("fast/debug mismatch".into());
    }
    for _ in 0..16 {
        if !debug.step_backward() {
            break;
        }
    }
    debug.resume();
    if debug.report() != &r {
        return Err("rewind/resume mismatch".into());
    }
    let mut translated = compile(&pascal, Dialect::Pascal)?.run(case.world.clone(), case.budget);
    translated.line = 0;
    r.line = 0;
    if translated != r {
        return Ok(
            json!({"error":"Rust Java/Pascal mismatch","pascal":pascal,"javaReport":r,"pascalReport":translated}),
        );
    }
    if !case.matches(&r, &test.expected)? || r.counters.language_instructions != test.ic {
        return Ok(
            json!({"error":"ReKarel/Rust mismatch","pascal":pascal,"actual":case.output(&r)?,"report":r}),
        );
    }
    Ok(json!({"pascal":pascal,"status":r.status}))
}
fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("input stream");
        let result = serde_json::from_str(&line)
            .map_err(|e| e.to_string())
            .and_then(|case| compare(case).map_err(|e| e.to_string()));
        println!("{}", result.unwrap_or_else(|e| json!({"error":e})));
    }
}

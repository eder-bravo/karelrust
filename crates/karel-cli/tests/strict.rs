use std::{fs, process::Command};
#[test]
fn judge_rejects_out_of_bounds_piles_before_grading() {
    let path = std::env::temp_dir().join(format!("karel-invalid-{}.in", std::process::id()));
    let input =
        include_str!("../../../fixtures/competition/recursion.in").replace("x=\"2\"", "x=\"12\"");
    fs::write(&path, input).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_karel-cli"))
        .arg("judge")
        .arg(&path)
        .args([
            "--rules",
            "../../fixtures/competition/recursion.rules.json",
            "../../fixtures/competition/recursion.pas",
        ])
        .output()
        .unwrap();
    fs::remove_file(path).unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("outside world"));
    assert!(result.stdout.is_empty());
}

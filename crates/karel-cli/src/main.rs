//! Command-line runner for Karel (`karel-cli`).
//!
//! Subcommands:
//! - `karel-cli judge` — evaluate one or more programs with rules on the same world.
//! - `karel-cli demo faro` — deterministic report of `Ruta del faro` base map,
//!   real Karel trajectory, defect locations, and exhaustive pass counts.
//! - `karel-cli verify faro [--json]` — exhaustive `3^9 = 19,683`-map check
//!   verifying every map's outcome and exact first defect cell.
//! - `karel-cli demo corredor` — runs all 8 acceptance oracle cases from
//!   `docs/04-motor.md`.

#![forbid(unsafe_code)]

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use karel_core::{Limits, StopReason};
use karel_lessons::{
    FARO_BASE_BEEPERS, FARO_GOAL_DIR, FARO_GOAL_POS, FARO_HEIGHT, FARO_START_DIR, FARO_START_POS,
    FARO_WIDTH, MissionOutcome, run_corredor_acceptance_suite, run_faro_extra_unconditional_pick,
    verify_faro_exhaustive,
};

#[derive(Debug, Parser)]
#[command(
    name = "karel-cli",
    about = "Deterministic console runner and verifier for Karel lessons"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Compile Pascal, Java or a versioned structured module and evaluate an OMI world.
    Run {
        source: std::path::PathBuf,
        input: std::path::PathBuf,
        #[arg(long)]
        expected: Option<std::path::PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Run successive programs on the same world and evaluate each stage's rules.
    Judge {
        input: std::path::PathBuf,
        #[arg(long)]
        rules: std::path::PathBuf,
        #[arg(required = true)]
        sources: Vec<std::path::PathBuf>,
    },
    /// Write the checked program as Karel Pascal, Java or structured JSON.
    Format {
        source: std::path::PathBuf,
        #[arg(value_enum)]
        dialect: OutputDialect,
    },
    /// Run deterministic lesson demos.
    Demo {
        #[command(subcommand)]
        mission: DemoMission,
    },
    /// Exhaustively verify mission properties against independent oracles.
    Verify {
        #[command(subcommand)]
        mission: VerifyMission,
    },
}

#[derive(Debug, Subcommand)]
enum DemoMission {
    /// Run Ruta del faro base map and report trajectory, defects, and pass counts.
    Faro,
    /// Run all 8 El corredor acceptance oracle cases.
    Corredor,
}

#[derive(Debug, Subcommand)]
enum VerifyMission {
    /// Exhaustively verify all 3^9 = 19,683 Ruta del faro maps.
    Faro {
        /// Output machine-readable JSON instead of human-readable text.
        #[arg(long)]
        json: bool,
    },
}

fn format_outcome(outcome: &MissionOutcome) -> String {
    match outcome {
        MissionOutcome::GoalMet => "GoalMet".to_owned(),
        MissionOutcome::UnmetGoal { reasons } => format!("UnmetGoal({} mismatch)", reasons.len()),
        MissionOutcome::RuntimeError(err) => {
            format!("RuntimeError({:?} at {})", err.kind, err.position)
        }
        MissionOutcome::BudgetExceeded(err) => {
            format!("BudgetExceeded({:?} {}/{})", err.kind, err.used, err.limit)
        }
    }
}

fn cmd_demo_faro() -> ExitCode {
    let limits = Limits::default();
    let summary = match verify_faro_exhaustive(&limits) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("Error: {err}");
            return ExitCode::FAILURE;
        }
    };

    let base_total: u32 = FARO_BASE_BEEPERS.iter().sum();
    println!("=== Ruta del faro (demo reproducible) ===");
    println!(
        "Mundo: {FARO_WIDTH}x{FARO_HEIGHT} | inicio: {FARO_START_POS} {FARO_START_DIR:?} | faro: {FARO_GOAL_POS} {FARO_GOAL_DIR:?} | mochila: 0 | paredes internas: 0"
    );
    println!("Fichas base en recorrido: {FARO_BASE_BEEPERS:?} (total: {base_total})");

    // Trajectory comes from real Karel execution (`while_pick_all`).
    if let Some(ref_prog) = summary
        .programs
        .iter()
        .find(|p| p.base_report.evaluation.is_goal_met())
        .or_else(|| summary.programs.first())
    {
        println!("\nTrayectoria generada por instrucciones reales de Karel:");
        for v in &ref_prog.base_report.trajectory {
            println!(
                "  #{}: {} | orientacion_salida={:?} | fichas_inicio={} | restantes={}",
                v.visit_number, v.coord, v.heading_after, v.initial_beepers, v.remaining_beepers
            );
        }
    }

    println!("\nResultados de los 3 programas canónicos (mapa base + barrido exhaustivo 3^9):");
    for prog in &summary.programs {
        let r = &prog.base_report;
        let bag = r.evaluation.final_bag.as_finite().unwrap_or(0);
        let rem = r.evaluation.remaining_ground_beepers.unwrap_or(0);
        let defect_str = match &r.first_defect {
            Some(d) => format!(
                "casilla {} (visita #{}, quedan {})",
                d.cell, d.visit_number, d.remaining
            ),
            None => "Ninguno".to_owned(),
        };
        println!(
            "- {} [{}]\n    estado={:?} | resultado={} | pose_final={} {:?}\n    mochila={bag} | suelo_restante={rem} | defecto={defect_str}\n    mapas_que_pasan={}/{} (esperado: {}, discrepancias={})",
            prog.label,
            prog.program_id,
            r.evaluation.stop_reason,
            format_outcome(&r.evaluation.outcome),
            r.evaluation.final_position,
            r.evaluation.final_direction,
            prog.passing_maps,
            prog.total_maps,
            prog.expected_passing_maps,
            prog.mismatch_count
        );
    }

    match run_faro_extra_unconditional_pick(FARO_BASE_BEEPERS, &limits) {
        Ok(extra) => {
            let bag = extra.evaluation.final_bag.as_finite().unwrap_or(0);
            let rem = extra.evaluation.remaining_ground_beepers.unwrap_or(0);
            println!(
                "\nPrograma extra del prototipo (demo/movil.html r=2):\n- {} [{}]\n    estado={:?} | mochila={bag} | suelo_restante={rem}",
                extra.label, extra.program_id, extra.evaluation.stop_reason
            );
            if !matches!(extra.evaluation.stop_reason, StopReason::RuntimeError(_)) {
                eprintln!("Expected RuntimeError for unconditional_pick extra demo");
                return ExitCode::FAILURE;
            }
        }
        Err(err) => {
            eprintln!("Error running unconditional_pick: {err}");
            return ExitCode::FAILURE;
        }
    }

    if summary.all_passed() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn cmd_verify_faro(json: bool) -> ExitCode {
    let limits = Limits::default();
    let summary = match verify_faro_exhaustive(&limits) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("Error: {err}");
            return ExitCode::FAILURE;
        }
    };

    if json {
        match serde_json::to_string_pretty(&summary) {
            Ok(out) => println!("{out}"),
            Err(err) => {
                eprintln!("JSON serialization error: {err}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        println!(
            "=== Verificación exhaustiva: Ruta del faro ({} mapas por programa) ===",
            summary.total_maps_per_program
        );
        for prog in &summary.programs {
            let status = if prog.passed() { "PASS" } else { "FAIL" };
            let defect_str = match &prog.base_report.first_defect {
                Some(d) => format!("{} (visita #{})", d.cell, d.visit_number),
                None => "Ninguno".to_owned(),
            };
            println!(
                "[{status}] {:<22} | pasan={:>5}/{:<5} (esperado {:>5}) | discrepancias={} | defecto_base={defect_str}",
                prog.program_id.id(),
                prog.passing_maps,
                prog.total_maps,
                prog.expected_passing_maps,
                prog.mismatch_count
            );
            for m in &prog.sample_mismatches {
                println!(
                    "       mismatch mapa #{} {:?}: {}",
                    m.map_index, m.beepers, m.reason
                );
            }
        }
        println!(
            "Resultado global: {}",
            if summary.all_passed() { "PASS" } else { "FAIL" }
        );
    }

    if summary.all_passed() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn cmd_demo_corredor() -> ExitCode {
    let results = match run_corredor_acceptance_suite() {
        Ok(r) => r,
        Err(err) => {
            eprintln!("Error: {err}");
            return ExitCode::FAILURE;
        }
    };

    println!("=== El corredor (8 oráculos de aceptación · docs/04-motor.md) ===");
    let mut all_ok = true;
    for case in &results {
        let tag = if case.passed { "PASS" } else { "FAIL" };
        all_ok &= case.passed;
        println!(
            "[{tag}] #{}: {} ({}) — {}",
            case.oracle_index, case.title, case.id, case.summary
        );
        for sub in &case.subcases {
            println!("       - {sub}");
        }
    }
    println!(
        "Resultado global: {}/{} {}",
        results.iter().filter(|r| r.passed).count(),
        results.len(),
        if all_ok { "PASS" } else { "FAIL" }
    );

    if all_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[derive(Debug, Clone, clap::ValueEnum)]
enum OutputDialect {
    Pascal,
    Java,
    Json,
}
use karel_core::language::{
    self, Dialect, Module,
    judge::{Judgment, Rule, Stage, judge_owned},
    xml,
};
use std::{
    fs::File,
    path::{Path, PathBuf},
};

fn read_case(path: &Path) -> Result<xml::Case, String> {
    xml::input_from_reader(File::open(path).map_err(|e| e.to_string())?)
}

fn source(path: &Path) -> Result<Module, String> {
    let s = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let extension = path.extension().and_then(|v| v.to_str()).unwrap_or("");
    if extension == "json" {
        return Module::from_json(&s);
    }
    let dialect = if matches!(extension, "java" | "kj")
        || s.trim_start().starts_with("class ")
        || s.trim_start().starts_with("import ")
    {
        Dialect::Java
    } else {
        Dialect::Pascal
    };
    language::parse(&s, dialect).map_err(|e| e.to_string())
}
fn format_file(file: &Path, to: OutputDialect) -> Result<String, String> {
    let module = source(file)?;
    if matches!(to, OutputDialect::Json) {
        module.compile().map_err(|e| e.to_string())?;
        return serde_json::to_string_pretty(&module).map_err(|e| e.to_string());
    }
    language::format_source(
        &module,
        if matches!(to, OutputDialect::Java) {
            Dialect::Java
        } else {
            Dialect::Pascal
        },
    )
    .map_err(|e| e.to_string())
}
fn run_file(
    file: &Path,
    input: &Path,
    expected: Option<&Path>,
    json: bool,
) -> Result<String, String> {
    let code = source(file)?.into_code().map_err(|e| e.to_string())?;
    let case = read_case(input)?;
    let report = code.run(case.world.clone(), case.budget);
    if let Some(path) = expected
        && !case.matches(
            &report,
            &std::fs::read_to_string(path).map_err(|e| e.to_string())?,
        )?
    {
        return Err(format!("Output mismatch: {}", case.output(&report)?));
    }
    if json {
        serde_json::to_string(&report).map_err(|e| e.to_string())
    } else {
        case.output(&report)
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct JudgeSpec {
    version: u32,
    stages: Vec<Vec<Rule>>,
}

fn judge_files(input: &Path, rules: &Path, sources: &[PathBuf]) -> Result<Judgment, String> {
    let spec: JudgeSpec = serde_json::from_slice(&std::fs::read(rules).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    if spec.version != 1 {
        return Err(format!("unsupported rule format version {}", spec.version));
    }
    if spec.stages.len() != sources.len() {
        return Err(format!(
            "expected {} program files for the rule stages, got {}",
            spec.stages.len(),
            sources.len()
        ));
    }
    let case = xml::input_strict_from_reader(File::open(input).map_err(|e| e.to_string())?)?;
    let programs = sources
        .iter()
        .map(|path| source(path)?.into_code().map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let stages = programs
        .iter()
        .zip(&spec.stages)
        .map(|(code, rules)| Stage {
            code,
            budget: case.budget,
            rules,
        })
        .collect::<Vec<_>>();
    judge_owned(case.world, &stages).map_err(|e| e.to_string())
}

fn write_judgment(judgment: Result<Judgment, String>) -> ExitCode {
    match judgment.and_then(|value| {
        let out = serde_json::to_string(&value).map_err(|e| e.to_string())?;
        Ok((out, value.passed))
    }) {
        Ok((out, passed)) => {
            println!("{out}");
            if passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn write_result(r: Result<String, String>) -> ExitCode {
    match r {
        Ok(s) => {
            println!("{s}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::Run {
            source,
            input,
            expected,
            json,
        } => write_result(run_file(&source, &input, expected.as_deref(), json)),
        Commands::Judge {
            input,
            rules,
            sources,
        } => write_judgment(judge_files(&input, &rules, &sources)),
        Commands::Format { source, dialect } => write_result(format_file(&source, dialect)),
        Commands::Demo { mission } => match mission {
            DemoMission::Faro => cmd_demo_faro(),
            DemoMission::Corredor => cmd_demo_corredor(),
        },
        Commands::Verify { mission } => match mission {
            VerifyMission::Faro { json } => cmd_verify_faro(json),
        },
    }
}

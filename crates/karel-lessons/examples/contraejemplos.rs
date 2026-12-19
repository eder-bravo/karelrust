//! Busca el mapa no vacío con menos fichas que refuta cada regla del faro clásico.
//! cargo run --release -p karel-lessons --example contraejemplos
use karel_core::{Limits, run_fast};
use karel_lessons::{
    FARO_EXHAUSTIVE_TOTAL, FARO_EXPECTED_PATH, FaroProgramId, build_faro_program,
    decode_ternary_map, evaluate_faro_goal, faro_world,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let limits = Limits::classroom_v1();
    for rule in FaroProgramId::all() {
        let program = build_faro_program(rule)?;
        let mut smallest = None;
        let mut failures = 0;
        // El índice cero es el mapa vacío, que Refuta excluye.
        for index in 1..FARO_EXHAUSTIVE_TOTAL {
            let cells = decode_ternary_map(index);
            let total = cells.iter().sum();
            let result = run_fast(&program, faro_world(cells)?, &limits);
            let evaluation = evaluate_faro_goal(&result, total);
            if evaluation.is_goal_met() {
                continue;
            }
            if !evaluation.is_unmet_goal() {
                return Err(
                    format!("Prueba inconclusa en {cells:?}, {:?}", result.stop_reason).into(),
                );
            }
            failures += 1;
            if smallest.as_ref().is_none_or(|(min, _, _)| total < *min) {
                smallest = Some((total, cells, result.world));
            }
        }

        println!(
            "{} · {failures} fallos en {} mapas",
            rule.label(),
            FARO_EXHAUSTIVE_TOTAL - 1
        );
        if let Some((total, cells, world)) = smallest {
            for (cell, count) in FARO_EXPECTED_PATH.into_iter().zip(cells) {
                if count > 0 {
                    println!(
                        "  ({}, {}) — al inicio {count}, al final {}",
                        cell.x,
                        cell.y,
                        world
                            .beepers_at(cell)?
                            .as_finite()
                            .ok_or("Cantidad infinita")?
                    );
                }
            }
            println!(
                "  Recogió {} de {total}",
                world.karel_bag().as_finite().ok_or("Mochila infinita")?
            );
        }
    }
    Ok(())
}

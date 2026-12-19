//! Reusable `Ruta del faro` mission matching `Plan-Karel-Rust.md` §2 and
//! `fixtures/motor/faro_base.json`.
//!
//! Unlike the HTML prototype (`demo/movil.html`), which indexes a hardcoded
//! array of positions, every Karel program here navigates the `4×3` world with
//! real `move`, `turn_left`, sensor checks (`if`/`while next_to_beeper`),
//! `pick_beeper`, and `turn_off` instructions executed by `karel_core`.
//!
//! Trajectories and defect locations are derived strictly from the executed
//! Karel events, never from hardcoded array indexing.

use std::fmt;

use karel_core::{
    ActionKind, BeeperCount, Cond, Coord, CoreError, Direction, Limits, NodeId, Program, RunResult,
    Session, StepEvent, Stmt, StopReason, ValidatedProgram, ValidatorConfig, VmStatus, World,
    run_observed, validate_program,
};
use serde::{Deserialize, Serialize};

use crate::outcome::{GoalMismatch, MissionEvaluation};

/// Width of the `Ruta del faro` world.
pub const FARO_WIDTH: u32 = 4;
/// Height of the `Ruta del faro` world.
pub const FARO_HEIGHT: u32 = 3;
/// Starting coordinate `(1, 1)`.
pub const FARO_START_POS: Coord = Coord::new(1, 1);
/// Starting heading (`East`).
pub const FARO_START_DIR: Direction = Direction::East;
/// Lighthouse target coordinate `(1, 3)`.
pub const FARO_GOAL_POS: Coord = Coord::new(1, 3);
/// Expected heading at the lighthouse (`West`).
pub const FARO_GOAL_DIR: Direction = Direction::West;
/// Number of cells along the perimeter route.
pub const FARO_PATH_LEN: usize = 9;
/// Base map beepers in visit order `[0, 1, 0, 2, 0, 1, 0, 0, 1]`.
pub const FARO_BASE_BEEPERS: [u32; FARO_PATH_LEN] = [0, 1, 0, 2, 0, 1, 0, 0, 1];
/// Total number of maps in the `{0, 1, 2}^9` exhaustive domain.
pub const FARO_EXHAUSTIVE_TOTAL: u64 = 19_683;

/// Expected oracle coordinates along the `Ruta del faro` perimeter.
///
/// Used ONLY to verify that real Karel execution visits the right cells in the
/// right order and to construct initial test worlds — never to drive traversal.
pub const FARO_EXPECTED_PATH: [Coord; FARO_PATH_LEN] = [
    Coord::new(1, 1),
    Coord::new(2, 1),
    Coord::new(3, 1),
    Coord::new(4, 1),
    Coord::new(4, 2),
    Coord::new(4, 3),
    Coord::new(3, 3),
    Coord::new(2, 3),
    Coord::new(1, 3),
];

/// The three canonical acceptance test programs from `Plan-Karel-Rust.md` §2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FaroProgramId {
    /// `if next_to_beeper { pick_beeper }` on every visited cell.
    IfPickOne,
    /// `while next_to_beeper { pick_beeper }` on every visited cell.
    WhilePickAll,
    /// `while next_to_beeper { pick_beeper }` on cells 1..=8, omitted on `(1,3)`.
    ClearAllExceptLast,
}

impl FaroProgramId {
    /// All three canonical acceptance programs in specification order.
    pub const fn all() -> [FaroProgramId; 3] {
        [
            FaroProgramId::IfPickOne,
            FaroProgramId::WhilePickAll,
            FaroProgramId::ClearAllExceptLast,
        ]
    }

    /// Stable machine identifier matching `fixtures/motor/faro_base.json`.
    pub const fn id(self) -> &'static str {
        match self {
            FaroProgramId::IfPickOne => "if_pick_one",
            FaroProgramId::WhilePickAll => "while_pick_all",
            FaroProgramId::ClearAllExceptLast => "clear_all_except_last",
        }
    }

    /// Parses a canonical program identifier from `fixtures/motor/faro_base.json`.
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "if_pick_one" => Some(FaroProgramId::IfPickOne),
            "while_pick_all" => Some(FaroProgramId::WhilePickAll),
            "clear_all_except_last" => Some(FaroProgramId::ClearAllExceptLast),
            _ => None,
        }
    }

    /// Human-readable label matching `Plan-Karel-Rust.md` §2.
    pub const fn label(self) -> &'static str {
        match self {
            FaroProgramId::IfPickOne => "Si hay ficha, recoger una",
            FaroProgramId::WhilePickAll => "Mientras haya fichas, recoger una",
            FaroProgramId::ClearAllExceptLast => "Vaciar cada casilla salvo la última",
        }
    }

    /// Analytical number of passing maps in `{0, 1, 2}^9`.
    pub const fn expected_passing_maps(self) -> u64 {
        match self {
            FaroProgramId::IfPickOne => 512,            // 2^9
            FaroProgramId::WhilePickAll => 19_683,      // 3^9
            FaroProgramId::ClearAllExceptLast => 6_561, // 3^8
        }
    }

    /// Whether this program checks the final lighthouse cell `(1, 3)`.
    pub const fn include_last_cell(self) -> bool {
        !matches!(self, FaroProgramId::ClearAllExceptLast)
    }
}

impl fmt::Display for FaroProgramId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

/// Extra demo program from `demo/movil.html` (`r = 2`) that demonstrates a
/// recoverable `EmptyBeeperCell` runtime error.
pub const FARO_EXTRA_UNCONDITIONAL_PICK_ID: &str = "unconditional_pick";
/// Label for [`FARO_EXTRA_UNCONDITIONAL_PICK_ID`].
pub const FARO_EXTRA_UNCONDITIONAL_PICK_LABEL: &str = "Recoge una aunque no haya fichas";

#[derive(Debug, Clone, Copy)]
enum CellRule {
    IfPickOne,
    WhilePickAll,
    UnconditionalPick,
}

fn alloc_id(next_id: &mut u32) -> Option<NodeId> {
    let id = NodeId(*next_id);
    *next_id += 1;
    Some(id)
}

fn build_cell_rule(rule: CellRule, next_id: &mut u32) -> Stmt {
    match rule {
        CellRule::IfPickOne => Stmt::If {
            node_id: alloc_id(next_id),
            cond: Cond::NextToBeeper,
            then_branch: Box::new(Stmt::PickBeeper {
                node_id: alloc_id(next_id),
            }),
        },
        CellRule::WhilePickAll => Stmt::While {
            node_id: alloc_id(next_id),
            cond: Cond::NextToBeeper,
            body: Box::new(Stmt::PickBeeper {
                node_id: alloc_id(next_id),
            }),
        },
        CellRule::UnconditionalPick => Stmt::PickBeeper {
            node_id: alloc_id(next_id),
        },
    }
}

fn build_route_ast(rule: CellRule, include_last_cell: bool) -> Program {
    let mut next_id = 1u32;

    let move_and_check = |next_id: &mut u32| -> Stmt {
        let move_id = alloc_id(next_id);
        let check = build_cell_rule(rule, next_id);
        let seq_id = alloc_id(next_id);
        Stmt::Sequence {
            node_id: seq_id,
            body: vec![Stmt::Move { node_id: move_id }, check],
        }
    };

    let mut body = Vec::new();
    // 1. Check start cell (1, 1).
    body.push(build_cell_rule(rule, &mut next_id));
    // 2. East segment: repeat 3 { move; check_cell }.
    let east_step = move_and_check(&mut next_id);
    body.push(Stmt::Repeat {
        node_id: alloc_id(&mut next_id),
        count: 3,
        body: Box::new(east_step),
    });
    // 3. Turn left to face North.
    body.push(Stmt::TurnLeft {
        node_id: alloc_id(&mut next_id),
    });
    // 4. North segment: repeat 2 { move; check_cell }.
    let north_step = move_and_check(&mut next_id);
    body.push(Stmt::Repeat {
        node_id: alloc_id(&mut next_id),
        count: 2,
        body: Box::new(north_step),
    });
    // 5. Turn left to face West.
    body.push(Stmt::TurnLeft {
        node_id: alloc_id(&mut next_id),
    });
    // 6. West segment.
    if include_last_cell {
        let west_step = move_and_check(&mut next_id);
        body.push(Stmt::Repeat {
            node_id: alloc_id(&mut next_id),
            count: 3,
            body: Box::new(west_step),
        });
    } else {
        let west_step = move_and_check(&mut next_id);
        body.push(Stmt::Repeat {
            node_id: alloc_id(&mut next_id),
            count: 2,
            body: Box::new(west_step),
        });
        body.push(Stmt::Move {
            node_id: alloc_id(&mut next_id),
        });
    }
    // 7. Halt cleanly at the lighthouse.
    body.push(Stmt::TurnOff {
        node_id: alloc_id(&mut next_id),
    });

    Program::new(body)
}

/// Builds the structured AST for one of the 3 canonical `Ruta del faro` programs.
pub fn build_faro_ast(id: FaroProgramId) -> Program {
    match id {
        FaroProgramId::IfPickOne => build_route_ast(CellRule::IfPickOne, true),
        FaroProgramId::WhilePickAll => build_route_ast(CellRule::WhilePickAll, true),
        FaroProgramId::ClearAllExceptLast => build_route_ast(CellRule::WhilePickAll, false),
    }
}

/// Builds and validates one of the 3 canonical `Ruta del faro` programs.
pub fn build_faro_program(id: FaroProgramId) -> Result<ValidatedProgram, CoreError> {
    let ast = build_faro_ast(id);
    Ok(validate_program(ast, ValidatorConfig::default())?)
}

/// Builds the structured AST for the extra prototype program (`unconditional_pick`).
pub fn build_unconditional_pick_ast() -> Program {
    build_route_ast(CellRule::UnconditionalPick, true)
}

/// Builds and validates the extra prototype program (`unconditional_pick`).
pub fn build_unconditional_pick_program() -> Result<ValidatedProgram, CoreError> {
    let ast = build_unconditional_pick_ast();
    Ok(validate_program(ast, ValidatorConfig::default())?)
}

/// Constructs a `4×3` `Ruta del faro` world with beepers placed on the 9 route cells.
pub fn faro_world(beepers: [u32; FARO_PATH_LEN]) -> Result<World, CoreError> {
    let mut world = World::new(
        FARO_WIDTH,
        FARO_HEIGHT,
        FARO_START_POS,
        FARO_START_DIR,
        BeeperCount::Finite(0),
    )?;
    for (coord, count) in FARO_EXPECTED_PATH.into_iter().zip(beepers) {
        world.set_beepers(coord, BeeperCount::Finite(count))?;
    }
    Ok(world)
}

/// Records a single cell visited during real Karel execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaroVisit {
    /// 1-based visit number (`1..=9`).
    pub visit_number: usize,
    /// 0-based path index (`0..=8`).
    pub path_index: usize,
    /// Coordinate produced by executing Karel `move` instructions.
    pub coord: Coord,
    /// Heading of Karel after any turn performed on this cell.
    pub heading_after: Direction,
    /// Initial beeper count placed on this cell.
    pub initial_beepers: u32,
    /// Remaining beeper count left on this cell after halting.
    pub remaining_beepers: u32,
}

/// Location and magnitude of a remaining-beeper defect after running a Faro program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaroDefect {
    pub cell: Coord,
    /// 1-based visit number (`1..=9`).
    pub visit_number: usize,
    /// 0-based path index (`0..=8`).
    pub path_index: usize,
    pub remaining: u32,
}

/// Complete report of running one program on a `Ruta del faro` world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaroRunReport {
    pub program_id: String,
    pub label: String,
    pub initial_beepers: [u32; FARO_PATH_LEN],
    pub total_initial_beepers: u32,
    pub trajectory: Vec<FaroVisit>,
    pub evaluation: MissionEvaluation,
    pub first_defect: Option<FaroDefect>,
    pub remaining_cells: Vec<FaroDefect>,
}

/// Evaluates `Ruta del faro` goal criteria against a [`RunResult`].
pub fn evaluate_faro_goal(result: &RunResult, total_initial_beepers: u32) -> MissionEvaluation {
    let mut mismatches = Vec::new();
    if result.stop_reason == StopReason::HaltedNormally {
        if result.world.karel_pos() != FARO_GOAL_POS {
            mismatches.push(GoalMismatch::WrongPosition {
                expected: FARO_GOAL_POS,
                actual: result.world.karel_pos(),
            });
        }
        if result.world.karel_dir() != FARO_GOAL_DIR {
            mismatches.push(GoalMismatch::WrongDirection {
                expected: FARO_GOAL_DIR,
                actual: result.world.karel_dir(),
            });
        }
        match result.world.total_ground_beepers_finite() {
            Some(0) => {}
            Some(remaining) => {
                mismatches.push(GoalMismatch::RemainingGroundBeepers { remaining });
            }
            None => mismatches.push(GoalMismatch::InfiniteGroundBeepers),
        }
        let expected_bag = BeeperCount::Finite(total_initial_beepers);
        if result.world.karel_bag() != expected_bag {
            mismatches.push(GoalMismatch::WrongBagCount {
                expected: expected_bag,
                actual: result.world.karel_bag(),
            });
        }
    }
    MissionEvaluation::from_run(result, mismatches)
}

fn record_event_into_trail(event: &StepEvent, trail: &mut Vec<(Coord, Direction)>) {
    if let StepEvent::Action {
        kind,
        position,
        direction,
        ..
    } = event
    {
        match kind {
            ActionKind::Moved => trail.push((*position, *direction)),
            ActionKind::TurnedLeft => {
                if let Some(last) = trail.last_mut() {
                    last.1 = *direction;
                }
            }
            ActionKind::PickedBeeper | ActionKind::PutBeeper | ActionKind::TurnedOff => {}
        }
    }
}

fn build_report_from_execution(
    program_id: &str,
    label: &str,
    initial_beepers: [u32; FARO_PATH_LEN],
    initial_world: &World,
    result: &RunResult,
    trail: &[(Coord, Direction)],
) -> Result<FaroRunReport, CoreError> {
    let total_initial_beepers = initial_beepers
        .into_iter()
        .try_fold(0u32, u32::checked_add)
        .ok_or(CoreError::BagOverflow)?;
    let evaluation = evaluate_faro_goal(result, total_initial_beepers);

    let mut trajectory = Vec::with_capacity(trail.len());
    let mut remaining_cells = Vec::new();
    for (idx, &(coord, heading_after)) in trail.iter().enumerate() {
        let initial = initial_world.beepers_at(coord)?.as_finite().unwrap_or(0);
        let remaining = result.world.beepers_at(coord)?.as_finite().unwrap_or(0);
        trajectory.push(FaroVisit {
            visit_number: idx + 1,
            path_index: idx,
            coord,
            heading_after,
            initial_beepers: initial,
            remaining_beepers: remaining,
        });
        if remaining > 0 {
            remaining_cells.push(FaroDefect {
                cell: coord,
                visit_number: idx + 1,
                path_index: idx,
                remaining,
            });
        }
    }
    let first_defect = remaining_cells.first().cloned();

    Ok(FaroRunReport {
        program_id: program_id.to_owned(),
        label: label.to_owned(),
        initial_beepers,
        total_initial_beepers,
        trajectory,
        evaluation,
        first_defect,
        remaining_cells,
    })
}

/// Runs a canonical `Ruta del faro` program through an interactive [`Session`]
/// so the returned trajectory and headings come strictly from real Karel events.
pub fn run_faro_with_trace(
    program_id: FaroProgramId,
    beepers: [u32; FARO_PATH_LEN],
    limits: &Limits,
) -> Result<FaroRunReport, CoreError> {
    let program = build_faro_program(program_id)?;
    let world = faro_world(beepers)?;
    run_faro_program_with_session(
        program_id.id(),
        program_id.label(),
        program,
        world,
        beepers,
        limits,
    )
}

/// Runs the extra prototype program (`unconditional_pick`) through [`Session`].
pub fn run_faro_extra_unconditional_pick(
    beepers: [u32; FARO_PATH_LEN],
    limits: &Limits,
) -> Result<FaroRunReport, CoreError> {
    let program = build_unconditional_pick_program()?;
    let world = faro_world(beepers)?;
    run_faro_program_with_session(
        FARO_EXTRA_UNCONDITIONAL_PICK_ID,
        FARO_EXTRA_UNCONDITIONAL_PICK_LABEL,
        program,
        world,
        beepers,
        limits,
    )
}

fn run_faro_program_with_session(
    program_id: &str,
    label: &str,
    program: ValidatedProgram,
    initial_world: World,
    initial_beepers: [u32; FARO_PATH_LEN],
    limits: &Limits,
) -> Result<FaroRunReport, CoreError> {
    let mut session = Session::new(program, initial_world.clone(), *limits);
    let mut trail = vec![(initial_world.karel_pos(), initial_world.karel_dir())];

    while !session.state().is_finished() {
        let event = session.step_forward()?;
        record_event_into_trail(&event, &mut trail);
    }

    let stop_reason = match session.state().status() {
        VmStatus::Finished(reason) => reason.clone(),
        VmStatus::Running => StopReason::HaltedNormally,
    };
    let result = RunResult {
        world: session.state().world().clone(),
        counters: *session.state().counters(),
        stop_reason,
    };

    build_report_from_execution(
        program_id,
        label,
        initial_beepers,
        &initial_world,
        &result,
        &trail,
    )
}

/// Runs a validated Faro program via `karel_core::run_observed` directly
/// (no history snapshot cloning) while still recording the real visited coords.
fn run_faro_fast_with_trail(
    program: &ValidatedProgram,
    initial_world: World,
    limits: &Limits,
) -> (RunResult, Vec<(Coord, Direction)>) {
    let mut trail = Vec::with_capacity(FARO_PATH_LEN);
    trail.push((initial_world.karel_pos(), initial_world.karel_dir()));
    let result = run_observed(program, initial_world, limits, |event| {
        record_event_into_trail(event, &mut trail)
    });
    (result, trail)
}

/// Independent analytical oracle for a single `Ruta del faro` map and program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaroMapOracle {
    pub goal_met: bool,
    pub bag: u64,
    pub remaining_beepers: u64,
    pub first_defect: Option<FaroDefect>,
}

/// Computes the expected oracle outcome independently of the VM.
pub fn faro_oracle(program_id: FaroProgramId, beepers: [u32; FARO_PATH_LEN]) -> FaroMapOracle {
    let mut bag = 0u64;
    let mut remaining_beepers = 0u64;
    let mut first_defect = None;

    for (idx, &count) in beepers.iter().enumerate() {
        let left = match program_id {
            FaroProgramId::IfPickOne => count.saturating_sub(1),
            FaroProgramId::WhilePickAll => 0,
            FaroProgramId::ClearAllExceptLast => {
                if idx + 1 == FARO_PATH_LEN {
                    count
                } else {
                    0
                }
            }
        };
        bag += u64::from(count - left);
        remaining_beepers += u64::from(left);
        if left > 0 && first_defect.is_none() {
            first_defect = Some(FaroDefect {
                cell: FARO_EXPECTED_PATH[idx],
                visit_number: idx + 1,
                path_index: idx,
                remaining: left,
            });
        }
    }

    FaroMapOracle {
        goal_met: remaining_beepers == 0,
        bag,
        remaining_beepers,
        first_defect,
    }
}

/// Decodes an index `0..19_683` into a `{0, 1, 2}^9` beeper array.
pub fn decode_ternary_map(mut index: u64) -> [u32; FARO_PATH_LEN] {
    let mut map = [0u32; FARO_PATH_LEN];
    for slot in &mut map {
        *slot = (index % 3) as u32;
        index /= 3;
    }
    map
}

/// Details of a single discrepancy detected during exhaustive verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaroMismatch {
    pub map_index: u64,
    pub beepers: [u32; FARO_PATH_LEN],
    pub reason: String,
}

/// Exhaustive verification summary for one canonical `Ruta del faro` program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaroProgramVerification {
    pub program_id: FaroProgramId,
    pub label: String,
    pub total_maps: u64,
    pub passing_maps: u64,
    pub expected_passing_maps: u64,
    pub mismatch_count: u64,
    /// Up to the first 20 mismatches recorded for concise diagnostics.
    pub sample_mismatches: Vec<FaroMismatch>,
    pub base_report: FaroRunReport,
}

impl FaroProgramVerification {
    /// Returns `true` iff every single map matched the oracle and pass counts matched.
    pub fn passed(&self) -> bool {
        self.mismatch_count == 0
            && self.total_maps == FARO_EXHAUSTIVE_TOTAL
            && self.passing_maps == self.expected_passing_maps
    }
}

/// Exhaustive verification summary across all 3 canonical `Ruta del faro` programs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaroVerificationSummary {
    pub total_maps_per_program: u64,
    pub programs: Vec<FaroProgramVerification>,
}

impl FaroVerificationSummary {
    /// Returns `true` iff all 3 programs passed all `19,683` per-map checks.
    pub fn all_passed(&self) -> bool {
        self.programs.len() == 3 && self.programs.iter().all(FaroProgramVerification::passed)
    }
}

/// Runs the exhaustive `3^9 = 19,683`-map verification for all 3 canonical programs.
///
/// For EVERY map and EVERY program, this verifies:
/// - `StopReason::HaltedNormally` at `(1,3)` facing `West`,
/// - exact trajectory coordinates produced by real Karel instructions,
/// - bag count, remaining ground beepers, and pass/fail status,
/// - exact first defect cell coordinate, 1-based visit index, and remaining count,
/// - aggregate pass counts (`512`, `19,683`, `6,561`).
pub fn verify_faro_exhaustive(limits: &Limits) -> Result<FaroVerificationSummary, CoreError> {
    const MAX_SAMPLE_MISMATCHES: usize = 20;
    let mut programs_out = Vec::with_capacity(3);

    for program_id in FaroProgramId::all() {
        let program = build_faro_program(program_id)?;
        let base_report = run_faro_with_trace(program_id, FARO_BASE_BEEPERS, limits)?;

        let mut passing_maps = 0u64;
        let mut mismatch_count = 0u64;
        let mut sample_mismatches = Vec::new();

        for map_index in 0..FARO_EXHAUSTIVE_TOTAL {
            let beepers = decode_ternary_map(map_index);
            let world = faro_world(beepers)?;
            let total_initial: u32 = beepers.iter().sum();
            let (result, trail) = run_faro_fast_with_trail(&program, world, limits);
            let evaluation = evaluate_faro_goal(&result, total_initial);
            let expected = faro_oracle(program_id, beepers);

            let mut mismatch_reason: Option<String> = None;

            if result.stop_reason != StopReason::HaltedNormally {
                mismatch_reason = Some(format!(
                    "expected HaltedNormally, got {:?}",
                    result.stop_reason
                ));
            } else if result.world.karel_pos() != FARO_GOAL_POS
                || result.world.karel_dir() != FARO_GOAL_DIR
            {
                mismatch_reason = Some(format!(
                    "expected final pose ({}, {:?}), got ({}, {:?})",
                    FARO_GOAL_POS,
                    FARO_GOAL_DIR,
                    result.world.karel_pos(),
                    result.world.karel_dir()
                ));
            } else if trail.len() != FARO_PATH_LEN
                || trail
                    .iter()
                    .zip(FARO_EXPECTED_PATH)
                    .any(|(&(actual, _), expected_coord)| actual != expected_coord)
            {
                mismatch_reason = Some(format!("trajectory mismatch: {:?}", trail));
            } else {
                // Derive first defect from the executed Karel trajectory.
                let mut actual_defect = None;
                let mut actual_remaining = 0u32;
                for (idx, &(coord, _)) in trail.iter().enumerate() {
                    let rem = result.world.beepers_at(coord)?.as_finite().unwrap_or(0);
                    actual_remaining += rem;
                    if rem > 0 && actual_defect.is_none() {
                        actual_defect = Some(FaroDefect {
                            cell: coord,
                            visit_number: idx + 1,
                            path_index: idx,
                            remaining: rem,
                        });
                    }
                }
                let actual_bag = result.world.karel_bag().as_finite().unwrap_or(u32::MAX);
                let actual_goal_met = evaluation.is_goal_met();

                if actual_goal_met != expected.goal_met
                    || u64::from(actual_bag) != expected.bag
                    || u64::from(actual_remaining) != expected.remaining_beepers
                    || actual_defect != expected.first_defect
                {
                    mismatch_reason = Some(format!(
                        "expected (goal_met={}, bag={}, rem={}, defect={:?}), got (goal_met={}, bag={}, rem={}, defect={:?})",
                        expected.goal_met,
                        expected.bag,
                        expected.remaining_beepers,
                        expected.first_defect,
                        actual_goal_met,
                        actual_bag,
                        actual_remaining,
                        actual_defect
                    ));
                }
            }

            if evaluation.is_goal_met() {
                passing_maps += 1;
            }
            if let Some(reason) = mismatch_reason {
                mismatch_count += 1;
                if sample_mismatches.len() < MAX_SAMPLE_MISMATCHES {
                    sample_mismatches.push(FaroMismatch {
                        map_index,
                        beepers,
                        reason,
                    });
                }
            }
        }

        programs_out.push(FaroProgramVerification {
            program_id,
            label: program_id.label().to_owned(),
            total_maps: FARO_EXHAUSTIVE_TOTAL,
            passing_maps,
            expected_passing_maps: program_id.expected_passing_maps(),
            mismatch_count,
            sample_mismatches,
            base_report,
        });
    }

    Ok(FaroVerificationSummary {
        total_maps_per_program: FARO_EXHAUSTIVE_TOTAL,
        programs: programs_out,
    })
}

/// Classroom routes. The original 4×3 fixture remains the exhaustive benchmark.
pub struct FaroRoute {
    pub path: Vec<Coord>,
    pub initial_world: World,
    pub program: ValidatedProgram,
    rule: FaroProgramId,
    total: u32,
}

pub struct RouteVerdict {
    pub defect: Option<Coord>,
    pub minimal: bool,
    pub inconclusive: bool,
}

impl FaroRoute {
    pub fn new(
        rule: FaroProgramId,
        cells: Option<Vec<u32>>,
        large: bool,
    ) -> Result<Self, crate::LessonError> {
        let invalid = || crate::LessonError::InvalidSubmission {
            reason: "invalid route or beeper placement".into(),
        };
        let (width, height, path, base, program) = if large {
            // Each leg specifies an actual movement direction and distance.
            let legs = [
                (Direction::East, 4),
                (Direction::North, 2),
                (Direction::West, 3),
                (Direction::North, 2),
                (Direction::East, 5),
                (Direction::North, 2),
                (Direction::West, 6),
            ];
            let mut cursor =
                World::new(7, 7, FARO_START_POS, FARO_START_DIR, BeeperCount::Finite(0))?;
            let mut path = vec![FARO_START_POS];
            let mut body = Vec::new();
            let check = || match rule {
                FaroProgramId::IfPickOne => Stmt::if_then(Cond::NextToBeeper, Stmt::pick_beeper()),
                _ => Stmt::while_do(Cond::NextToBeeper, Stmt::pick_beeper()),
            };
            for (heading, n) in legs {
                while cursor.karel_dir() != heading {
                    body.push(Stmt::turn_left());
                    cursor.turn_left();
                }
                for _ in 0..n {
                    body.push(check());
                    cursor.try_move().map_err(|_| invalid())?;
                    path.push(cursor.karel_pos());
                    body.push(Stmt::mv());
                }
            }
            if rule.include_last_cell() {
                body.push(check());
            }
            body.push(Stmt::turn_off());
            let base = path
                .iter()
                .map(|p| match (p.x, p.y) {
                    (3, 3) => 2,
                    (3, 1) | (5, 2) | (2, 5) | (5, 5) | (7, 7) | (4, 7) => 1,
                    _ => 0,
                })
                .collect::<Vec<u32>>();
            (
                7,
                7,
                path,
                base,
                validate_program(Program::new(body), ValidatorConfig::default())
                    .map_err(|_| invalid())?,
            )
        } else {
            (
                FARO_WIDTH,
                FARO_HEIGHT,
                FARO_EXPECTED_PATH.to_vec(),
                FARO_BASE_BEEPERS.to_vec(),
                build_faro_program(rule)?,
            )
        };
        let cells = cells.unwrap_or(base);
        if cells.len() != path.len()
            || cells.iter().any(|&n| n > 2)
            || cells.iter().all(|&n| n == 0)
        {
            return Err(invalid());
        }
        let total = cells.iter().sum();
        let mut initial_world = World::new(
            width,
            height,
            FARO_START_POS,
            FARO_START_DIR,
            BeeperCount::Finite(0),
        )?;
        for (&p, n) in path.iter().zip(cells) {
            initial_world.set_beepers(p, BeeperCount::Finite(n))?;
        }
        Ok(Self {
            path,
            initial_world,
            program,
            rule,
            total,
        })
    }

    pub fn verdict(&self, session: &Session) -> Result<RouteVerdict, CoreError> {
        let world = session.state().world();
        if !matches!(
            session.state().status(),
            VmStatus::Finished(StopReason::HaltedNormally)
        ) || self.path.last() != Some(&world.karel_pos())
            || world.karel_dir() != FARO_GOAL_DIR
        {
            return Ok(RouteVerdict {
                defect: None,
                minimal: false,
                inconclusive: true,
            });
        }
        let mut defect = None;
        for &p in &self.path {
            if world.beepers_at(p)?.is_positive() {
                defect = Some(p);
                break;
            }
        }
        let minimum =
            crate::RefutationConstraints::faro_default_for(self.rule).minimal_total_beepers;
        Ok(RouteVerdict {
            defect,
            minimal: defect.is_some() && Some(self.total) == minimum,
            inconclusive: defect.is_none() && world.karel_bag() != BeeperCount::Finite(self.total),
        })
    }
}

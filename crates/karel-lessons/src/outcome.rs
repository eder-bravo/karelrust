//! Separation between engine [`StopReason`] and mission goal evaluation.
//!
//! A program can halt normally (`StopReason::HaltedNormally`) and still fail a
//! lesson objective (`MissionOutcome::UnmetGoal`). Conversely, runtime errors and
//! budget exhaustion are always surfaced explicitly as distinct outcomes.

use karel_core::{
    BeeperCount, BudgetExceeded, Coord, Counters, Direction, RunResult, RuntimeError, StopReason,
};
use serde::{Deserialize, Serialize};

/// Specific reason a normally halted run did not satisfy a mission goal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalMismatch {
    WrongPosition {
        expected: Coord,
        actual: Coord,
    },
    WrongDirection {
        expected: Direction,
        actual: Direction,
    },
    RemainingGroundBeepers {
        remaining: u64,
    },
    WrongBagCount {
        expected: BeeperCount,
        actual: BeeperCount,
    },
    UnexpectedGroundCount {
        coord: Coord,
        expected: BeeperCount,
        actual: BeeperCount,
    },
    InfiniteGroundBeepers,
}

/// High-level mission outcome explicitly distinguishing normal-halt goal failure
/// from runtime errors and deterministic budget exhaustion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MissionOutcome {
    GoalMet,
    UnmetGoal { reasons: Vec<GoalMismatch> },
    RuntimeError(RuntimeError),
    BudgetExceeded(BudgetExceeded),
}

/// Complete evaluation record for a mission run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionEvaluation {
    pub stop_reason: StopReason,
    pub outcome: MissionOutcome,
    pub final_position: Coord,
    pub final_direction: Direction,
    pub final_bag: BeeperCount,
    pub remaining_ground_beepers: Option<u64>,
    pub counters: Counters,
}

impl MissionEvaluation {
    /// Builds an evaluation from a [`RunResult`] and a list of goal mismatches
    /// (which are only used when `stop_reason == StopReason::HaltedNormally`).
    pub fn from_run(result: &RunResult, normal_halt_mismatches: Vec<GoalMismatch>) -> Self {
        let outcome = match &result.stop_reason {
            StopReason::HaltedNormally => {
                if normal_halt_mismatches.is_empty() {
                    MissionOutcome::GoalMet
                } else {
                    MissionOutcome::UnmetGoal {
                        reasons: normal_halt_mismatches,
                    }
                }
            }
            StopReason::RuntimeError(err) => MissionOutcome::RuntimeError(err.clone()),
            StopReason::BudgetExceeded(err) => MissionOutcome::BudgetExceeded(err.clone()),
        };

        Self {
            stop_reason: result.stop_reason.clone(),
            outcome,
            final_position: result.world.karel_pos(),
            final_direction: result.world.karel_dir(),
            final_bag: result.world.karel_bag(),
            remaining_ground_beepers: result.world.total_ground_beepers_finite(),
            counters: result.counters,
        }
    }

    pub const fn is_goal_met(&self) -> bool {
        matches!(self.outcome, MissionOutcome::GoalMet)
    }

    pub const fn is_unmet_goal(&self) -> bool {
        matches!(self.outcome, MissionOutcome::UnmetGoal { .. })
    }

    pub const fn is_runtime_error(&self) -> bool {
        matches!(self.outcome, MissionOutcome::RuntimeError(_))
    }

    pub const fn is_budget_exceeded(&self) -> bool {
        matches!(self.outcome, MissionOutcome::BudgetExceeded(_))
    }
}

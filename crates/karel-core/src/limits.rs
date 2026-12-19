//! Deterministic bounds, execution budgets, and step counters.

use serde::{Deserialize, Serialize};

/// Maximum dimensions allowed when constructing a [`crate::world::World`].
///
/// Validated before allocating collections to guard against runaway memory use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldBounds {
    pub max_width: u32,
    pub max_height: u32,
}

impl Default for WorldBounds {
    fn default() -> Self {
        Self {
            max_width: 100,
            max_height: 100,
        }
    }
}

/// Deterministic execution and history limits for a VM run or [`crate::session::Session`].
///
/// Separate counters ensure even a loop with zero world-changing movements
/// cleanly exhausts its budget and terminates deterministically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// Maximum logical micro-transitions, including those executed in batches.
    pub max_internal_ops: u64,
    /// Maximum language-level instructions executed/evaluated.
    pub max_language_instructions: u64,
    /// Maximum visible pedagogical steps emitted.
    pub max_pedagogical_steps: u64,
    /// Maximum successful `Move` actions.
    pub max_moves: u64,
    /// Maximum `TurnLeft` actions.
    pub max_turns: u64,
    /// Maximum successful `PickBeeper` actions.
    pub max_picks: u64,
    /// Maximum successful `PutBeeper` actions.
    pub max_puts: u64,
    /// Maximum explicit heap stack depth allowed during execution.
    pub max_stack_depth: usize,
    /// Maximum number of reversible steps kept in [`crate::session::Session`].
    pub max_history_entries: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self::classroom_v1()
    }
}

impl Limits {
    /// Shared classroom execution budget (aula-v0.1).
    pub const fn classroom_v1() -> Self {
        Self {
            max_internal_ops: 10_000,
            max_language_instructions: 2_000,
            max_pedagogical_steps: 500,
            max_moves: 500,
            max_turns: 500,
            max_picks: 1_000,
            max_puts: 1_000,
            max_stack_depth: 128,
            max_history_entries: 1_000,
        }
    }
}

/// Execution counters accumulated during a run.
///
/// Kept strictly separated across internal VM operations, language instructions,
/// pedagogical steps, and individual primitive actions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counters {
    pub internal_ops: u64,
    pub language_instructions: u64,
    pub pedagogical_steps: u64,
    pub moves: u64,
    pub turns: u64,
    pub picks: u64,
    pub puts: u64,
}

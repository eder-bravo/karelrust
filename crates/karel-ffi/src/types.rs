//! Flat, mobile-friendly UniFFI DTOs and typed errors for `karel-ffi`.
//!
//! All types avoid recursive enums and pointer-width integers (`usize`) so
//! Kotlin and Swift bindings stay flat, idiomatic, and ABI-safe across 32- and
//! 64-bit targets.

use thiserror::Error;

/// 1-based grid coordinate where `(1, 1)` is the bottom-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FfiCoord {
    pub x: u32,
    pub y: u32,
}

/// Cardinal compass direction Karel can face.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiDirection {
    North,
    East,
    South,
    West,
}

/// Canonical orientation for a bilateral internal wall edge.
///
/// `(coord, East)` separates `coord` from `(coord.x + 1, coord.y)`.
/// `(coord, North)` separates `coord` from `(coord.x, coord.y + 1)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiWallSide {
    North,
    East,
}

/// Canonical bilateral internal wall between two adjacent cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FfiWallEdge {
    pub coord: FfiCoord,
    pub side: FfiWallSide,
}

/// Beeper quantity on a cell or inside Karel's bag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiBeeperCount {
    Finite { count: u32 },
    Infinite,
}

/// Non-empty beeper count entry for a single cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FfiCellBeepers {
    pub coord: FfiCoord,
    pub count: FfiBeeperCount,
}

/// Complete serializable description of a Karel world across the FFI boundary.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiWorldConfig {
    pub width: u32,
    pub height: u32,
    pub karel_pos: FfiCoord,
    pub karel_dir: FfiDirection,
    pub karel_bag: FfiBeeperCount,
    pub beepers: Vec<FfiCellBeepers>,
    pub walls: Vec<FfiWallEdge>,
}

/// Declarative edit applied to a session's starting world.
///
/// A successful edit increments `world_revision`, resets the VM to the edited
/// starting world, and invalidates all prior execution history.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum FfiWorldEdit {
    SetBeepers {
        coord: FfiCoord,
        count: FfiBeeperCount,
    },
    AddWall {
        from: FfiCoord,
        direction: FfiDirection,
    },
    RemoveWall {
        from: FfiCoord,
        direction: FfiDirection,
    },
    SetKarel {
        pos: FfiCoord,
        direction: FfiDirection,
    },
    SetBag {
        bag: FfiBeeperCount,
    },
    ReplaceWorld {
        world: FfiWorldConfig,
    },
}

/// Deterministic execution and history budgets for a [`crate::KarelSession`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FfiLimits {
    pub max_internal_ops: u64,
    pub max_language_instructions: u64,
    pub max_pedagogical_steps: u64,
    pub max_moves: u64,
    pub max_turns: u64,
    pub max_picks: u64,
    pub max_puts: u64,
    pub max_stack_depth: u32,
    pub max_history_entries: u32,
}

/// Accumulated execution counters kept strictly separated by granularity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FfiCounters {
    pub internal_ops: u64,
    pub language_instructions: u64,
    pub pedagogical_steps: u64,
    pub moves: u64,
    pub turns: u64,
    pub picks: u64,
    pub puts: u64,
}

/// Category of static program validation failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiValidationErrorKind {
    NestingDepthExceeded,
    ConditionDepthExceeded,
    ProgramTooLarge,
    InvalidRepeatCount,
    DuplicateNodeId,
}

/// Category of runtime failure during VM execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiRuntimeErrorKind {
    BlockedByBorder,
    BlockedByWall,
    EmptyBeeperCell,
    EmptyBeeperBag,
    BeeperOverflow,
    BagOverflow,
    InvalidCoordinate,
}

/// Details of a runtime error captured with Karel's state and AST node id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FfiRuntimeError {
    pub kind: FfiRuntimeErrorKind,
    pub position: FfiCoord,
    pub direction: FfiDirection,
    pub node_id: Option<u32>,
}

/// Which execution budget counter was exhausted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiBudgetKind {
    InternalOps,
    LanguageInstructions,
    PedagogicalSteps,
    Moves,
    Turns,
    Picks,
    Puts,
    StackDepth,
}

/// Details reported when a deterministic execution limit is exceeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FfiBudgetExceeded {
    pub kind: FfiBudgetKind,
    pub limit: u64,
    pub used: u64,
    pub position: FfiCoord,
    pub node_id: Option<u32>,
}

/// Reason why a VM execution terminated.
///
/// Mission goal evaluation is intentionally outside `karel-ffi`.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum FfiStopReason {
    HaltedNormally,
    RuntimeError { error: FfiRuntimeError },
    BudgetExceeded { error: FfiBudgetExceeded },
}

/// Primitive action reported in [`FfiStepEvent::Action`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiActionKind {
    Moved,
    TurnedLeft,
    PickedBeeper,
    PutBeeper,
    TurnedOff,
}

/// Observable pedagogical event emitted by a single visible step.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum FfiStepEvent {
    Action {
        kind: FfiActionKind,
        node_id: Option<u32>,
        position: FfiCoord,
        direction: FfiDirection,
    },
    Branch {
        cond_summary: String,
        result: bool,
        node_id: Option<u32>,
        position: FfiCoord,
        direction: FfiDirection,
    },
    RepeatStep {
        remaining_after: u32,
        node_id: Option<u32>,
        position: FfiCoord,
        direction: FfiDirection,
    },
    Halted {
        reason: FfiStopReason,
        node_id: Option<u32>,
        position: FfiCoord,
        direction: FfiDirection,
    },
}

/// Execution lifecycle status of a session snapshot.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum FfiVmStatus {
    Running,
    Finished { reason: FfiStopReason },
}

/// Immutable point-in-time snapshot of a [`crate::KarelSession`].
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiSnapshot {
    pub width: u32,
    pub height: u32,
    pub karel_pos: FfiCoord,
    pub karel_dir: FfiDirection,
    pub karel_bag: FfiBeeperCount,
    pub beepers: Vec<FfiCellBeepers>,
    pub walls: Vec<FfiWallEdge>,
    pub counters: FfiCounters,
    pub status: FfiVmStatus,
    pub last_event: Option<FfiStepEvent>,
    pub world_revision: u64,
    pub can_step_backward: bool,
    pub history_len: u32,
}

/// Typed, recoverable error surfaced across the UniFFI boundary.
///
/// Mirrors `karel_core`'s `CoreError`, `ValidationError`, `RuntimeError`, and
/// `BudgetExceeded` types alongside JSON parsing and concurrency guards so no
/// Rust panic crosses into Kotlin or Swift.
#[derive(Debug, Clone, PartialEq, Eq, Error, uniffi::Error)]
pub enum KarelFfiError {
    #[error("invalid lighthouse challenge")]
    InvalidChallenge,
    #[error("invalid program JSON: {detail}")]
    InvalidProgramJson { detail: String },

    #[error(
        "invalid world dimensions {width}x{height} (must be 1..={max_width} x 1..={max_height})"
    )]
    InvalidWorldDimensions {
        width: u32,
        height: u32,
        max_width: u32,
        max_height: u32,
    },

    #[error("coordinate ({x}, {y}) is outside world bounds {width}x{height}")]
    InvalidCoordinate {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },

    #[error("invalid internal wall from ({from_x}, {from_y}) facing {direction:?}")]
    InvalidWall {
        from_x: u32,
        from_y: u32,
        direction: FfiDirection,
    },

    #[error("beeper count overflow at ({x}, {y})")]
    BeeperOverflow { x: u32, y: u32 },

    #[error("beeper bag count overflow")]
    BagOverflow,

    #[error("program validation error ({kind:?}): {detail}")]
    Validation {
        kind: FfiValidationErrorKind,
        detail: String,
        node_id: Option<u32>,
    },

    #[error(
        "runtime error {kind:?} at ({x}, {y}) facing {direction:?}",
        x = position.x,
        y = position.y
    )]
    Runtime {
        kind: FfiRuntimeErrorKind,
        position: FfiCoord,
        direction: FfiDirection,
        node_id: Option<u32>,
    },

    #[error(
        "budget exceeded ({kind:?}): used {used}, limit {limit} at ({x}, {y})",
        x = position.x,
        y = position.y
    )]
    BudgetExceeded {
        kind: FfiBudgetKind,
        limit: u64,
        used: u64,
        position: FfiCoord,
        node_id: Option<u32>,
    },

    #[error("session already finished: {stop_reason:?}")]
    SessionFinished { stop_reason: FfiStopReason },

    #[error("no execution history available to step backward")]
    NoHistoryToStepBack,

    #[error("session internal state mutex was poisoned")]
    InternalStatePoisoned,
}

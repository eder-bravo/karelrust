//! Typed, recoverable errors and stop reasons for `karel-core`.
//!
//! Runtime errors (wall/border collision, empty bag/cell, overflow) and budget
//! exhaustion are explicitly distinguished from normal termination. Mission goal
//! failure is NOT a [`StopReason`]; it belongs in `karel-lessons`.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ast::NodeId;
use crate::world::{Coord, Direction};

/// Top-level recoverable error returned by world, validation, and session APIs.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    /// World width or height is zero or exceeds configured bounds.
    #[error(
        "invalid world dimensions {width}x{height} (must be 1..={max_width} x 1..={max_height})"
    )]
    InvalidWorldDimensions {
        width: u32,
        height: u32,
        max_width: u32,
        max_height: u32,
    },

    /// Coordinate falls outside `1..=width` or `1..=height`.
    #[error("coordinate ({x}, {y}) is outside world bounds {width}x{height}", x = coord.x, y = coord.y)]
    InvalidCoordinate {
        coord: Coord,
        width: u32,
        height: u32,
    },

    /// Internal wall cannot be placed on the outer perimeter or out of bounds.
    #[error("invalid internal wall from ({x}, {y}) facing {direction:?}", x = from.x, y = from.y)]
    InvalidWall { from: Coord, direction: Direction },

    /// Adding beepers to a cell would overflow `u32`.
    #[error("beeper count overflow at ({x}, {y})", x = coord.x, y = coord.y)]
    BeeperOverflow { coord: Coord },

    /// Adding a beeper to Karel's bag would overflow `u32`.
    #[error("beeper bag count overflow")]
    BagOverflow,

    /// Static program validation failed.
    #[error("program validation error: {0}")]
    Validation(#[from] ValidationError),

    /// Attempted to advance a session that has already terminated.
    #[error("session already finished: {stop_reason:?}")]
    SessionFinished { stop_reason: StopReason },

    /// Attempted to step backward when no history snapshot is available.
    #[error("no execution history available to step backward")]
    NoHistoryToStepBack,
}

/// Static validation errors produced before execution begins.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum ValidationError {
    /// Statement nesting depth exceeded the configured maximum.
    #[error("statement nesting depth {depth} exceeds maximum {max} (node={node_id:?})")]
    NestingDepthExceeded {
        depth: usize,
        max: usize,
        node_id: Option<NodeId>,
    },

    /// Boolean condition nesting depth exceeded the configured maximum.
    #[error("condition nesting depth {depth} exceeds maximum {max} (node={node_id:?})")]
    ConditionDepthExceeded {
        depth: usize,
        max: usize,
        node_id: Option<NodeId>,
    },

    /// Total number of AST statement nodes exceeded the configured maximum.
    #[error("program node count {nodes} exceeds maximum {max} (node={node_id:?})")]
    ProgramTooLarge {
        nodes: usize,
        max: usize,
        node_id: Option<NodeId>,
    },

    /// `Repeat` iteration count violates validation rules.
    #[error("invalid repeat count {count} (max={max}, allow_zero={allow_zero}, node={node_id:?})")]
    InvalidRepeatCount {
        count: u32,
        max: u32,
        allow_zero: bool,
        node_id: Option<NodeId>,
    },

    /// Two statement nodes in the same program share the same [`NodeId`].
    #[error("duplicate node id {node_id}")]
    DuplicateNodeId { node_id: NodeId },
}

/// Category of runtime failure during VM execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuntimeErrorKind {
    /// Attempted to move across the implicit outer perimeter border.
    BlockedByBorder,
    /// Attempted to move through a bilateral internal wall.
    BlockedByWall,
    /// Attempted to pick up a beeper from an empty cell.
    EmptyBeeperCell,
    /// Attempted to put down a beeper with an empty bag.
    EmptyBeeperBag,
    /// Putting a beeper down would overflow the cell's finite `u32` counter.
    BeeperOverflow,
    /// Picking a beeper up would overflow Karel's finite `u32` bag counter.
    BagOverflow,
    /// Defensive error if Karel's coordinate is ever out of bounds.
    InvalidCoordinate,
}

/// Typed runtime error captured with Karel's state and AST location.
///
/// The world is guaranteed to remain unmodified when a runtime error occurs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Error)]
#[error(
    "runtime error {kind:?} at ({x}, {y}) facing {direction:?} (node={node_id:?})",
    x = position.x,
    y = position.y
)]
pub struct RuntimeError {
    pub kind: RuntimeErrorKind,
    pub position: Coord,
    pub direction: Direction,
    pub node_id: Option<NodeId>,
}

/// Which execution budget counter was exhausted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BudgetKind {
    InternalOps,
    LanguageInstructions,
    PedagogicalSteps,
    Moves,
    Turns,
    Picks,
    Puts,
    StackDepth,
}

/// Details reported when deterministic execution limits are exceeded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Error)]
#[error(
    "budget exceeded ({kind:?}): used {used}, limit {limit} at ({x}, {y}) (node={node_id:?})",
    x = position.x,
    y = position.y
)]
pub struct BudgetExceeded {
    pub kind: BudgetKind,
    pub limit: u64,
    pub used: u64,
    pub position: Coord,
    pub node_id: Option<NodeId>,
}

/// Reason why a VM execution terminated.
///
/// Note: mission goal failure is NOT represented here; a program can halt with
/// [`StopReason::HaltedNormally`] and still fail a lesson objective in `karel-lessons`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StopReason {
    /// Execution reached `TurnOff` or finished the program body cleanly.
    HaltedNormally,
    /// Execution stopped due to an invalid world action.
    RuntimeError(RuntimeError),
    /// Execution stopped because a deterministic budget limit was reached.
    BudgetExceeded(BudgetExceeded),
}

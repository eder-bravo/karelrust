//! Deterministic core engine for Karel the Robot.
//!
//! Provides:
//! - [`world`]: 1-based bounded worlds, bilateral internal walls, implicit perimeter
//!   borders, finite/infinite beeper counts, and atomic non-corrupting primitives.
//! - [`ast`] & [`validator`]: Structured programs (no parser required), classic Karel
//!   sensors with boolean combinators, and iterative static validation returning
//!   [`ValidatedProgram`].
//! - [`limits`] & [`error`]: Deterministic execution budgets, separate counters for
//!   internal VM operations, language instructions, and pedagogical steps, and typed
//!   recoverable errors separating runtime errors from budget exhaustion.
//! - [`vm`]: Iterative explicit-heap-stack virtual machine with a single transition
//!   function (`transition_one`) powering both [`run_fast`] and [`Session`].
//! - [`session`]: Reproducible interactive session with bounded history,
//!   `step_forward`, `step_backward`, `reset`, and world editing that invalidates
//!   prior execution history.
//!
//! - [language] parses, verifies and runs ReKarel-style competition programs, including procedures,
//!   typed functions, the source debugger and single-world XML input/output.
//!
//! Mission goal evaluation is intentionally separated into `karel-lessons`.

#![forbid(unsafe_code)]

pub mod ast;
mod discard;
pub mod error;
mod history;
pub mod language;
pub mod limits;
pub use history::DEFAULT_HISTORY_BYTES;
pub mod session;
pub mod validator;
pub mod vm;
pub mod world;

pub use ast::{Cond, NodeId, Program, Stmt};
pub use error::{
    BudgetExceeded, BudgetKind, CoreError, RuntimeError, RuntimeErrorKind, StopReason,
    ValidationError,
};
pub use limits::{Counters, Limits, WorldBounds};
pub use session::{Session, WorldEdit};
pub use validator::{ProgramStats, ValidatedProgram, ValidatorConfig, validate_program};
pub use vm::{ActionKind, RunResult, StepEvent, VmState, VmStatus, run_fast, run_observed};
pub use world::{BeeperCount, Coord, Direction, WallEdge, WallSide, World};

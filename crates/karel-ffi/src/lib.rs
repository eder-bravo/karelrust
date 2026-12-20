//! Foreign-function interface for Kotlin and Swift via UniFFI.
//!
//! Exposes the generic core session and a separate classroom mission adapter.
//! Programs are passed as JSON matching `karel_core::Program` so mobile clients
//! avoid recursive AST boilerplate across the FFI boundary.

#![forbid(unsafe_code)]

mod convert;
mod faro;
mod language;
pub use faro::*;
pub use language::*;
mod types;

use std::sync::{Arc, Mutex, MutexGuard};

use karel_core::{CoreError, Limits, Program, Session, ValidatorConfig, validate_program};

use crate::convert::{build_world, build_world_edit, snapshot_session};
pub use crate::types::{
    FfiActionKind, FfiBeeperCount, FfiBudgetExceeded, FfiBudgetKind, FfiCellBeepers, FfiCoord,
    FfiCounters, FfiDirection, FfiLimits, FfiRuntimeError, FfiRuntimeErrorKind, FfiSnapshot,
    FfiStepEvent, FfiStopReason, FfiValidationErrorKind, FfiVmStatus, FfiWallEdge, FfiWallSide,
    FfiWorldConfig, FfiWorldEdit, KarelFfiError,
};

uniffi::setup_scaffolding!();

/// Returns `karel-core`'s default deterministic execution and history limits.
#[uniffi::export]
pub fn default_limits() -> FfiLimits {
    Limits::default().into()
}

/// Thread-safe interactive Karel session exposed to Kotlin and Swift via UniFFI.
#[derive(uniffi::Object)]
pub struct KarelSession {
    inner: Mutex<Session>,
}

impl KarelSession {
    fn lock_fallible(&self) -> Result<MutexGuard<'_, Session>, KarelFfiError> {
        self.inner
            .lock()
            .map_err(|_| KarelFfiError::InternalStatePoisoned)
    }

    fn lock_infallible(&self) -> MutexGuard<'_, Session> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[uniffi::export]
impl KarelSession {
    /// Creates a new reproducible Karel session from a flat world description and
    /// a JSON-encoded `karel_core::Program`.
    ///
    /// Pass `limits = None` to use [`default_limits`].
    #[uniffi::constructor]
    pub fn new(
        world: FfiWorldConfig,
        program_json: String,
        limits: Option<FfiLimits>,
    ) -> Result<Arc<Self>, KarelFfiError> {
        let initial_world = build_world(world)?;
        let program: Program = serde_json::from_str(&program_json).map_err(|err| {
            KarelFfiError::InvalidProgramJson {
                detail: err.to_string(),
            }
        })?;
        let validated = validate_program(program, ValidatorConfig::default())?;
        let core_limits = limits.map_or_else(Limits::default, Into::into);
        Ok(Arc::new(Self {
            inner: Mutex::new(Session::new(validated, initial_world, core_limits)),
        }))
    }

    pub fn history_bytes(&self) -> Result<u64, KarelFfiError> {
        Ok(self.lock_fallible()?.history_bytes() as u64)
    }
    pub fn history_byte_limit(&self) -> Result<u64, KarelFfiError> {
        Ok(self.lock_fallible()?.history_byte_limit() as u64)
    }
    pub fn set_history_byte_limit(&self, bytes: u32) -> Result<(), KarelFfiError> {
        self.lock_fallible()?.set_history_byte_limit(bytes as usize);
        Ok(())
    }

    /// Advances execution by one visible pedagogical step.
    ///
    /// - Returns `Ok(Some(event))` for each visible step, including the final
    ///   `Halted` event (whether `HaltedNormally`, `RuntimeError`, or
    ///   `BudgetExceeded`).
    /// - Returns `Ok(None)` if the session had already terminated before this call.
    pub fn step_forward(&self) -> Result<Option<FfiStepEvent>, KarelFfiError> {
        let mut session = self.lock_fallible()?;
        match session.step_forward() {
            Ok(event) => Ok(Some((&event).into())),
            Err(CoreError::SessionFinished { .. }) => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// Restores the immediately preceding VM snapshot (exact world, stack, counters,
    /// status, and last event).
    ///
    /// Returns `Ok(true)` when a snapshot was restored, or `Ok(false)` when no
    /// execution history is available.
    pub fn step_backward(&self) -> Result<bool, KarelFfiError> {
        let mut session = self.lock_fallible()?;
        match session.step_backward() {
            Ok(_) => Ok(true),
            Err(CoreError::NoHistoryToStepBack) => Ok(false),
            Err(err) => Err(err.into()),
        }
    }

    /// Runs the session through `Session::step_forward` until it terminates and
    /// returns the final [`FfiSnapshot`].
    ///
    /// Calling `run_to_end` on an already-finished session is idempotent and
    /// returns its current snapshot. Bounded history up to `max_history_entries`
    /// is preserved so callers can still step backward after termination.
    pub fn run_to_end(&self) -> Result<FfiSnapshot, KarelFfiError> {
        let mut session = self.lock_fallible()?;
        loop {
            match session.step_forward() {
                Ok(_) => {}
                Err(CoreError::SessionFinished { .. }) => {
                    return Ok(snapshot_session(&session));
                }
                Err(err) => return Err(err.into()),
            }
        }
    }

    /// Resets execution to the current starting world (preserving prior edits)
    /// and clears execution history.
    pub fn reset(&self) {
        let mut session = self.lock_infallible();
        session.reset();
    }

    /// Returns an immutable snapshot of the current world, counters, status,
    /// last event, `world_revision`, and history metadata.
    pub fn snapshot(&self) -> FfiSnapshot {
        let session = self.lock_infallible();
        snapshot_session(&session)
    }

    /// Applies an edit to the starting world and returns the new snapshot.
    ///
    /// If the edit is valid, `world_revision` is incremented, execution resets
    /// to the edited starting world, and all prior execution history is
    /// invalidated. If validation fails, the session state and history remain
    /// unmodified.
    pub fn edit_world(&self, edit: FfiWorldEdit) -> Result<FfiSnapshot, KarelFfiError> {
        let core_edit = build_world_edit(edit)?;
        let mut session = self.lock_fallible()?;
        session.edit_world(core_edit)?;
        Ok(snapshot_session(&session))
    }
}

//! Typed errors for `karel-lessons`.

use karel_core::CoreError;
use thiserror::Error;

/// Recoverable errors returned by mission, modality, and verification helpers.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LessonError {
    /// Underlying engine error from `karel-core`.
    #[error(transparent)]
    Core(#[from] CoreError),

    /// A submission violated a pedagogical or rubric validation rule.
    #[error("invalid submission: {reason}")]
    InvalidSubmission { reason: String },

    /// An unknown program identifier was requested.
    #[error("unknown program id: {id}")]
    UnknownProgram { id: String },
}

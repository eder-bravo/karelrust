//! Missions, success criteria, and learning modalities for Karel.
//!
//! Built directly on top of [`karel_core`] without duplicating VM semantics.
//!
//! - [`faro`]: Reusable `Ruta del faro` mission, canonical programs, trajectory
//!   reporting from real Karel execution, and exhaustive `3^9 = 19,683`-map verifier.
//! - [`corredor`]: Reusable `El corredor` mission family covering all 8 acceptance
//!   oracle cases from `docs/04-motor.md`.
//! - [`modality`]: Structures and validators for `Predice`, `Construye`, `Audita`,
//!   and `Refuta` with privacy-by-default settings.
//! - [`outcome`]: Explicit separation of [`karel_core::StopReason`] from mission
//!   goal evaluation ([`outcome::MissionOutcome`]).

#![forbid(unsafe_code)]

pub mod corredor;
pub mod error;
pub mod faro;
pub mod modality;
pub mod outcome;

pub use corredor::{
    CorredorCaseResult, build_no_progress_loop_program, build_repeat_moves_program,
    build_while_front_clear_program, build_while_not_beeper_program, corredor_world,
    evaluate_reach_east_end, evaluate_stop_on_beeper_intact, run_corredor_acceptance_suite,
    run_session_to_end,
};
pub use error::LessonError;
pub use faro::{
    FARO_BASE_BEEPERS, FARO_EXHAUSTIVE_TOTAL, FARO_EXPECTED_PATH, FARO_EXTRA_UNCONDITIONAL_PICK_ID,
    FARO_EXTRA_UNCONDITIONAL_PICK_LABEL, FARO_GOAL_DIR, FARO_GOAL_POS, FARO_HEIGHT, FARO_PATH_LEN,
    FARO_START_DIR, FARO_START_POS, FARO_WIDTH, FaroDefect, FaroMapOracle, FaroMismatch,
    FaroProgramId, FaroProgramVerification, FaroRunReport, FaroVerificationSummary, FaroVisit,
    build_faro_ast, build_faro_program, build_unconditional_pick_ast,
    build_unconditional_pick_program, decode_ternary_map, evaluate_faro_goal, faro_oracle,
    faro_world, run_faro_extra_unconditional_pick, run_faro_with_trace, verify_faro_exhaustive,
};
pub use modality::{
    AuditDecision, AuditSubmission, ChallengeRule, ConfidenceLevel, ConstruyeEvaluation,
    ExpectedAnswer, Mission, ModalityKind, PredictionEvaluation, PredictionSubmission,
    PrivacyPolicy, RefutationCheck, RefutationConstraints, Round, evaluate_construye_suite,
};
pub use outcome::{GoalMismatch, MissionEvaluation, MissionOutcome};

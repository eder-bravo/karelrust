//! Data structures and validation helpers for the 4 core pilot modalities
//! (`Predice`, `Construye`, `Audita`, `Refuta`) per `Plan-Karel-Rust.md` §4
//! and `fixtures/rubrics/modalidades_v0.1.json`.
//!
//! Privacy by default: [`PrivacyPolicy::default`] disables storing personal
//! responses and enforces offline-only execution.

use karel_core::{CoreError, Limits, World};
use serde::{Deserialize, Serialize};

use crate::error::LessonError;
use crate::faro::{FARO_PATH_LEN, FaroDefect, FaroProgramId, run_faro_with_trace};

/// The four core pilot learning modalities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModalityKind {
    Predice,
    Construye,
    Audita,
    Refuta,
}

impl ModalityKind {
    pub const fn id(self) -> &'static str {
        match self {
            ModalityKind::Predice => "predice",
            ModalityKind::Construye => "construye",
            ModalityKind::Audita => "audita",
            ModalityKind::Refuta => "refuta",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            ModalityKind::Predice => "Predice",
            ModalityKind::Construye => "Construye",
            ModalityKind::Audita => "Audita",
            ModalityKind::Refuta => "Refuta",
        }
    }
}

/// Privacy settings applied to missions and rounds.
///
/// Defaults strictly to no personal data storage and offline-only operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivacyPolicy {
    pub store_personal_responses_by_default: bool,
    pub offline_only: bool,
}

impl Default for PrivacyPolicy {
    fn default() -> Self {
        Self {
            store_personal_responses_by_default: false,
            offline_only: true,
        }
    }
}

/// A selectable rule option presented inside a mission round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChallengeRule {
    pub id: String,
    pub label: String,
    pub include_last_cell: bool,
    pub description: String,
}

/// Reusable mission descriptor combining worlds, rules, and privacy policy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mission {
    pub id: String,
    pub title: String,
    pub description: String,
    pub world_width: u32,
    pub world_height: u32,
    #[serde(default)]
    pub privacy: PrivacyPolicy,
}

/// Expected answer specification for a round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpectedAnswer {
    PredictedBag(u32),
    PassingRuleId(String),
    AuditVerdict(AuditDecision),
    RefutationRequired {
        target_program: String,
        minimal_total_beepers: u32,
    },
}

/// A single playable round within a [`Mission`] (`Plan-Karel-Rust.md` §3).
///
/// Defines world, allowed rules/actions, hints, expected answer, and required
/// student evidence — without coupling to any UI framework or personal data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Round {
    pub id: String,
    pub mission_id: String,
    pub modality: ModalityKind,
    pub initial_world: World,
    pub allowed_rules: Vec<ChallengeRule>,
    pub hints: Vec<String>,
    pub expected_answer: ExpectedAnswer,
    pub required_evidence: Vec<String>,
    #[serde(default)]
    pub privacy: PrivacyPolicy,
}

/// Student submission for the `Predice` modality.
///
/// Functional criterion: answer must be locked BEFORE revealing execution output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PredictionSubmission {
    pub predicted_bag: u32,
    pub locked_before_run: bool,
    pub reviewed_defect_step: bool,
}

/// Evaluation outcome of a [`PredictionSubmission`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PredictionEvaluation {
    pub predicted_bag: u32,
    pub actual_bag: u32,
    pub is_exact_match: bool,
    pub delta: i64,
}

impl PredictionSubmission {
    /// Verifies that the prediction was locked before execution and compares it
    /// to the actual bag count produced by the engine.
    pub fn evaluate(&self, actual_bag: u32) -> Result<PredictionEvaluation, LessonError> {
        if !self.locked_before_run {
            return Err(LessonError::InvalidSubmission {
                reason: "prediction must be locked before revealing the execution result"
                    .to_owned(),
            });
        }
        Ok(PredictionEvaluation {
            predicted_bag: self.predicted_bag,
            actual_bag,
            is_exact_match: self.predicted_bag == actual_bag,
            delta: i64::from(self.predicted_bag) - i64::from(actual_bag),
        })
    }
}

/// Summary of running one unedited rule across a suite of maps (`Construye`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConstruyeEvaluation {
    pub selected_rule: FaroProgramId,
    pub include_last_cell: bool,
    pub maps_passed: usize,
    pub maps_total: usize,
    pub failed_map_ids: Vec<String>,
}

/// Evaluates the exact same unedited `FaroProgramId` across multiple named maps.
pub fn evaluate_construye_suite(
    program_id: FaroProgramId,
    named_maps: &[(&str, [u32; FARO_PATH_LEN])],
    limits: &Limits,
) -> Result<ConstruyeEvaluation, CoreError> {
    let mut maps_passed = 0usize;
    let mut failed_map_ids = Vec::new();
    for &(map_id, beepers) in named_maps {
        let report = run_faro_with_trace(program_id, beepers, limits)?;
        if report.evaluation.is_goal_met() {
            maps_passed += 1;
        } else {
            failed_map_ids.push(map_id.to_owned());
        }
    }
    Ok(ConstruyeEvaluation {
        selected_rule: program_id,
        include_last_cell: program_id.include_last_cell(),
        maps_passed,
        maps_total: named_maps.len(),
        failed_map_ids,
    })
}

/// Audit verdict options for the `Audita` modality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AuditDecision {
    /// `Apruebo`
    Approve,
    /// `Rechazo`
    Reject,
    /// `Faltan pruebas`
    NeedMoreEvidence,
}

impl AuditDecision {
    pub const fn spanish_label(self) -> &'static str {
        match self {
            AuditDecision::Approve => "Apruebo",
            AuditDecision::Reject => "Rechazo",
            AuditDecision::NeedMoreEvidence => "Faltan pruebas",
        }
    }
}

/// Student confidence rating for the `Audita` modality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConfidenceLevel {
    /// `Baja`
    Low,
    /// `Media`
    Medium,
    /// `Alta`
    High,
}

impl ConfidenceLevel {
    pub const fn spanish_label(self) -> &'static str {
        match self {
            ConfidenceLevel::Low => "Baja",
            ConfidenceLevel::Medium => "Media",
            ConfidenceLevel::High => "Alta",
        }
    }
}

/// Student submission for the `Audita` modality.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditSubmission {
    pub decision: AuditDecision,
    pub confidence: ConfidenceLevel,
    pub tests_executed: Vec<String>,
    pub justification: String,
}

impl AuditSubmission {
    /// Validates minimum test evidence and justification length constraints.
    pub fn validate(
        &self,
        min_tests: usize,
        max_justification_chars: usize,
    ) -> Result<(), LessonError> {
        if self.tests_executed.len() < min_tests {
            return Err(LessonError::InvalidSubmission {
                reason: format!(
                    "audit requires at least {min_tests} executed test(s), got {}",
                    self.tests_executed.len()
                ),
            });
        }
        let trimmed = self.justification.trim();
        if trimmed.is_empty() {
            return Err(LessonError::InvalidSubmission {
                reason: "audit justification cannot be empty".to_owned(),
            });
        }
        if trimmed.chars().count() > max_justification_chars {
            return Err(LessonError::InvalidSubmission {
                reason: format!("audit justification exceeds {max_justification_chars} characters"),
            });
        }
        Ok(())
    }
}

/// Domain constraints governing counterexample construction in `Refuta`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefutationConstraints {
    pub path_length: usize,
    pub allowed_beeper_values: Vec<u32>,
    pub require_non_empty: bool,
    pub minimal_total_beepers: Option<u32>,
}

impl RefutationConstraints {
    /// Default constraints for `Ruta del faro` from `modalidades_v0.1.json`.
    pub fn faro_default_for(program_id: FaroProgramId) -> Self {
        let minimal_total_beepers = match program_id {
            FaroProgramId::IfPickOne => Some(2),
            FaroProgramId::ClearAllExceptLast => Some(1),
            FaroProgramId::WhilePickAll => None,
        };
        Self {
            path_length: FARO_PATH_LEN,
            allowed_beeper_values: vec![0, 1, 2],
            require_non_empty: true,
            minimal_total_beepers,
        }
    }
}

/// Result of checking a proposed counterexample world in `Refuta`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefutationCheck {
    pub target_program: FaroProgramId,
    pub map_valid_within_constraints: bool,
    pub constraint_violations: Vec<String>,
    pub reproduces_failure: bool,
    pub total_beepers_used: u64,
    pub inconclusive: bool,
    pub is_minimal_counterexample: bool,
    pub first_defect: Option<FaroDefect>,
}

impl RefutationCheck {
    /// Verifies that `beepers` satisfies `constraints` and actually breaks
    /// `target_program` when executed by `karel_core`.
    pub fn verify_faro(
        target_program: FaroProgramId,
        beepers: [u32; FARO_PATH_LEN],
        constraints: &RefutationConstraints,
        limits: &Limits,
    ) -> Result<Self, CoreError> {
        let mut violations = Vec::new();
        if constraints.path_length != FARO_PATH_LEN {
            violations.push(format!(
                "expected path length {}, got {}",
                constraints.path_length, FARO_PATH_LEN
            ));
        }
        let total_beepers_used: u64 = beepers.into_iter().map(u64::from).sum();
        for (idx, &count) in beepers.iter().enumerate() {
            if !constraints.allowed_beeper_values.contains(&count) {
                violations.push(format!(
                    "cell {} has disallowed beeper count {count} (allowed: {:?})",
                    idx + 1,
                    constraints.allowed_beeper_values
                ));
            }
        }
        if constraints.require_non_empty && total_beepers_used == 0 {
            violations.push("counterexample map cannot be empty".to_owned());
        }

        let map_valid_within_constraints = violations.is_empty();
        if !map_valid_within_constraints {
            return Ok(Self {
                target_program,
                map_valid_within_constraints,
                constraint_violations: violations,
                reproduces_failure: false,
                total_beepers_used,
                inconclusive: false,
                is_minimal_counterexample: false,
                first_defect: None,
            });
        }
        let report = run_faro_with_trace(target_program, beepers, limits)?;
        let reproduces_failure = report.evaluation.is_unmet_goal();
        let inconclusive =
            report.evaluation.is_budget_exceeded() || report.evaluation.is_runtime_error();
        let is_minimal_counterexample = reproduces_failure
            && constraints
                .minimal_total_beepers
                .is_some_and(|min_total| total_beepers_used == u64::from(min_total));

        Ok(Self {
            target_program,
            map_valid_within_constraints,
            constraint_violations: violations,
            reproduces_failure,
            total_beepers_used,
            is_minimal_counterexample,
            inconclusive,
            first_defect: if reproduces_failure {
                report.first_defect
            } else {
                None
            },
        })
    }
}

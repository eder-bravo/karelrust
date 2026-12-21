//! Rule-based evaluation after deterministic competition runs.
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

use super::{Budget, Code, Report, Status};
use crate::{BeeperCount, Coord, Counters, Direction, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Counter {
    Instructions,
    Moves,
    Turns,
    Picks,
    Puts,
}

impl Counter {
    pub fn value(self, counters: &Counters) -> u64 {
        match self {
            Self::Instructions => counters.language_instructions,
            Self::Moves => counters.moves,
            Self::Turns => counters.turns,
            Self::Picks => counters.picks,
            Self::Puts => counters.puts,
        }
    }
}

/// Conditions applied when a stage finishes normally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Rule {
    Position { at: Coord },
    Direction { direction: Direction },
    ReturnToStart,
    Bag { count: BeeperCount },
    BeepersAt { at: Coord, count: BeeperCount },
    PreserveBeepers,
    CounterAtMost { counter: Counter, max: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Violation {
    Position {
        expected: Coord,
        actual: Coord,
    },
    Direction {
        expected: Direction,
        actual: Direction,
    },
    Bag {
        expected: BeeperCount,
        actual: BeeperCount,
    },
    Beepers {
        at: Coord,
        expected: BeeperCount,
        actual: BeeperCount,
    },
    Counter {
        counter: Counter,
        max: u64,
        actual: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StageResult {
    pub report: Report,
    pub violations: Vec<Violation>,
}

impl StageResult {
    pub fn passed(&self) -> bool {
        self.report.status == Status::Finished && self.violations.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Judgment {
    pub passed: bool,
    pub stages: Vec<StageResult>,
}

pub struct Stage<'a> {
    pub code: &'a Code,
    pub budget: Budget,
    pub rules: &'a [Rule],
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum JudgeError {
    #[error("provide at least one stage")]
    NoStages,
    #[error("stage {stage}, rule {rule}: {at} is outside the world")]
    InvalidCoordinate {
        stage: usize,
        rule: usize,
        at: Coord,
    },
}

/// Run fresh programs in order. Only the resulting world carries over.
/// A fault or failed rule ends judging after the offending stage.
pub fn judge(initial: &World, stages: &[Stage<'_>]) -> Result<Judgment, JudgeError> {
    evaluate(Cow::Borrowed(initial), stages)
}

/// Consume a disposable input (CLI, generated case). No initial clone
/// unless preservation needs both the original and the final beeper map.
pub fn judge_owned(initial: World, stages: &[Stage<'_>]) -> Result<Judgment, JudgeError> {
    evaluate(Cow::Owned(initial), stages)
}

fn evaluate(initial: Cow<'_, World>, stages: &[Stage<'_>]) -> Result<Judgment, JudgeError> {
    if stages.is_empty() {
        return Err(JudgeError::NoStages);
    }
    for (stage_index, stage) in stages.iter().enumerate() {
        for (rule_index, rule) in stage.rules.iter().enumerate() {
            if let Rule::Position { at } | Rule::BeepersAt { at, .. } = *rule
                && !initial.contains(at)
            {
                return Err(JudgeError::InvalidCoordinate {
                    stage: stage_index + 1,
                    rule: rule_index + 1,
                    at,
                });
            }
        }
    }
    let mut results: Vec<StageResult> = Vec::new();
    let mut first = Some(initial);
    for stage in stages {
        let before = match results.last() {
            Some(last) => Cow::Borrowed(&last.report.world),
            None => first.take().ok_or(JudgeError::NoStages)?,
        };
        let start = (before.karel_pos(), before.karel_dir());
        let (world, original) = if stage.rules.contains(&Rule::PreserveBeepers) {
            (before.as_ref().clone(), Some(before))
        } else {
            (before.into_owned(), None)
        };
        let report = stage.code.run(world, stage.budget);
        let mut violations = Vec::new();
        if report.status == Status::Finished {
            for rule in stage.rules {
                check(*rule, start, original.as_deref(), &report, &mut violations);
            }
        }
        let result = StageResult { report, violations };
        let passed = result.passed();
        results.push(result);
        if !passed {
            return Ok(Judgment {
                passed,
                stages: results,
            });
        }
    }
    Ok(Judgment {
        passed: true,
        stages: results,
    })
}

fn check(
    rule: Rule,
    start: (Coord, Direction),
    original: Option<&World>,
    report: &Report,
    violations: &mut Vec<Violation>,
) {
    let after = &report.world;
    let position = |expected| {
        let actual = after.karel_pos();
        (expected != actual).then_some(Violation::Position { expected, actual })
    };
    let direction = |expected| {
        let actual = after.karel_dir();
        (expected != actual).then_some(Violation::Direction { expected, actual })
    };
    let beepers = |at, expected| {
        let actual = after.all_beepers().get(&at).copied().unwrap_or_default();
        (expected != actual).then_some(Violation::Beepers {
            at,
            expected,
            actual,
        })
    };
    let violation = match rule {
        Rule::Position { at } => position(at),
        Rule::Direction {
            direction: expected,
        } => direction(expected),
        Rule::ReturnToStart => {
            violations.extend(position(start.0));
            direction(start.1)
        }
        Rule::Bag { count: expected } => {
            let actual = after.karel_bag();
            (expected != actual).then_some(Violation::Bag { expected, actual })
        }
        Rule::BeepersAt { at, count } => beepers(at, count),
        Rule::PreserveBeepers => first_changed_beepers(original.expect("preserved input"), after),
        Rule::CounterAtMost { counter, max } => {
            let actual = counter.value(&report.counters);
            (actual > max).then_some(Violation::Counter {
                counter,
                max,
                actual,
            })
        }
    };
    violations.extend(violation);
}

fn first_changed_beepers(before: &World, after: &World) -> Option<Violation> {
    let mut old = before.all_beepers().iter();
    let mut new = after.all_beepers().iter();
    loop {
        match (old.next(), new.next()) {
            (None, None) => return None,
            (a, b) if a == b => continue,
            (a, b) => {
                let at = *a.into_iter().chain(b).map(|(coord, _)| coord).min()?;
                let expected = before.all_beepers().get(&at).copied().unwrap_or_default();
                let actual = after.all_beepers().get(&at).copied().unwrap_or_default();
                return Some(Violation::Beepers {
                    at,
                    expected,
                    actual,
                });
            }
        }
    }
}

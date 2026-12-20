//! Iterative explicit-heap-stack virtual machine with a single transition function.
//!
//! Both [`run_fast`] and [`crate::session::Session::step_forward`] call the exact
//! same `transition_one` function, guaranteeing identical final worlds, counters,
//! and stop reasons.

use serde::{Deserialize, Serialize};

use crate::ast::{Cond, NodeId};
use crate::error::{BudgetExceeded, BudgetKind, RuntimeError, StopReason};
use crate::limits::{Counters, Limits};
use crate::validator::{CondIdx, FlatStmt, StmtIdx, ValidatedProgram};
use crate::world::{Coord, Direction, World};

/// Primitive action reported in a [`StepEvent::Action`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionKind {
    Moved,
    TurnedLeft,
    PickedBeeper,
    PutBeeper,
    TurnedOff,
}

/// Observable pedagogical event emitted by a single visible step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepEvent {
    Action {
        kind: ActionKind,
        node_id: Option<NodeId>,
        position: Coord,
        direction: Direction,
    },
    Branch {
        cond: Cond,
        result: bool,
        node_id: Option<NodeId>,
        position: Coord,
        direction: Direction,
    },
    RepeatStep {
        remaining_after: u32,
        node_id: Option<NodeId>,
        position: Coord,
        direction: Direction,
    },
    Halted {
        reason: StopReason,
        node_id: Option<NodeId>,
        position: Coord,
        direction: Direction,
    },
}

/// Execution lifecycle status of a [`VmState`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum VmStatus {
    Running,
    Finished(StopReason),
}

/// Explicit heap-allocated control-flow frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Frame {
    Exec {
        stmt: u32,
    },
    RootSeq {
        next_offset: u32,
    },
    Seq {
        start: u32,
        len: u32,
        next_offset: u32,
    },
    Repeat {
        node_id: Option<NodeId>,
        remaining: u32,
        body: u32,
    },
    While {
        node_id: Option<NodeId>,
        cond: u32,
        body: u32,
    },
}

/// Complete snapshotable execution state of the Karel VM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VmState {
    pub(crate) world: World,
    pub(crate) frames: Vec<Frame>,
    pub(crate) counters: Counters,
    pub(crate) status: VmStatus,
    pub(crate) last_event: Option<StepEvent>,
}

impl VmState {
    /// Initializes a fresh running VM state at the start of `program`.
    pub fn new(program: &ValidatedProgram, world: World) -> Self {
        let frames = if program.arena().root_children.is_empty() {
            Vec::new()
        } else {
            let mut frames = Vec::with_capacity(8);
            frames.push(Frame::RootSeq { next_offset: 0 });
            frames
        };
        Self {
            world,
            frames,
            counters: Counters::default(),
            status: VmStatus::Running,
            last_event: None,
        }
    }

    /// Returns the current world state.
    pub const fn world(&self) -> &World {
        &self.world
    }

    /// Returns the accumulated execution counters.
    pub const fn counters(&self) -> &Counters {
        &self.counters
    }

    /// Returns whether the VM is still running or why it stopped.
    pub const fn status(&self) -> &VmStatus {
        &self.status
    }

    /// Returns the most recent visible [`StepEvent`], if any.
    pub const fn last_event(&self) -> Option<&StepEvent> {
        self.last_event.as_ref()
    }

    /// Returns `true` if the VM has finished execution.
    pub const fn is_finished(&self) -> bool {
        matches!(self.status, VmStatus::Finished(_))
    }
}

/// Final outcome returned by [`run_fast`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunResult {
    pub world: World,
    pub counters: Counters,
    pub stop_reason: StopReason,
}

fn finish_with(state: &mut VmState, reason: StopReason, node_id: Option<NodeId>) -> StepEvent {
    let event = StepEvent::Halted {
        reason: reason.clone(),
        node_id,
        position: state.world.karel_pos(),
        direction: state.world.karel_dir(),
    };
    state.status = VmStatus::Finished(reason);
    event
}

fn check_budget(
    used: u64,
    limit: u64,
    kind: BudgetKind,
    state: &VmState,
    node_id: Option<NodeId>,
) -> Result<(), StopReason> {
    if used >= limit {
        Err(StopReason::BudgetExceeded(BudgetExceeded {
            kind,
            limit,
            used,
            position: state.world.karel_pos(),
            node_id,
        }))
    } else {
        Ok(())
    }
}

fn check_common_step_budgets(
    state: &VmState,
    limits: &Limits,
    node_id: Option<NodeId>,
) -> Result<(), StopReason> {
    check_budget(
        state.counters.language_instructions,
        limits.max_language_instructions,
        BudgetKind::LanguageInstructions,
        state,
        node_id,
    )?;
    check_budget(
        state.counters.pedagogical_steps,
        limits.max_pedagogical_steps,
        BudgetKind::PedagogicalSteps,
        state,
        node_id,
    )?;
    Ok(())
}

fn push_frame(
    state: &mut VmState,
    frame: Frame,
    limits: &Limits,
    node_id: Option<NodeId>,
) -> Result<(), StopReason> {
    if state.frames.len() >= limits.max_stack_depth {
        return Err(StopReason::BudgetExceeded(BudgetExceeded {
            kind: BudgetKind::StackDepth,
            limit: limits.max_stack_depth as u64,
            used: state.frames.len() as u64,
            position: state.world.karel_pos(),
            node_id,
        }));
    }
    state.frames.push(frame);
    Ok(())
}

/// Performs a VM transition. Fast execution may combine logically equivalent transitions.
///
/// Returns:
/// - A halt event at termination, including errors and exhausted budgets.
/// - A visible step when `EMIT` is set. The fast path skips building these
///   events, including reconstructing condition trees. Counters always advance
///   according to the same rules.
/// - `None` otherwise.
///
/// This is the **single transition function** powering both [`run_fast`] and
/// [`crate::session::Session::step_forward`].
pub(crate) fn transition_one<const EMIT: bool>(
    program: &ValidatedProgram,
    state: &mut VmState,
    limits: &Limits,
) -> Option<StepEvent> {
    if state.is_finished() {
        return None;
    }

    if let Err(reason) = check_budget(
        state.counters.internal_ops,
        limits.max_internal_ops,
        BudgetKind::InternalOps,
        state,
        None,
    ) {
        return Some(finish_with(state, reason, None));
    }
    state.counters.internal_ops = state.counters.internal_ops.saturating_add(1);

    let arena = program.arena();
    let Some(frame) = state.frames.last_mut() else {
        return Some(finish_with(state, StopReason::HaltedNormally, None));
    };
    match *frame {
        Frame::RootSeq { .. } | Frame::Seq { .. } => {
            let (offset, child) = match frame {
                Frame::RootSeq { next_offset } => {
                    let child = arena.root_children.get(*next_offset as usize).copied();
                    (next_offset, child)
                }
                Frame::Seq {
                    start,
                    len,
                    next_offset,
                } => {
                    let child = (*next_offset < *len)
                        .then(|| arena.seq_children[(*start + *next_offset) as usize]);
                    (next_offset, child)
                }
                _ => unreachable!(),
            };
            let Some(child) = child else {
                state.frames.pop();
                return None;
            };
            *offset += 1;
            // The initial root exists even with a zero stack limit.
            if limits.max_stack_depth == 0 {
                state.frames.pop();
            }
            // Inline the child's Exec transition only if both checks pass.
            // Otherwise take the regular path to preserve fault precedence.
            if !EMIT
                && state.frames.len() < limits.max_stack_depth
                && state.counters.internal_ops < limits.max_internal_ops
            {
                state.counters.internal_ops += 1;
                return exec_stmt::<false>(program, child, state, limits);
            }
            if let Err(reason) = push_frame(state, Frame::Exec { stmt: child.0 }, limits, None) {
                return Some(finish_with(state, reason, None));
            }
            None
        }
        Frame::Repeat {
            node_id,
            remaining,
            body,
        } => {
            state.frames.pop();
            if remaining == 0 {
                return None;
            }
            if let Err(reason) = check_common_step_budgets(state, limits, node_id) {
                return Some(finish_with(state, reason, node_id));
            }
            let next_remaining = remaining - 1;
            if next_remaining > 0
                && let Err(reason) = push_frame(
                    state,
                    Frame::Repeat {
                        node_id,
                        remaining: next_remaining,
                        body,
                    },
                    limits,
                    node_id,
                )
            {
                return Some(finish_with(state, reason, node_id));
            }
            if let Err(reason) = push_frame(state, Frame::Exec { stmt: body }, limits, node_id) {
                return Some(finish_with(state, reason, node_id));
            }
            state.counters.language_instructions =
                state.counters.language_instructions.saturating_add(1);
            state.counters.pedagogical_steps = state.counters.pedagogical_steps.saturating_add(1);
            EMIT.then(|| StepEvent::RepeatStep {
                remaining_after: next_remaining,
                node_id,
                position: state.world.karel_pos(),
                direction: state.world.karel_dir(),
            })
        }
        Frame::While {
            node_id,
            cond,
            body,
        } => {
            state.frames.pop();
            if let Err(reason) = check_common_step_budgets(state, limits, node_id) {
                return Some(finish_with(state, reason, node_id));
            }
            state.counters.language_instructions =
                state.counters.language_instructions.saturating_add(1);
            state.counters.pedagogical_steps = state.counters.pedagogical_steps.saturating_add(1);
            let cond_idx = CondIdx(cond);
            let result = arena.eval_cond(cond_idx, &state.world);
            if result {
                if let Err(reason) = push_frame(
                    state,
                    Frame::While {
                        node_id,
                        cond,
                        body,
                    },
                    limits,
                    node_id,
                ) {
                    return Some(finish_with(state, reason, node_id));
                }
                if let Err(reason) = push_frame(state, Frame::Exec { stmt: body }, limits, node_id)
                {
                    return Some(finish_with(state, reason, node_id));
                }
            }
            EMIT.then(|| StepEvent::Branch {
                cond: arena.materialize_cond(cond_idx),
                result,
                node_id,
                position: state.world.karel_pos(),
                direction: state.world.karel_dir(),
            })
        }
        Frame::Exec { stmt } => {
            state.frames.pop();
            exec_stmt::<EMIT>(program, StmtIdx(stmt), state, limits)
        }
    }
}

fn exec_stmt<const EMIT: bool>(
    program: &ValidatedProgram,
    stmt_idx: StmtIdx,
    state: &mut VmState,
    limits: &Limits,
) -> Option<StepEvent> {
    let arena = program.arena();
    match arena.stmts[stmt_idx.0 as usize] {
        FlatStmt::Move { node_id } => {
            if let Err(reason) = check_common_step_budgets(state, limits, node_id) {
                return Some(finish_with(state, reason, node_id));
            }
            if let Err(reason) = check_budget(
                state.counters.moves,
                limits.max_moves,
                BudgetKind::Moves,
                state,
                node_id,
            ) {
                return Some(finish_with(state, reason, node_id));
            }
            state.counters.language_instructions =
                state.counters.language_instructions.saturating_add(1);
            state.counters.pedagogical_steps = state.counters.pedagogical_steps.saturating_add(1);
            if let Err(kind) = state.world.try_move() {
                let err = RuntimeError {
                    kind,
                    position: state.world.karel_pos(),
                    direction: state.world.karel_dir(),
                    node_id,
                };
                return Some(finish_with(state, StopReason::RuntimeError(err), node_id));
            }
            state.counters.moves = state.counters.moves.saturating_add(1);
            EMIT.then(|| StepEvent::Action {
                kind: ActionKind::Moved,
                node_id,
                position: state.world.karel_pos(),
                direction: state.world.karel_dir(),
            })
        }
        FlatStmt::TurnLeft { node_id } => {
            if let Err(reason) = check_common_step_budgets(state, limits, node_id) {
                return Some(finish_with(state, reason, node_id));
            }
            if let Err(reason) = check_budget(
                state.counters.turns,
                limits.max_turns,
                BudgetKind::Turns,
                state,
                node_id,
            ) {
                return Some(finish_with(state, reason, node_id));
            }
            state.counters.language_instructions =
                state.counters.language_instructions.saturating_add(1);
            state.counters.pedagogical_steps = state.counters.pedagogical_steps.saturating_add(1);
            state.world.turn_left();
            state.counters.turns = state.counters.turns.saturating_add(1);
            EMIT.then(|| StepEvent::Action {
                kind: ActionKind::TurnedLeft,
                node_id,
                position: state.world.karel_pos(),
                direction: state.world.karel_dir(),
            })
        }
        FlatStmt::PickBeeper { node_id } => {
            if let Err(reason) = check_common_step_budgets(state, limits, node_id) {
                return Some(finish_with(state, reason, node_id));
            }
            if let Err(reason) = check_budget(
                state.counters.picks,
                limits.max_picks,
                BudgetKind::Picks,
                state,
                node_id,
            ) {
                return Some(finish_with(state, reason, node_id));
            }
            state.counters.language_instructions =
                state.counters.language_instructions.saturating_add(1);
            state.counters.pedagogical_steps = state.counters.pedagogical_steps.saturating_add(1);
            let action = if EMIT {
                state.world.try_pick_beeper()
            } else {
                state.world.transfer(true, u32::MAX)
            };
            if let Err(kind) = action {
                let err = RuntimeError {
                    kind,
                    position: state.world.karel_pos(),
                    direction: state.world.karel_dir(),
                    node_id,
                };
                return Some(finish_with(state, StopReason::RuntimeError(err), node_id));
            }
            state.counters.picks = state.counters.picks.saturating_add(1);
            EMIT.then(|| StepEvent::Action {
                kind: ActionKind::PickedBeeper,
                node_id,
                position: state.world.karel_pos(),
                direction: state.world.karel_dir(),
            })
        }
        FlatStmt::PutBeeper { node_id } => {
            if let Err(reason) = check_common_step_budgets(state, limits, node_id) {
                return Some(finish_with(state, reason, node_id));
            }
            if let Err(reason) = check_budget(
                state.counters.puts,
                limits.max_puts,
                BudgetKind::Puts,
                state,
                node_id,
            ) {
                return Some(finish_with(state, reason, node_id));
            }
            state.counters.language_instructions =
                state.counters.language_instructions.saturating_add(1);
            state.counters.pedagogical_steps = state.counters.pedagogical_steps.saturating_add(1);
            let action = if EMIT {
                state.world.try_put_beeper()
            } else {
                state.world.transfer(false, u32::MAX)
            };
            if let Err(kind) = action {
                let err = RuntimeError {
                    kind,
                    position: state.world.karel_pos(),
                    direction: state.world.karel_dir(),
                    node_id,
                };
                return Some(finish_with(state, StopReason::RuntimeError(err), node_id));
            }
            state.counters.puts = state.counters.puts.saturating_add(1);
            EMIT.then(|| StepEvent::Action {
                kind: ActionKind::PutBeeper,
                node_id,
                position: state.world.karel_pos(),
                direction: state.world.karel_dir(),
            })
        }
        FlatStmt::TurnOff { node_id } => {
            if let Err(reason) = check_common_step_budgets(state, limits, node_id) {
                return Some(finish_with(state, reason, node_id));
            }
            state.counters.language_instructions =
                state.counters.language_instructions.saturating_add(1);
            state.counters.pedagogical_steps = state.counters.pedagogical_steps.saturating_add(1);
            state.frames.clear();
            Some(finish_with(state, StopReason::HaltedNormally, node_id))
        }
        FlatStmt::Sequence {
            node_id,
            children_start,
            children_len,
        } => {
            if children_len > 0
                && let Err(reason) = push_frame(
                    state,
                    Frame::Seq {
                        start: children_start,
                        len: children_len,
                        next_offset: 0,
                    },
                    limits,
                    node_id,
                )
            {
                return Some(finish_with(state, reason, node_id));
            }
            None
        }
        FlatStmt::If {
            node_id,
            cond,
            then_branch,
        } => {
            if let Err(reason) = check_common_step_budgets(state, limits, node_id) {
                return Some(finish_with(state, reason, node_id));
            }
            state.counters.language_instructions =
                state.counters.language_instructions.saturating_add(1);
            state.counters.pedagogical_steps = state.counters.pedagogical_steps.saturating_add(1);
            let result = arena.eval_cond(cond, &state.world);
            if result
                && let Err(reason) = push_frame(
                    state,
                    Frame::Exec {
                        stmt: then_branch.0,
                    },
                    limits,
                    node_id,
                )
            {
                return Some(finish_with(state, reason, node_id));
            }
            EMIT.then(|| StepEvent::Branch {
                cond: arena.materialize_cond(cond),
                result,
                node_id,
                position: state.world.karel_pos(),
                direction: state.world.karel_dir(),
            })
        }
        FlatStmt::IfElse {
            node_id,
            cond,
            then_branch,
            else_branch,
        } => {
            if let Err(reason) = check_common_step_budgets(state, limits, node_id) {
                return Some(finish_with(state, reason, node_id));
            }
            state.counters.language_instructions =
                state.counters.language_instructions.saturating_add(1);
            state.counters.pedagogical_steps = state.counters.pedagogical_steps.saturating_add(1);
            let result = arena.eval_cond(cond, &state.world);
            let target = if result { then_branch } else { else_branch };
            if let Err(reason) = push_frame(state, Frame::Exec { stmt: target.0 }, limits, node_id)
            {
                return Some(finish_with(state, reason, node_id));
            }
            EMIT.then(|| StepEvent::Branch {
                cond: arena.materialize_cond(cond),
                result,
                node_id,
                position: state.world.karel_pos(),
                direction: state.world.karel_dir(),
            })
        }
        FlatStmt::Repeat {
            node_id,
            count,
            body,
        } => {
            // A pure turn loop is a rotation modulo four. Charge both the
            // Repeat and Exec transitions. Fall through at every tight limit
            // so a failure still reports its exact node, counters and state.
            if !EMIT
                && count > 1
                && let Some((turns, ops, depth)) = turn_cost(program, body, count)
            {
                let steps = turns + u64::from(count);
                let c = &mut state.counters;
                if limits.max_stack_depth.saturating_sub(state.frames.len()) >= depth
                    && limits.max_internal_ops.saturating_sub(c.internal_ops) >= ops
                    && limits
                        .max_language_instructions
                        .saturating_sub(c.language_instructions)
                        >= steps
                    && limits
                        .max_pedagogical_steps
                        .saturating_sub(c.pedagogical_steps)
                        >= steps
                    && limits.max_turns.saturating_sub(c.turns) >= turns
                {
                    c.internal_ops += ops;
                    c.language_instructions += steps;
                    c.pedagogical_steps += steps;
                    c.turns += turns;
                    for _ in 0..turns % 4 {
                        state.world.turn_left();
                    }
                    return None;
                }
            }
            if count > 0
                && let Err(reason) = push_frame(
                    state,
                    Frame::Repeat {
                        node_id,
                        remaining: count,
                        body: body.0,
                    },
                    limits,
                    node_id,
                )
            {
                return Some(finish_with(state, reason, node_id));
            }
            None
        }
        FlatStmt::While {
            node_id,
            cond,
            body,
        } => {
            if let Err(reason) = push_frame(
                state,
                Frame::While {
                    node_id,
                    cond: cond.0,
                    body: body.0,
                },
                limits,
                node_id,
            ) {
                return Some(finish_with(state, reason, node_id));
            }
            None
        }
    }
}

/// Runs `program` from `initial_world` to completion without retaining step history.
///
/// Powered by the exact same `transition_one` function used by interactive sessions.
pub fn run_fast(program: &ValidatedProgram, initial_world: World, limits: &Limits) -> RunResult {
    run::<false>(program, initial_world, limits, |_| {})
}

/// Observe visible events without exposing mutable VM frames to a different program.
pub fn run_observed(
    program: &ValidatedProgram,
    initial_world: World,
    limits: &Limits,
    observe: impl FnMut(&StepEvent),
) -> RunResult {
    run::<true>(program, initial_world, limits, observe)
}

fn run<const EMIT: bool>(
    program: &ValidatedProgram,
    initial_world: World,
    limits: &Limits,
    mut observe: impl FnMut(&StepEvent),
) -> RunResult {
    let mut state = VmState::new(program, initial_world);
    while !state.is_finished() {
        if let Some(event) = transition_one::<EMIT>(program, &mut state, limits) {
            observe(&event);
        }
    }
    state.world.flush_cell();
    let stop_reason = match state.status {
        VmStatus::Finished(reason) => reason,
        VmStatus::Running => StopReason::HaltedNormally,
    };
    RunResult {
        world: state.world,
        counters: state.counters,
        stop_reason,
    }
}

// A wrapped body adds Exec(Sequence), a Seq transition per child and a
// final Seq pop. An extra frame is live while a child is executing.
fn turn_cost(program: &ValidatedProgram, body: StmtIdx, count: u32) -> Option<(u64, u64, usize)> {
    let arena = program.arena();
    let n = u64::from(count);
    match arena.stmts[body.0 as usize] {
        FlatStmt::TurnLeft { .. } => Some((n, 2 * n, 2)),
        FlatStmt::Sequence {
            children_start,
            children_len,
            ..
        } if children_len > 0 => {
            let children = &arena.seq_children
                [children_start as usize..(children_start + children_len) as usize];
            if !children
                .iter()
                .all(|i| matches!(arena.stmts[i.0 as usize], FlatStmt::TurnLeft { .. }))
            {
                return None;
            }
            let k = u64::from(children_len);
            Some((n * k, n.checked_mul(3 + 2 * k)?, 3))
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "../tests/internal/vm.rs"]
mod acceptance;

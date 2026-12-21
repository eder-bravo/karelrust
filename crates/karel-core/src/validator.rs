//! Iterative static validation and flattening into a pointer-free arena.
//!
//! Validation runs entirely iteratively on an explicit heap stack so deeply
//! nested untrusted ASTs fail cleanly with [`ValidationError`] instead of
//! overflowing the call stack.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ast::{Cond, NodeId, Program, Stmt};
use crate::error::ValidationError;
use crate::world::World;

/// Configurable limits enforced during static program validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidatorConfig {
    /// Maximum allowed statement nesting depth (top-level statements have depth 1).
    pub max_nesting_depth: usize,
    /// Maximum allowed boolean condition nesting depth (atoms have depth 1, hard ceiling 256).
    pub max_condition_depth: usize,
    /// Maximum total number of AST statement nodes.
    pub max_nodes: usize,
    /// Maximum allowed static `Repeat` count.
    pub max_repeat_count: u32,
    /// Whether `Repeat { count: 0, .. }` is accepted as a no-op.
    pub allow_zero_repeat: bool,
}

impl Default for ValidatorConfig {
    fn default() -> Self {
        Self {
            max_nesting_depth: 16,
            max_condition_depth: 16,
            max_nodes: 4_096,
            max_repeat_count: 1_000,
            allow_zero_repeat: true,
        }
    }
}

/// Summary statistics gathered during static validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramStats {
    pub node_count: usize,
    pub max_nesting_depth: usize,
    pub max_condition_depth: usize,
}

/// Index into a flat statement arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StmtIdx(pub(crate) u32);

/// Index into a flat condition arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CondIdx(pub(crate) u32);

/// Flat statement node referencing children by arena indices.
#[derive(Debug, Clone)]
pub(crate) enum FlatStmt {
    Move {
        node_id: Option<NodeId>,
    },
    TurnLeft {
        node_id: Option<NodeId>,
    },
    PickBeeper {
        node_id: Option<NodeId>,
    },
    PutBeeper {
        node_id: Option<NodeId>,
    },
    TurnOff {
        node_id: Option<NodeId>,
    },
    Sequence {
        node_id: Option<NodeId>,
        children_start: u32,
        children_len: u32,
        turns_only: bool,
    },
    If {
        node_id: Option<NodeId>,
        cond: CondIdx,
        then_branch: StmtIdx,
    },
    IfElse {
        node_id: Option<NodeId>,
        cond: CondIdx,
        then_branch: StmtIdx,
        else_branch: StmtIdx,
    },
    Repeat {
        node_id: Option<NodeId>,
        count: u32,
        body: StmtIdx,
    },
    While {
        node_id: Option<NodeId>,
        cond: CondIdx,
        body: StmtIdx,
    },
}

/// Flat boolean condition node referencing sub-expressions by arena indices.
#[derive(Debug, Clone)]
pub(crate) enum FlatCond {
    FrontIsClear,
    FrontIsBlocked,
    LeftIsClear,
    LeftIsBlocked,
    RightIsClear,
    RightIsBlocked,
    NextToBeeper,
    NotNextToBeeper,
    AnyBeepersInBeeperBag,
    NoBeepersInBeeperBag,
    FacingNorth,
    FacingEast,
    FacingSouth,
    FacingWest,
    NotFacingNorth,
    NotFacingEast,
    NotFacingSouth,
    NotFacingWest,
    Not(CondIdx),
    And(CondIdx, CondIdx),
    Or(CondIdx, CondIdx),
}

/// Flat, immutable, pointer-free representation used by the VM.
#[derive(Debug)]
pub(crate) struct CompiledArena {
    pub(crate) stmts: Vec<FlatStmt>,
    pub(crate) seq_children: Vec<StmtIdx>,
    pub(crate) root_children: Vec<StmtIdx>,
    pub(crate) conds: Vec<FlatCond>,
}

impl CompiledArena {
    /// Iteratively evaluates a compiled boolean condition against `world`.
    ///
    /// Uses explicit short-circuiting matching standard `&&` / `||` semantics.
    pub(crate) fn eval_cond(&self, root: CondIdx, world: &World) -> bool {
        enum EvalFrame {
            Eval(CondIdx),
            FinishNot,
            FinishAnd(CondIdx),
            FinishOr(CondIdx),
        }

        // A single sensor needs no heap stack. Allocate only for compound conditions.
        let mut frame = EvalFrame::Eval(root);
        let mut stack = Vec::new();
        let mut last = false;

        loop {
            match frame {
                EvalFrame::Eval(idx) => match self.conds[idx.0 as usize] {
                    FlatCond::FrontIsClear => last = world.classic_sensor(0),
                    FlatCond::FrontIsBlocked => last = world.classic_sensor(1),
                    FlatCond::LeftIsClear => last = world.classic_sensor(2),
                    FlatCond::LeftIsBlocked => last = world.classic_sensor(3),
                    FlatCond::RightIsClear => last = world.classic_sensor(4),
                    FlatCond::RightIsBlocked => last = world.classic_sensor(5),
                    FlatCond::NextToBeeper => last = world.classic_sensor(6),
                    FlatCond::NotNextToBeeper => last = world.classic_sensor(7),
                    FlatCond::AnyBeepersInBeeperBag => last = world.classic_sensor(8),
                    FlatCond::NoBeepersInBeeperBag => last = world.classic_sensor(9),
                    FlatCond::FacingNorth => last = world.classic_sensor(10),
                    FlatCond::FacingSouth => last = world.classic_sensor(11),
                    FlatCond::FacingEast => last = world.classic_sensor(12),
                    FlatCond::FacingWest => last = world.classic_sensor(13),
                    FlatCond::NotFacingNorth => last = world.classic_sensor(14),
                    FlatCond::NotFacingSouth => last = world.classic_sensor(15),
                    FlatCond::NotFacingEast => last = world.classic_sensor(16),
                    FlatCond::NotFacingWest => last = world.classic_sensor(17),
                    FlatCond::Not(inner) => {
                        stack.push(EvalFrame::FinishNot);
                        stack.push(EvalFrame::Eval(inner));
                    }
                    FlatCond::And(left, right) => {
                        stack.push(EvalFrame::FinishAnd(right));
                        stack.push(EvalFrame::Eval(left));
                    }
                    FlatCond::Or(left, right) => {
                        stack.push(EvalFrame::FinishOr(right));
                        stack.push(EvalFrame::Eval(left));
                    }
                },
                EvalFrame::FinishNot => {
                    last = !last;
                }
                EvalFrame::FinishAnd(right) => {
                    if last {
                        stack.push(EvalFrame::Eval(right));
                    }
                }
                EvalFrame::FinishOr(right) => {
                    if !last {
                        stack.push(EvalFrame::Eval(right));
                    }
                }
            }
            let Some(next) = stack.pop() else { return last };
            frame = next;
        }
    }

    /// Reconstructs the [`Cond`] AST for diagnostic/UI events (depth is bounded).
    pub(crate) fn materialize_cond(&self, root: CondIdx) -> Cond {
        enum Build {
            Visit(CondIdx),
            Not,
            And,
            Or,
        }

        let mut work = vec![Build::Visit(root)];
        let mut out: Vec<Cond> = Vec::new();

        while let Some(item) = work.pop() {
            match item {
                Build::Visit(idx) => match self.conds[idx.0 as usize] {
                    FlatCond::FrontIsClear => out.push(Cond::FrontIsClear),
                    FlatCond::FrontIsBlocked => out.push(Cond::FrontIsBlocked),
                    FlatCond::LeftIsClear => out.push(Cond::LeftIsClear),
                    FlatCond::LeftIsBlocked => out.push(Cond::LeftIsBlocked),
                    FlatCond::RightIsClear => out.push(Cond::RightIsClear),
                    FlatCond::RightIsBlocked => out.push(Cond::RightIsBlocked),
                    FlatCond::NextToBeeper => out.push(Cond::NextToBeeper),
                    FlatCond::NotNextToBeeper => out.push(Cond::NotNextToBeeper),
                    FlatCond::AnyBeepersInBeeperBag => out.push(Cond::AnyBeepersInBeeperBag),
                    FlatCond::NoBeepersInBeeperBag => out.push(Cond::NoBeepersInBeeperBag),
                    FlatCond::FacingNorth => out.push(Cond::FacingNorth),
                    FlatCond::FacingEast => out.push(Cond::FacingEast),
                    FlatCond::FacingSouth => out.push(Cond::FacingSouth),
                    FlatCond::FacingWest => out.push(Cond::FacingWest),
                    FlatCond::NotFacingNorth => out.push(Cond::NotFacingNorth),
                    FlatCond::NotFacingEast => out.push(Cond::NotFacingEast),
                    FlatCond::NotFacingSouth => out.push(Cond::NotFacingSouth),
                    FlatCond::NotFacingWest => out.push(Cond::NotFacingWest),
                    FlatCond::Not(inner) => {
                        work.push(Build::Not);
                        work.push(Build::Visit(inner));
                    }
                    FlatCond::And(left, right) => {
                        work.push(Build::And);
                        work.push(Build::Visit(right));
                        work.push(Build::Visit(left));
                    }
                    FlatCond::Or(left, right) => {
                        work.push(Build::Or);
                        work.push(Build::Visit(right));
                        work.push(Build::Visit(left));
                    }
                },
                Build::Not => {
                    if let Some(inner) = out.pop() {
                        out.push(!inner);
                    }
                }
                Build::And => {
                    if let (Some(right), Some(left)) = (out.pop(), out.pop()) {
                        out.push(Cond::and(left, right));
                    }
                }
                Build::Or => {
                    if let (Some(right), Some(left)) = (out.pop(), out.pop()) {
                        out.push(Cond::or(left, right));
                    }
                }
            }
        }

        out.pop().unwrap_or(Cond::FrontIsClear)
    }
}

/// Validated, cheaply cloneable Karel program ready for VM execution.
///
/// Can only be constructed via [`validate_program`] or [`ValidatedProgram::new`].
#[derive(Debug, Clone)]
pub struct ValidatedProgram {
    inner: Arc<ValidatedInner>,
}

#[derive(Debug)]
struct ValidatedInner {
    program: crate::discard::OwnedProgram,
    arena: CompiledArena,
    stats: ProgramStats,
}

impl ValidatedProgram {
    /// Validates `program` using [`ValidatorConfig::default`].
    pub fn new(program: Program) -> Result<Self, ValidationError> {
        validate_program(program, ValidatorConfig::default())
    }

    /// Returns the original validated [`Program`] AST.
    pub fn program(&self) -> &Program {
        &self.inner.program.0
    }

    /// Returns static metrics collected during validation.
    pub fn stats(&self) -> ProgramStats {
        self.inner.stats
    }

    pub(crate) fn arena(&self) -> &CompiledArena {
        &self.inner.arena
    }
}

/// Iteratively validates `program` and flattens it into a [`ValidatedProgram`].
pub fn validate_program(
    program: Program,
    config: ValidatorConfig,
) -> Result<ValidatedProgram, ValidationError> {
    let program = crate::discard::OwnedProgram(program);
    // Branch events contain an owned Cond, including recursive clone/drop.
    let config = ValidatorConfig {
        max_condition_depth: config.max_condition_depth.min(256),
        ..config
    };
    let mut arena = CompiledArena {
        stmts: Vec::new(),
        seq_children: Vec::new(),
        root_children: Vec::new(),
        conds: Vec::new(),
    };
    let mut seen_ids = BTreeSet::new();
    let mut max_nesting_depth: usize = 0;
    let mut max_cond_depth: usize = 0;
    let mut node_count: usize = 0;

    // Work item representing a statement to validate and compile iteratively.
    struct StmtTask<'a> {
        stmt: &'a Stmt,
        depth: usize,
        slot: StmtSlot,
    }

    // Where to store the resulting `StmtIdx` once compiled.
    #[derive(Clone, Copy)]
    enum StmtSlot {
        Root(usize),
        SeqChild(usize),
        IfThen(StmtIdx),
        IfElseThen(StmtIdx),
        IfElseElse(StmtIdx),
        RepeatBody(StmtIdx),
        WhileBody(StmtIdx),
    }

    check_index(program.0.body.len(), None)?;
    let mut root_children = vec![StmtIdx(0); program.0.body.len()];
    let mut stack: Vec<StmtTask<'_>> = Vec::new();
    for (i, stmt) in program.0.body.iter().enumerate().rev() {
        stack.push(StmtTask {
            stmt,
            depth: 1,
            slot: StmtSlot::Root(i),
        });
    }

    let assign_slot = |arena: &mut CompiledArena,
                       root_children: &mut [StmtIdx],
                       slot: StmtSlot,
                       idx: StmtIdx| {
        match slot {
            StmtSlot::Root(i) => root_children[i] = idx,
            StmtSlot::SeqChild(pos) => arena.seq_children[pos] = idx,
            StmtSlot::IfThen(parent) => {
                if let FlatStmt::If { then_branch, .. } = &mut arena.stmts[parent.0 as usize] {
                    *then_branch = idx;
                }
            }
            StmtSlot::IfElseThen(parent) => {
                if let FlatStmt::IfElse { then_branch, .. } = &mut arena.stmts[parent.0 as usize] {
                    *then_branch = idx;
                }
            }
            StmtSlot::IfElseElse(parent) => {
                if let FlatStmt::IfElse { else_branch, .. } = &mut arena.stmts[parent.0 as usize] {
                    *else_branch = idx;
                }
            }
            StmtSlot::RepeatBody(parent) => {
                if let FlatStmt::Repeat { body, .. } = &mut arena.stmts[parent.0 as usize] {
                    *body = idx;
                }
            }
            StmtSlot::WhileBody(parent) => {
                if let FlatStmt::While { body, .. } = &mut arena.stmts[parent.0 as usize] {
                    *body = idx;
                }
            }
        }
    };

    while let Some(StmtTask { stmt, depth, slot }) = stack.pop() {
        let node_id = stmt.node_id();
        if depth > config.max_nesting_depth {
            return Err(ValidationError::NestingDepthExceeded {
                depth,
                max: config.max_nesting_depth,
                node_id,
            });
        }
        node_count = node_count.saturating_add(1);
        if node_count > config.max_nodes {
            return Err(ValidationError::ProgramTooLarge {
                nodes: node_count,
                max: config.max_nodes,
                node_id,
            });
        }
        if depth > max_nesting_depth {
            max_nesting_depth = depth;
        }
        if let Some(id) = node_id
            && !seen_ids.insert(id)
        {
            return Err(ValidationError::DuplicateNodeId { node_id: id });
        }

        let idx = StmtIdx(check_index(arena.stmts.len(), node_id)?);
        match stmt {
            Stmt::Move { node_id } => {
                arena.stmts.push(FlatStmt::Move { node_id: *node_id });
            }
            Stmt::TurnLeft { node_id } => {
                arena.stmts.push(FlatStmt::TurnLeft { node_id: *node_id });
            }
            Stmt::PickBeeper { node_id } => {
                arena.stmts.push(FlatStmt::PickBeeper { node_id: *node_id });
            }
            Stmt::PutBeeper { node_id } => {
                arena.stmts.push(FlatStmt::PutBeeper { node_id: *node_id });
            }
            Stmt::TurnOff { node_id } => {
                arena.stmts.push(FlatStmt::TurnOff { node_id: *node_id });
            }
            Stmt::Sequence { node_id, body } => {
                let start = arena.seq_children.len();
                let len = body.len();
                check_index(start.saturating_add(len), *node_id)?;
                arena.seq_children.resize(start + len, StmtIdx(0));
                arena.stmts.push(FlatStmt::Sequence {
                    node_id: *node_id,
                    children_start: start as u32,
                    children_len: len as u32,
                    turns_only: body
                        .iter()
                        .all(|stmt| matches!(stmt, Stmt::TurnLeft { .. })),
                });
                for (offset, child) in body.iter().enumerate().rev() {
                    stack.push(StmtTask {
                        stmt: child,
                        depth: depth + 1,
                        slot: StmtSlot::SeqChild(start + offset),
                    });
                }
            }
            Stmt::If {
                node_id,
                cond,
                then_branch,
            } => {
                let cond_idx = compile_cond(
                    cond,
                    &mut arena,
                    config.max_condition_depth,
                    *node_id,
                    &mut max_cond_depth,
                )?;
                arena.stmts.push(FlatStmt::If {
                    node_id: *node_id,
                    cond: cond_idx,
                    then_branch: StmtIdx(0),
                });
                stack.push(StmtTask {
                    stmt: then_branch,
                    depth: depth + 1,
                    slot: StmtSlot::IfThen(idx),
                });
            }
            Stmt::IfElse {
                node_id,
                cond,
                then_branch,
                else_branch,
            } => {
                let cond_idx = compile_cond(
                    cond,
                    &mut arena,
                    config.max_condition_depth,
                    *node_id,
                    &mut max_cond_depth,
                )?;
                arena.stmts.push(FlatStmt::IfElse {
                    node_id: *node_id,
                    cond: cond_idx,
                    then_branch: StmtIdx(0),
                    else_branch: StmtIdx(0),
                });
                stack.push(StmtTask {
                    stmt: else_branch,
                    depth: depth + 1,
                    slot: StmtSlot::IfElseElse(idx),
                });
                stack.push(StmtTask {
                    stmt: then_branch,
                    depth: depth + 1,
                    slot: StmtSlot::IfElseThen(idx),
                });
            }
            Stmt::Repeat {
                node_id,
                count,
                body,
            } => {
                if *count > config.max_repeat_count || (*count == 0 && !config.allow_zero_repeat) {
                    return Err(ValidationError::InvalidRepeatCount {
                        count: *count,
                        max: config.max_repeat_count,
                        allow_zero: config.allow_zero_repeat,
                        node_id: *node_id,
                    });
                }
                arena.stmts.push(FlatStmt::Repeat {
                    node_id: *node_id,
                    count: *count,
                    body: StmtIdx(0),
                });
                stack.push(StmtTask {
                    stmt: body,
                    depth: depth + 1,
                    slot: StmtSlot::RepeatBody(idx),
                });
            }
            Stmt::While {
                node_id,
                cond,
                body,
            } => {
                let cond_idx = compile_cond(
                    cond,
                    &mut arena,
                    config.max_condition_depth,
                    *node_id,
                    &mut max_cond_depth,
                )?;
                arena.stmts.push(FlatStmt::While {
                    node_id: *node_id,
                    cond: cond_idx,
                    body: StmtIdx(0),
                });
                stack.push(StmtTask {
                    stmt: body,
                    depth: depth + 1,
                    slot: StmtSlot::WhileBody(idx),
                });
            }
        }
        assign_slot(&mut arena, &mut root_children, slot, idx);
    }

    arena.root_children = root_children;

    Ok(ValidatedProgram {
        inner: Arc::new(ValidatedInner {
            program,
            arena,
            stats: ProgramStats {
                node_count,
                max_nesting_depth,
                max_condition_depth: max_cond_depth,
            },
        }),
    })
}

fn compile_cond(
    root: &Cond,
    arena: &mut CompiledArena,
    max_depth: usize,
    node_id: Option<NodeId>,
    max_seen: &mut usize,
) -> Result<CondIdx, ValidationError> {
    #[derive(Clone, Copy)]
    enum CondSlot {
        Root,
        NotInner(CondIdx),
        BinLeft(CondIdx),
        BinRight(CondIdx),
    }

    let mut root_idx = CondIdx(0);
    let mut stack: Vec<(&Cond, usize, CondSlot)> = vec![(root, 1, CondSlot::Root)];

    while let Some((cond, depth, slot)) = stack.pop() {
        if depth > max_depth {
            return Err(ValidationError::ConditionDepthExceeded {
                depth,
                max: max_depth,
                node_id,
            });
        }
        if depth > *max_seen {
            *max_seen = depth;
        }

        let idx = CondIdx(check_index(arena.conds.len(), node_id)?);
        match cond {
            Cond::FrontIsClear => arena.conds.push(FlatCond::FrontIsClear),
            Cond::FrontIsBlocked => arena.conds.push(FlatCond::FrontIsBlocked),
            Cond::LeftIsClear => arena.conds.push(FlatCond::LeftIsClear),
            Cond::LeftIsBlocked => arena.conds.push(FlatCond::LeftIsBlocked),
            Cond::RightIsClear => arena.conds.push(FlatCond::RightIsClear),
            Cond::RightIsBlocked => arena.conds.push(FlatCond::RightIsBlocked),
            Cond::NextToBeeper => arena.conds.push(FlatCond::NextToBeeper),
            Cond::NotNextToBeeper => arena.conds.push(FlatCond::NotNextToBeeper),
            Cond::AnyBeepersInBeeperBag => arena.conds.push(FlatCond::AnyBeepersInBeeperBag),
            Cond::NoBeepersInBeeperBag => arena.conds.push(FlatCond::NoBeepersInBeeperBag),
            Cond::FacingNorth => arena.conds.push(FlatCond::FacingNorth),
            Cond::FacingEast => arena.conds.push(FlatCond::FacingEast),
            Cond::FacingSouth => arena.conds.push(FlatCond::FacingSouth),
            Cond::FacingWest => arena.conds.push(FlatCond::FacingWest),
            Cond::NotFacingNorth => arena.conds.push(FlatCond::NotFacingNorth),
            Cond::NotFacingEast => arena.conds.push(FlatCond::NotFacingEast),
            Cond::NotFacingSouth => arena.conds.push(FlatCond::NotFacingSouth),
            Cond::NotFacingWest => arena.conds.push(FlatCond::NotFacingWest),
            Cond::Not(inner) => {
                arena.conds.push(FlatCond::Not(CondIdx(0)));
                stack.push((inner, depth + 1, CondSlot::NotInner(idx)));
            }
            Cond::And(left, right) => {
                arena.conds.push(FlatCond::And(CondIdx(0), CondIdx(0)));
                stack.push((right, depth + 1, CondSlot::BinRight(idx)));
                stack.push((left, depth + 1, CondSlot::BinLeft(idx)));
            }
            Cond::Or(left, right) => {
                arena.conds.push(FlatCond::Or(CondIdx(0), CondIdx(0)));
                stack.push((right, depth + 1, CondSlot::BinRight(idx)));
                stack.push((left, depth + 1, CondSlot::BinLeft(idx)));
            }
        }

        match slot {
            CondSlot::Root => root_idx = idx,
            CondSlot::NotInner(parent) => {
                if let FlatCond::Not(inner) = &mut arena.conds[parent.0 as usize] {
                    *inner = idx;
                }
            }
            CondSlot::BinLeft(parent) => match &mut arena.conds[parent.0 as usize] {
                FlatCond::And(left, _) | FlatCond::Or(left, _) => *left = idx,
                _ => {}
            },
            CondSlot::BinRight(parent) => match &mut arena.conds[parent.0 as usize] {
                FlatCond::And(_, right) | FlatCond::Or(_, right) => *right = idx,
                _ => {}
            },
        }
    }

    Ok(root_idx)
}

fn check_index(nodes: usize, node_id: Option<NodeId>) -> Result<u32, ValidationError> {
    u32::try_from(nodes).map_err(|_| ValidationError::ProgramTooLarge {
        nodes,
        max: u32::MAX as usize,
        node_id,
    })
}

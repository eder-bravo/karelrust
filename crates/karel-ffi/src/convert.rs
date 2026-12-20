//! Conversions between `karel_core` types and flat UniFFI DTOs.

use karel_core::{
    ActionKind, BeeperCount, BudgetExceeded, BudgetKind, Cond, Coord, CoreError, Counters,
    Direction, Limits, NodeId, RuntimeError, RuntimeErrorKind, Session, StepEvent, StopReason,
    ValidationError, VmStatus, WallEdge, WallSide, World, WorldEdit,
};

use crate::types::{
    FfiActionKind, FfiBeeperCount, FfiBudgetExceeded, FfiBudgetKind, FfiCellBeepers, FfiCoord,
    FfiCounters, FfiDirection, FfiLimits, FfiRuntimeError, FfiRuntimeErrorKind, FfiSnapshot,
    FfiStepEvent, FfiStopReason, FfiValidationErrorKind, FfiVmStatus, FfiWallEdge, FfiWallSide,
    FfiWorldConfig, FfiWorldEdit, KarelFfiError,
};

impl From<Coord> for FfiCoord {
    fn from(value: Coord) -> Self {
        Self {
            x: value.x,
            y: value.y,
        }
    }
}

impl From<FfiCoord> for Coord {
    fn from(value: FfiCoord) -> Self {
        Self::new(value.x, value.y)
    }
}

impl From<Direction> for FfiDirection {
    fn from(value: Direction) -> Self {
        match value {
            Direction::North => Self::North,
            Direction::East => Self::East,
            Direction::South => Self::South,
            Direction::West => Self::West,
        }
    }
}

impl From<FfiDirection> for Direction {
    fn from(value: FfiDirection) -> Self {
        match value {
            FfiDirection::North => Self::North,
            FfiDirection::East => Self::East,
            FfiDirection::South => Self::South,
            FfiDirection::West => Self::West,
        }
    }
}

impl From<WallSide> for FfiWallSide {
    fn from(value: WallSide) -> Self {
        match value {
            WallSide::North => Self::North,
            WallSide::East => Self::East,
        }
    }
}

impl From<FfiWallSide> for Direction {
    fn from(value: FfiWallSide) -> Self {
        match value {
            FfiWallSide::North => Direction::North,
            FfiWallSide::East => Direction::East,
        }
    }
}

impl From<WallEdge> for FfiWallEdge {
    fn from(value: WallEdge) -> Self {
        Self {
            coord: value.coord.into(),
            side: value.side.into(),
        }
    }
}

impl From<BeeperCount> for FfiBeeperCount {
    fn from(value: BeeperCount) -> Self {
        match value {
            BeeperCount::Finite(count) => Self::Finite { count },
            BeeperCount::Infinite => Self::Infinite,
        }
    }
}

impl From<FfiBeeperCount> for BeeperCount {
    fn from(value: FfiBeeperCount) -> Self {
        match value {
            FfiBeeperCount::Finite { count } => Self::Finite(count),
            FfiBeeperCount::Infinite => Self::Infinite,
        }
    }
}

impl From<Limits> for FfiLimits {
    fn from(value: Limits) -> Self {
        Self {
            max_internal_ops: value.max_internal_ops,
            max_language_instructions: value.max_language_instructions,
            max_pedagogical_steps: value.max_pedagogical_steps,
            max_moves: value.max_moves,
            max_turns: value.max_turns,
            max_picks: value.max_picks,
            max_puts: value.max_puts,
            max_stack_depth: u32::try_from(value.max_stack_depth).unwrap_or(u32::MAX),
            max_history_entries: u32::try_from(value.max_history_entries).unwrap_or(u32::MAX),
        }
    }
}

impl From<FfiLimits> for Limits {
    fn from(value: FfiLimits) -> Self {
        Self {
            max_internal_ops: value.max_internal_ops,
            max_language_instructions: value.max_language_instructions,
            max_pedagogical_steps: value.max_pedagogical_steps,
            max_moves: value.max_moves,
            max_turns: value.max_turns,
            max_picks: value.max_picks,
            max_puts: value.max_puts,
            max_stack_depth: value.max_stack_depth as usize,
            max_history_entries: value.max_history_entries as usize,
        }
    }
}

impl From<Counters> for FfiCounters {
    fn from(value: Counters) -> Self {
        Self {
            internal_ops: value.internal_ops,
            language_instructions: value.language_instructions,
            pedagogical_steps: value.pedagogical_steps,
            moves: value.moves,
            turns: value.turns,
            picks: value.picks,
            puts: value.puts,
        }
    }
}

impl From<RuntimeErrorKind> for FfiRuntimeErrorKind {
    fn from(value: RuntimeErrorKind) -> Self {
        match value {
            RuntimeErrorKind::BlockedByBorder => Self::BlockedByBorder,
            RuntimeErrorKind::BlockedByWall => Self::BlockedByWall,
            RuntimeErrorKind::EmptyBeeperCell => Self::EmptyBeeperCell,
            RuntimeErrorKind::EmptyBeeperBag => Self::EmptyBeeperBag,
            RuntimeErrorKind::BeeperOverflow => Self::BeeperOverflow,
            RuntimeErrorKind::BagOverflow => Self::BagOverflow,
            RuntimeErrorKind::InvalidCoordinate => Self::InvalidCoordinate,
        }
    }
}

impl From<&RuntimeError> for FfiRuntimeError {
    fn from(value: &RuntimeError) -> Self {
        Self {
            kind: value.kind.into(),
            position: value.position.into(),
            direction: value.direction.into(),
            node_id: value.node_id.map(node_id_raw),
        }
    }
}

impl From<BudgetKind> for FfiBudgetKind {
    fn from(value: BudgetKind) -> Self {
        match value {
            BudgetKind::InternalOps => Self::InternalOps,
            BudgetKind::LanguageInstructions => Self::LanguageInstructions,
            BudgetKind::PedagogicalSteps => Self::PedagogicalSteps,
            BudgetKind::Moves => Self::Moves,
            BudgetKind::Turns => Self::Turns,
            BudgetKind::Picks => Self::Picks,
            BudgetKind::Puts => Self::Puts,
            BudgetKind::StackDepth => Self::StackDepth,
        }
    }
}

impl From<&BudgetExceeded> for FfiBudgetExceeded {
    fn from(value: &BudgetExceeded) -> Self {
        Self {
            kind: value.kind.into(),
            limit: value.limit,
            used: value.used,
            position: value.position.into(),
            node_id: value.node_id.map(node_id_raw),
        }
    }
}

impl From<&StopReason> for FfiStopReason {
    fn from(value: &StopReason) -> Self {
        match value {
            StopReason::HaltedNormally => Self::HaltedNormally,
            StopReason::RuntimeError(err) => Self::RuntimeError { error: err.into() },
            StopReason::BudgetExceeded(err) => Self::BudgetExceeded { error: err.into() },
        }
    }
}

impl From<ActionKind> for FfiActionKind {
    fn from(value: ActionKind) -> Self {
        match value {
            ActionKind::Moved => Self::Moved,
            ActionKind::TurnedLeft => Self::TurnedLeft,
            ActionKind::PickedBeeper => Self::PickedBeeper,
            ActionKind::PutBeeper => Self::PutBeeper,
            ActionKind::TurnedOff => Self::TurnedOff,
        }
    }
}

impl From<&StepEvent> for FfiStepEvent {
    fn from(value: &StepEvent) -> Self {
        match value {
            StepEvent::Action {
                kind,
                node_id,
                position,
                direction,
            } => Self::Action {
                kind: (*kind).into(),
                node_id: node_id.map(node_id_raw),
                position: (*position).into(),
                direction: (*direction).into(),
            },
            StepEvent::Branch {
                cond,
                result,
                node_id,
                position,
                direction,
            } => Self::Branch {
                cond_summary: format_cond(cond),
                result: *result,
                node_id: node_id.map(node_id_raw),
                position: (*position).into(),
                direction: (*direction).into(),
            },
            StepEvent::RepeatStep {
                remaining_after,
                node_id,
                position,
                direction,
            } => Self::RepeatStep {
                remaining_after: *remaining_after,
                node_id: node_id.map(node_id_raw),
                position: (*position).into(),
                direction: (*direction).into(),
            },
            StepEvent::Halted {
                reason,
                node_id,
                position,
                direction,
            } => Self::Halted {
                reason: reason.into(),
                node_id: node_id.map(node_id_raw),
                position: (*position).into(),
                direction: (*direction).into(),
            },
        }
    }
}

impl From<&VmStatus> for FfiVmStatus {
    fn from(value: &VmStatus) -> Self {
        match value {
            VmStatus::Running => Self::Running,
            VmStatus::Finished(reason) => Self::Finished {
                reason: reason.into(),
            },
        }
    }
}

impl From<ValidationError> for KarelFfiError {
    fn from(value: ValidationError) -> Self {
        let detail = value.to_string();
        let (kind, node_id) = match value {
            ValidationError::NestingDepthExceeded { node_id, .. } => {
                (FfiValidationErrorKind::NestingDepthExceeded, node_id)
            }
            ValidationError::ConditionDepthExceeded { node_id, .. } => {
                (FfiValidationErrorKind::ConditionDepthExceeded, node_id)
            }
            ValidationError::ProgramTooLarge { node_id, .. } => {
                (FfiValidationErrorKind::ProgramTooLarge, node_id)
            }
            ValidationError::InvalidRepeatCount { node_id, .. } => {
                (FfiValidationErrorKind::InvalidRepeatCount, node_id)
            }
            ValidationError::DuplicateNodeId { node_id } => {
                (FfiValidationErrorKind::DuplicateNodeId, Some(node_id))
            }
        };
        Self::Validation {
            kind,
            detail,
            node_id: node_id.map(node_id_raw),
        }
    }
}

impl From<RuntimeError> for KarelFfiError {
    fn from(value: RuntimeError) -> Self {
        Self::Runtime {
            kind: value.kind.into(),
            position: value.position.into(),
            direction: value.direction.into(),
            node_id: value.node_id.map(node_id_raw),
        }
    }
}

impl From<BudgetExceeded> for KarelFfiError {
    fn from(value: BudgetExceeded) -> Self {
        Self::BudgetExceeded {
            kind: value.kind.into(),
            limit: value.limit,
            used: value.used,
            position: value.position.into(),
            node_id: value.node_id.map(node_id_raw),
        }
    }
}

impl From<CoreError> for KarelFfiError {
    fn from(value: CoreError) -> Self {
        match value {
            CoreError::InvalidWorldDimensions {
                width,
                height,
                max_width,
                max_height,
            } => Self::InvalidWorldDimensions {
                width,
                height,
                max_width,
                max_height,
            },
            CoreError::InvalidCoordinate {
                coord,
                width,
                height,
            } => Self::InvalidCoordinate {
                x: coord.x,
                y: coord.y,
                width,
                height,
            },
            CoreError::InvalidWall { from, direction } => Self::InvalidWall {
                from_x: from.x,
                from_y: from.y,
                direction: direction.into(),
            },
            CoreError::BeeperOverflow { coord } => Self::BeeperOverflow {
                x: coord.x,
                y: coord.y,
            },
            CoreError::BagOverflow => Self::BagOverflow,
            CoreError::Validation(err) => err.into(),
            CoreError::SessionFinished { stop_reason } => Self::SessionFinished {
                stop_reason: (&stop_reason).into(),
            },
            CoreError::NoHistoryToStepBack => Self::NoHistoryToStepBack,
        }
    }
}

/// Validates and builds a [`World`] from a flat [`FfiWorldConfig`].
pub(crate) fn build_world(config: FfiWorldConfig) -> Result<World, KarelFfiError> {
    build_bounded_world(config, karel_core::WorldBounds::default())
}
pub(crate) fn build_bounded_world(
    config: FfiWorldConfig,
    bounds: karel_core::WorldBounds,
) -> Result<World, KarelFfiError> {
    let mut world = World::new_with_bounds(
        config.width,
        config.height,
        config.karel_pos.into(),
        config.karel_dir.into(),
        config.karel_bag.into(),
        bounds,
    )?;
    for entry in config.beepers {
        world.set_beepers(entry.coord.into(), entry.count.into())?;
    }
    for edge in config.walls {
        world.add_wall(edge.coord.into(), edge.side.into())?;
    }
    Ok(world)
}

/// Converts a [`FfiWorldEdit`] into a validated [`WorldEdit`].
pub(crate) fn build_world_edit(edit: FfiWorldEdit) -> Result<WorldEdit, KarelFfiError> {
    Ok(match edit {
        FfiWorldEdit::SetBeepers { coord, count } => WorldEdit::SetBeepers {
            coord: coord.into(),
            count: count.into(),
        },
        FfiWorldEdit::AddWall { from, direction } => WorldEdit::AddWall {
            from: from.into(),
            direction: direction.into(),
        },
        FfiWorldEdit::RemoveWall { from, direction } => WorldEdit::RemoveWall {
            from: from.into(),
            direction: direction.into(),
        },
        FfiWorldEdit::SetKarel { pos, direction } => WorldEdit::SetKarel {
            pos: pos.into(),
            direction: direction.into(),
        },
        FfiWorldEdit::SetBag { bag } => WorldEdit::SetBag { bag: bag.into() },
        FfiWorldEdit::ReplaceWorld { world } => WorldEdit::ReplaceWorld(build_world(world)?),
    })
}

/// Builds a flat deterministic [`FfiSnapshot`] from a [`Session`].
pub(crate) fn snapshot_session(session: &Session) -> FfiSnapshot {
    let state = session.state();
    let world = state.world();

    let FfiWorldConfig {
        width,
        height,
        karel_pos,
        karel_dir,
        karel_bag,
        beepers,
        walls,
    } = world.into();
    FfiSnapshot {
        width,
        height,
        karel_pos,
        karel_dir,
        karel_bag,
        beepers,
        walls,
        counters: (*state.counters()).into(),
        status: state.status().into(),
        last_event: state.last_event().map(Into::into),
        world_revision: session.world_revision(),
        can_step_backward: session.can_step_backward(),
        history_len: u32::try_from(session.history_len()).unwrap_or(u32::MAX),
    }
}

const fn node_id_raw(id: NodeId) -> u32 {
    id.0
}

/// Iterative formatter producing concise human-readable condition labels without
/// exposing the recursive `Cond` enum across the FFI boundary.
pub(crate) fn format_cond(cond: &Cond) -> String {
    enum Task<'a> {
        Eval(&'a Cond),
        Emit(&'static str),
    }

    let mut out = String::new();
    let mut stack = vec![Task::Eval(cond)];
    while let Some(task) = stack.pop() {
        match task {
            Task::Emit(text) => out.push_str(text),
            Task::Eval(node) => match node {
                Cond::FrontIsClear => out.push_str("FrontIsClear"),
                Cond::FrontIsBlocked => out.push_str("FrontIsBlocked"),
                Cond::LeftIsClear => out.push_str("LeftIsClear"),
                Cond::LeftIsBlocked => out.push_str("LeftIsBlocked"),
                Cond::RightIsClear => out.push_str("RightIsClear"),
                Cond::RightIsBlocked => out.push_str("RightIsBlocked"),
                Cond::NextToBeeper => out.push_str("NextToBeeper"),
                Cond::NotNextToBeeper => out.push_str("NotNextToBeeper"),
                Cond::AnyBeepersInBeeperBag => out.push_str("AnyBeepersInBeeperBag"),
                Cond::NoBeepersInBeeperBag => out.push_str("NoBeepersInBeeperBag"),
                Cond::FacingNorth => out.push_str("FacingNorth"),
                Cond::FacingEast => out.push_str("FacingEast"),
                Cond::FacingSouth => out.push_str("FacingSouth"),
                Cond::FacingWest => out.push_str("FacingWest"),
                Cond::NotFacingNorth => out.push_str("NotFacingNorth"),
                Cond::NotFacingEast => out.push_str("NotFacingEast"),
                Cond::NotFacingSouth => out.push_str("NotFacingSouth"),
                Cond::NotFacingWest => out.push_str("NotFacingWest"),
                Cond::Not(inner) => {
                    out.push_str("Not(");
                    stack.push(Task::Emit(")"));
                    stack.push(Task::Eval(inner));
                }
                Cond::And(left, right) => {
                    out.push_str("And(");
                    stack.push(Task::Emit(")"));
                    stack.push(Task::Eval(right));
                    stack.push(Task::Emit(", "));
                    stack.push(Task::Eval(left));
                }
                Cond::Or(left, right) => {
                    out.push_str("Or(");
                    stack.push(Task::Emit(")"));
                    stack.push(Task::Eval(right));
                    stack.push(Task::Emit(", "));
                    stack.push(Task::Eval(left));
                }
            },
        }
    }
    out
}

impl From<&World> for FfiWorldConfig {
    fn from(world: &World) -> Self {
        let beepers = world
            .all_beepers()
            .iter()
            .map(|(&coord, &count)| FfiCellBeepers {
                coord: coord.into(),
                count: count.into(),
            })
            .collect();

        let walls = world.all_walls().iter().copied().map(Into::into).collect();

        FfiWorldConfig {
            width: world.width(),
            height: world.height(),
            karel_pos: world.karel_pos().into(),
            karel_dir: world.karel_dir().into(),
            karel_bag: world.karel_bag().into(),
            beepers,
            walls,
        }
    }
}

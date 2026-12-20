//! Reproducible interactive session with bounded backward history and safe world edits.

use crate::{
    Cond,
    history::{History, Record},
};

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, StopReason};
use crate::limits::{Counters, Limits};
use crate::validator::{FlatStmt, ValidatedProgram};
use crate::vm::{Frame, StepEvent, VmState, VmStatus, transition_one};
use crate::world::{BeeperCount, Coord, Direction, World};

/// Declarative edit applied to a session's starting world.
///
/// Any successful edit invalidates prior execution history and resets the
/// session to the edited world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorldEdit {
    /// Sets exact beeper count on a cell.
    SetBeepers { coord: Coord, count: BeeperCount },
    /// Adds a bilateral internal wall between `from` and its neighbor in `direction`.
    AddWall { from: Coord, direction: Direction },
    /// Removes a bilateral internal wall between `from` and its neighbor in `direction`.
    RemoveWall { from: Coord, direction: Direction },
    /// Repositions and reorients Karel.
    SetKarel { pos: Coord, direction: Direction },
    /// Updates Karel's beeper bag count.
    SetBag { bag: BeeperCount },
    /// Replaces the entire starting world.
    ReplaceWorld(World),
}

// Only the suffix touched by a visible step needs to be restored. Frames
// are logged top first, so unwinding simply pops them back onto the stack.
#[derive(Debug, Clone)]
struct Undo {
    counters: Counters,
    event: Option<StepEvent>,
    len: usize,
    untouched: usize,
    pos: Coord,
    dir: Direction,
    bag: BeeperCount,
    cell: Option<BeeperCount>,
}

impl Record for Undo {
    fn saved(&self) -> usize {
        self.len - self.untouched
    }
    fn payload(&self) -> usize {
        // Children of a compound condition are boxed. The root is inline.
        fn heap(c: &Cond) -> usize {
            match c {
                Cond::Not(x) => size_of::<Cond>() + heap(x),
                Cond::And(x, y) | Cond::Or(x, y) => 2 * size_of::<Cond>() + heap(x) + heap(y),
                _ => 0,
            }
        }
        match &self.event {
            Some(StepEvent::Branch { cond, .. }) => heap(cond),
            _ => 0,
        }
    }
}
/// Interactive Karel execution session backed by `transition_one`.
#[derive(Debug, Clone)]
pub struct Session {
    program: ValidatedProgram,
    initial_world: World,
    limits: Limits,
    state: VmState,
    history: History<Undo, Frame>,
    world_revision: u64,
}

impl Session {
    /// Creates a new reproducible session ready to step from `initial_world`.
    pub fn new(program: ValidatedProgram, initial_world: World, limits: Limits) -> Self {
        let state = VmState::new(&program, initial_world.clone());
        Self {
            program,
            initial_world,
            limits,
            state,
            history: History::default(),
            world_revision: 0,
        }
    }

    /// Returns the current VM state (world, counters, status, last event).
    pub const fn state(&self) -> &VmState {
        &self.state
    }

    /// Returns the most recent visible [`StepEvent`], if any.
    pub const fn last_event(&self) -> Option<&StepEvent> {
        self.state.last_event()
    }

    /// Returns the configured execution limits.
    pub const fn limits(&self) -> &Limits {
        &self.limits
    }

    pub fn history_bytes(&self) -> usize {
        self.history.bytes()
    }
    pub fn history_byte_limit(&self) -> usize {
        self.history.limit()
    }
    pub fn set_history_byte_limit(&mut self, bytes: usize) {
        self.history.set_limit(bytes);
    }

    /// Returns the number of reversible snapshots currently stored in history.
    pub fn history_len(&self) -> usize {
        self.history.entries.len()
    }

    /// Returns `true` if [`Session::step_backward`] can restore an earlier snapshot.
    pub fn can_step_backward(&self) -> bool {
        !self.history.entries.is_empty()
    }

    /// Monotonic counter incremented whenever [`Session::edit_world`] succeeds.
    pub const fn world_revision(&self) -> u64 {
        self.world_revision
    }

    /// Returns the current starting world (reflecting any applied edits).
    pub const fn initial_world(&self) -> &World {
        &self.initial_world
    }

    /// Advances the session by one visible pedagogical step (or until termination).
    ///
    /// When history is enabled, saves a pre-step snapshot so stepping back
    /// after an action, error, or budget hit restores the exact prior state and
    /// counters.
    pub fn step_forward(&mut self) -> Result<StepEvent, CoreError> {
        if let VmStatus::Finished(stop_reason) = &self.state.status {
            return Err(CoreError::SessionFinished {
                stop_reason: stop_reason.clone(),
            });
        }

        self.begin_step();
        let event = loop {
            if let Some(u) = self.history.entries.back_mut() {
                let frames = &self.state.frames;
                let mut keep = frames.len().saturating_sub(1);
                if let Some(Frame::Exec { stmt }) = frames.last() {
                    match self.program.arena().stmts[*stmt as usize] {
                        FlatStmt::TurnOff { .. } => keep = 0,
                        FlatStmt::PutBeeper { .. } | FlatStmt::PickBeeper { .. } => {
                            u.cell = Some(self.state.world.beepers_at_karel())
                        }
                        _ => {}
                    }
                }
                let end = u.untouched;
                if keep < end && self.history.save(&frames[keep..end]) {
                    self.history.entries.back_mut().unwrap().untouched = keep;
                }
            }
            if let Some(ev) = transition_one::<true>(&self.program, &mut self.state, &self.limits) {
                break ev;
            }
            if self.state.is_finished() {
                break StepEvent::Halted {
                    reason: match &self.state.status {
                        VmStatus::Finished(reason) => reason.clone(),
                        VmStatus::Running => StopReason::HaltedNormally,
                    },
                    node_id: None,
                    position: self.state.world.karel_pos(),
                    direction: self.state.world.karel_dir(),
                };
            }
        };

        self.state.last_event = Some(event.clone());
        Ok(event)
    }

    /// Restores the immediately preceding VM snapshot, including exact world,
    /// stack frames, counters, status, and last event.
    pub fn step_backward(&mut self) -> Result<&VmState, CoreError> {
        let prev = self.history.pop().ok_or(CoreError::NoHistoryToStepBack)?;
        let state = &mut self.state;
        state.frames.truncate(prev.untouched);
        for _ in prev.untouched..prev.len {
            state
                .frames
                .push(self.history.values.pop_back().expect("recorded frame"));
        }
        state.status = VmStatus::Running;
        state.counters = prev.counters;
        state.last_event = prev.event;
        state.world.set_karel(prev.pos, prev.dir)?;
        state.world.set_bag(prev.bag);
        if let Some(cell) = prev.cell {
            state.world.set_beepers(prev.pos, cell)?;
        }
        Ok(&self.state)
    }

    /// Resets execution to the current `initial_world` and clears execution history.
    pub fn reset(&mut self) {
        self.history.clear();
        self.state = VmState::new(&self.program, self.initial_world.clone());
    }

    /// Applies an edit to the starting world and invalidates prior execution history.
    ///
    /// If validation of the edit fails, neither the world nor the execution history
    /// is modified.
    pub fn edit_world(&mut self, edit: WorldEdit) -> Result<(), CoreError> {
        let mut candidate = self.initial_world.clone();
        match edit {
            WorldEdit::SetBeepers { coord, count } => {
                candidate.set_beepers(coord, count)?;
            }
            WorldEdit::AddWall { from, direction } => {
                candidate.add_wall(from, direction)?;
            }
            WorldEdit::RemoveWall { from, direction } => {
                let _ = candidate.remove_wall(from, direction)?;
            }
            WorldEdit::SetKarel { pos, direction } => {
                candidate.set_karel(pos, direction)?;
            }
            WorldEdit::SetBag { bag } => {
                candidate.set_bag(bag);
            }
            WorldEdit::ReplaceWorld(new_world) => {
                new_world.validate()?;
                candidate = new_world;
            }
        }
        self.initial_world = candidate;
        self.world_revision = self.world_revision.saturating_add(1);
        self.reset();
        Ok(())
    }

    fn begin_step(&mut self) {
        let max = self.limits.max_history_entries;
        if max == 0 {
            return;
        }
        let s = &mut self.state;
        self.history.push(
            Undo {
                counters: s.counters,
                event: s.last_event.take(),
                len: s.frames.len(),
                untouched: s.frames.len(),
                pos: s.world.karel_pos(),
                dir: s.world.karel_dir(),
                bag: s.world.karel_bag(),
                cell: None,
            },
            max,
        );
    }
}

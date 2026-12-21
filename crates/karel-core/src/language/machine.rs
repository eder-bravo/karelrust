use super::*;
use crate::history::{History, Record};
use crate::{BeeperCount, Coord, Counters, Direction, RuntimeErrorKind, World};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Budget {
    pub instructions: u64,
    pub depth: u32,
    pub memory: u32,
    pub arguments: u32,
    pub moves: u64,
    pub turns: u64,
    pub picks: u64,
    pub puts: u64,
    pub operations: u64,
    pub values: usize,
    pub snapshots: usize,
}
impl Default for Budget {
    fn default() -> Self {
        Self {
            instructions: 10_000_000,
            depth: 65_000,
            memory: 65_000,
            arguments: 5,
            moves: u64::MAX,
            turns: u64::MAX,
            picks: u64::MAX,
            puts: u64::MAX,
            operations: 200_000_000,
            values: 1_000_000,
            snapshots: 10_000,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fault {
    Action(RuntimeErrorKind),
    Overflow,
    Underflow,
    Stack,
    Memory,
    Arguments,
    Instructions,
    Moves,
    Turns,
    Picks,
    Puts,
    Operations,
    Values,
    Snapshots,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Running,
    Finished,
    Failed(Fault),
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Capture {
    pub position: Coord,
    pub direction: Direction,
    pub bag: BeeperCount,
    pub counters: Counters,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub world: World,
    pub status: Status,
    pub counters: Counters,
    pub line: u32,
    pub max_depth: usize,
    pub max_memory: usize,
    pub captures: Vec<Capture>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Frame {
    base: u32,
    return_pc: u32,
    mem_cost: u8,
    id: u32,
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct State {
    report: Report,
    pc: usize,
    after_marker: bool,
    values: Vec<i32>,
    calls: Vec<Frame>,
    memory: usize,
}
// For OR, a true left operand determines the result. For AND, a false
// one does. Keep exactly that operand when skipping the right expression.
#[inline(always)]
fn short_circuits(value: i32, is_or: u16) -> bool {
    (value != 0) == (is_or != 0)
}

fn number(n: BeeperCount) -> i32 {
    n.as_finite()
        .filter(|v| *v <= MAX as u32)
        .map_or(INF, |v| v as i32)
}
const _: () = assert!(std::mem::size_of::<Frame>() == 16);

#[inline(always)]
fn rotate_batch(
    w: &mut World,
    c: &mut Counters,
    b: &Budget,
    remaining: &mut i32,
    rotations: u16,
    keep: usize,
) -> bool {
    // One complete iteration spans the turns, Next, and Count. In batch
    // mode we start just after Count, in the debugger just before it.
    // Only charge whole iterations. The interpreter handles the first
    // partial iteration, preserving fault ordering, line and world.
    let k = u64::from(rotations);
    let mut times = *remaining as u64;
    let turns_left = b.turns - c.turns;
    let instructions_left = b.instructions - c.language_instructions;
    let ops_left = b.operations - c.internal_ops;
    if times * k > turns_left
        || times * (k + 2) > instructions_left
        || times * (2 * k + 2) > ops_left
    {
        times = times
            .min(turns_left / k)
            .min(instructions_left / (k + 2))
            .min(ops_left / (2 * k + 2));
    }
    // Every iteration left in the debugger must also fit before the
    // first budget fault, so skipped steps really will be evicted.
    times = times.saturating_sub(keep as u64);
    if times == 0 {
        return false;
    }
    *remaining -= times as i32;
    let turns = times * k;
    let instructions = turns + 2 * times;
    let ops = 2 * (turns + times);
    c.turns += turns;
    c.language_instructions += instructions;
    c.internal_ops += ops;
    c.pedagogical_steps += times + turns;
    for _ in 0..turns % 4 {
        w.turn_left()
    }
    true
}

#[inline(never)]
fn count_transfers(w: &mut World, c: &mut Counters, b: &Budget, hint: u16, count: i32) -> i32 {
    if hint >= Instruction::PICK_BATCH {
        return transfer_batch(w, c, b, hint == Instruction::PICK_BATCH, Some(count)) as i32;
    }
    // A successful pair is an identity, including infinite quantities.
    // Check the intermediate state before skipping any repetitions.
    let cell = w.beepers_at_karel();
    let bag = w.karel_bag();
    let (src, dst) = if hint == Instruction::PICK_PUT {
        (cell, bag)
    } else {
        (bag, cell)
    };
    if src.as_finite().is_some_and(|v| v == 0 || v > MAX as u32)
        || dst.as_finite().is_some_and(|v| v >= MAX as u32)
    {
        return 0;
    }
    let n = (count as u64)
        .min(b.picks - c.picks)
        .min(b.puts - c.puts)
        .min((b.operations - c.internal_ops) / 6)
        .min((b.instructions - c.language_instructions) / 4);
    c.picks += n;
    c.puts += n;
    c.internal_ops += 6 * n;
    c.language_instructions += 4 * n;
    c.pedagogical_steps += 3 * n;
    n as i32
}

// Counted loops resume after Count. A sensor loop resumes after Read,
// so the next iteration's marker and read must also have fit.
#[inline(never)]
fn transfer_batch(
    w: &mut World,
    c: &mut Counters,
    b: &Budget,
    pick: bool,
    count: Option<i32>,
) -> u64 {
    let (used, limit) = if pick {
        (&mut c.picks, b.picks)
    } else {
        (&mut c.puts, b.puts)
    };
    let cost = if count.is_some() { 4 } else { 6 };
    let left = b.instructions - c.language_instructions;
    let max = if let Some(n) = count {
        (n as u64).min(left / 3)
    } else {
        left.saturating_sub(1) / 3
    };
    let requested = max
        .min((b.operations - c.internal_ops) / cost)
        .min(limit - *used);
    let n = w.transfer_prefix(pick, MAX as u32, requested);
    *used += n;
    c.internal_ops += n * cost;
    c.language_instructions += n * 3;
    c.pedagogical_steps += n * 2;
    n
}

#[inline]
fn charge(used: &mut u64, limit: u64, fault: Fault) -> Result<(), Fault> {
    *used += 1;
    if *used > limit { Err(fault) } else { Ok(()) }
}

#[inline]
fn adjust(n: i32, delta: i32) -> Result<i32, Fault> {
    if n == INF {
        return Ok(n);
    }
    let next = n + delta;
    if next > MAX {
        return Err(Fault::Overflow);
    }
    if next < -MAX {
        return Err(Fault::Underflow);
    }
    Ok(next)
}

#[inline(always)]
fn read(w: &World, s: u8) -> Result<i32, Fault> {
    match s {
        0..=17 => Ok(i32::from(w.classic_sensor(s))),
        18 => Ok(number(w.karel_bag())),
        19 => Ok(number(w.beepers_at_karel())),
        20 | 21 => {
            let p = w.karel_pos();
            let n = if s == 20 { p.y } else { p.x };
            if n > MAX as u32 {
                return Err(Fault::Overflow);
            }
            Ok(n as i32)
        }
        _ => Ok(i32::from(s == 22)),
    }
}

// Values removed or overwritten in a visible step are saved once, top first.
// Entries pushed and consumed inside that same step never enter the journal.
type Journal = History<Undo, i32>;
impl Record for Undo {
    fn saved(&self) -> usize {
        self.value_len - self.untouched
    }
}
struct Undo {
    pc: usize,
    after_marker: bool,
    line: u32,
    counters: Counters,
    max_depth: usize,
    max_memory: usize,
    capture_len: usize,
    memory: usize,
    call_len: usize,
    popped: Option<Frame>,
    pos: Coord,
    dir: Direction,
    bag: BeeperCount,
    cell: Option<BeeperCount>,
    value_len: usize,
    untouched: usize,
}
impl Journal {
    #[inline(always)]
    fn begin(&mut self, s: &State, limit: usize) {
        let r = &s.report;
        let w = &r.world;
        self.push(
            Undo {
                pc: s.pc,
                after_marker: s.after_marker,
                line: r.line,
                counters: r.counters,
                max_depth: r.max_depth,
                max_memory: r.max_memory,
                capture_len: r.captures.len(),
                memory: s.memory,
                call_len: s.calls.len(),
                popped: None,
                pos: w.karel_pos(),
                dir: w.karel_dir(),
                bag: w.karel_bag(),
                cell: None,
                value_len: s.values.len(),
                untouched: s.values.len(),
            },
            limit,
        );
    }
    fn touch(&mut self, v: &[i32], from: usize) {
        if let Some(entry) = self.entries.back()
            && from < entry.untouched
            && self.save(&v[from..entry.untouched])
        {
            self.entries.back_mut().unwrap().untouched = from;
        }
    }
    fn restore(&mut self, s: &mut State) -> bool {
        let Some(u) = self.pop() else {
            return false;
        };
        s.pc = u.pc;
        s.after_marker = u.after_marker;
        s.memory = u.memory;
        s.calls.truncate(u.call_len);
        if let Some(frame) = u.popped {
            s.calls.push(frame)
        }
        s.values.truncate(u.untouched);
        for _ in u.untouched..u.value_len {
            s.values.push(self.values.pop_back().unwrap())
        }
        let r = &mut s.report;
        r.status = Status::Running;
        r.line = u.line;
        r.counters = u.counters;
        r.max_depth = u.max_depth;
        r.max_memory = u.max_memory;
        r.captures.truncate(u.capture_len);
        r.world.set_karel(u.pos, u.dir).expect("saved coordinate");
        r.world.set_bag(u.bag);
        if let Some(cell) = u.cell {
            r.world.set_beepers(u.pos, cell).expect("saved cell")
        }
        true
    }
}
impl State {
    fn new(world: World, has_calls: bool) -> Self {
        Self {
            report: Report {
                world,
                status: Status::Running,
                counters: Counters::default(),
                line: 1,
                max_depth: 0,
                max_memory: 0,
                captures: vec![],
            },
            pc: 0,
            after_marker: false,
            values: Vec::with_capacity(8),
            calls: Vec::with_capacity(if has_calls { 8 } else { 0 }),
            memory: 0,
        }
    }
    // Only linked bytecode can reach this loop. The verifier establishes the
    // arity and type of every stack operation. No Rust recursion at runtime.
    // Choose once per run. Programs without eligible loops keep the
    // ordinary dispatcher with no per-iteration checks for transfers.
    fn fast(&mut self, code: &Image, b: &Budget) {
        if code.batch_transfers {
            self.drive::<false, true>(code, b, None);
        } else {
            self.drive::<false, false>(code, b, None);
        }
    }

    fn drive<const STEP: bool, const BATCH: bool>(
        &mut self,
        code: &Image,
        b: &Budget,
        log: Option<&mut Journal>,
    ) {
        if self.report.status != Status::Running {
            return;
        }
        // Keep the cursor local across the dispatch loop. Commit it on every
        // exit, including a debugger pause or a failed operation.
        let mut pc = self.pc;
        let mut last = pc;
        let result = self.dispatch::<STEP, BATCH>(code, b, &mut pc, &mut last, log);
        if let Err(f) = result {
            self.report.status = Status::Failed(f)
        }
        self.pc = pc;
        self.report.line = code.lines[last];
        self.report.world.flush_cell();
    }
    #[inline(always)]
    fn dispatch<const STEP: bool, const BATCH: bool>(
        &mut self,
        code: &Image,
        b: &Budget,
        pc: &mut usize,
        last: &mut usize,
        mut log: Option<&mut Journal>,
    ) -> Result<(), Fault> {
        let r = &mut self.report;
        let w = &mut r.world;
        let v = &mut self.values;
        let c = &mut r.counters;
        if b.depth == 0 {
            return Err(if c.language_instructions >= b.instructions {
                Fault::Instructions
            } else if c.internal_ops >= b.operations {
                Fault::Operations
            } else {
                Fault::Stack
            });
        }
        let mut first = true;
        loop {
            let ins = code.ops[*pc];
            if STEP && !first && ins.boundary() {
                return Ok(());
            }
            first = false;
            *last = *pc;
            if c.language_instructions >= b.instructions {
                return Err(Fault::Instructions);
            }
            if c.internal_ops >= b.operations {
                return Err(Fault::Operations);
            }
            // Fold the old statement marker into its first operation but still
            // charge its own virtual step (even at a tight operations budget).
            if ins.start && !(STEP && std::mem::take(&mut self.after_marker)) {
                c.pedagogical_steps += 1;
                c.internal_ops += 1;
                // Explicit turnoff and void return have two consecutive visible
                // boundaries. Preserve the pause between them in the debugger.
                if STEP && matches!(ins.op, Op::Return | Op::Halt) {
                    self.after_marker = true;
                    return Ok(());
                }
                if c.internal_ops >= b.operations {
                    return Err(Fault::Operations);
                }
            }
            c.internal_ops += 1;
            if matches!(ins.op, Op::Count | Op::Return | Op::Halt) {
                c.pedagogical_steps += 1
            }
            *pc += 1;
            let op = ins.op;
            if STEP && let Some(log) = log.as_deref_mut() {
                let consumed = match op {
                    Op::Return => self
                        .calls
                        .last()
                        .map(|f| v.len() - f.base as usize)
                        .unwrap_or(0),
                    Op::Eq | Op::Less | Op::Le => 2,
                    Op::Not
                    | Op::Zero
                    | Op::Infinite
                    | Op::Add
                    | Op::Short
                    | Op::Branch
                    | Op::Next
                    | Op::Drop => 1,
                    Op::Pick | Op::Put => {
                        if let Some(entry) = log.entries.back_mut() {
                            entry.cell = Some(w.beepers_at_karel());
                        }
                        0
                    }
                    _ => 0,
                };
                if consumed > 0 {
                    log.touch(v, v.len() - consumed)
                }
            }
            match op {
                Op::Halt => {
                    r.status = Status::Finished;
                    return Ok(());
                }
                Op::Move => {
                    w.try_move().map_err(Fault::Action)?;
                    c.language_instructions += 1;
                    charge(&mut c.moves, b.moves, Fault::Moves)?;
                }
                Op::Left => {
                    w.turn_left();
                    c.language_instructions += 1;
                    charge(&mut c.turns, b.turns, Fault::Turns)?;
                }
                Op::Pick => {
                    w.transfer(true, MAX as u32).map_err(Fault::Action)?;
                    c.language_instructions += 1;
                    charge(&mut c.picks, b.picks, Fault::Picks)?;
                }
                Op::Put => {
                    w.transfer(false, MAX as u32).map_err(Fault::Action)?;
                    c.language_instructions += 1;
                    charge(&mut c.puts, b.puts, Fault::Puts)?;
                }
                Op::Snapshot => {
                    if r.captures.len() >= b.snapshots {
                        return Err(Fault::Snapshots);
                    }
                    r.captures.push(Capture {
                        position: w.karel_pos(),
                        direction: w.karel_dir(),
                        bag: w.karel_bag(),
                        counters: *c,
                    })
                }
                Op::FrontMove => {
                    if v.len() >= b.values {
                        return Err(Fault::Values);
                    }
                    // A successful frontIsClear followed by a move would
                    // query the very same edge twice. Execute the pair only
                    // if the branch, marker and move can all be charged.
                    if !STEP
                        && b.operations - c.internal_ops >= 3
                        && b.instructions - c.language_instructions >= 2
                    {
                        c.internal_ops += 1;
                        c.language_instructions += 1;
                        if w.try_move().is_ok() {
                            *last = *pc + 1;
                            *pc += 2;
                            c.pedagogical_steps += 1;
                            c.internal_ops += 2;
                            c.language_instructions += 1;
                            charge(&mut c.moves, b.moves, Fault::Moves)?;
                            // Fold a following unconditional jump only if
                            // it has no statement marker of its own.
                            if c.internal_ops < b.operations
                                && c.language_instructions < b.instructions
                                && let Some(next) = code.ops.get(*pc)
                                && next.op == Op::Jump
                                && !next.start
                            {
                                c.internal_ops += 1;
                                c.language_instructions += 1;
                                *pc = next.arg as usize;
                            }
                        } else {
                            *pc += usize::from(ins.extra);
                        }
                    } else {
                        v.push(i32::from(w.is_front_clear()));
                    }
                }
                Op::ReadShort => {
                    if v.len() >= b.values {
                        return Err(Fault::Values);
                    }
                    let n = i32::from(w.classic_sensor(ins.arg as u8));
                    if !STEP && c.internal_ops < b.operations {
                        c.internal_ops += 1;
                        c.language_instructions += 1;
                        if short_circuits(n, ins.extra) {
                            v.push(n);
                            *pc = code.ops[*pc].arg as usize;
                        } else {
                            *pc += 1;
                        }
                    } else {
                        v.push(n);
                    }
                }
                Op::Read => {
                    if v.len() >= b.values {
                        return Err(Fault::Values);
                    }
                    if BATCH && ins.arg & Instruction::DRAIN != 0 {
                        transfer_batch(w, c, b, ins.arg == (6 | Instruction::DRAIN), None);
                    }
                    if !STEP && ins.extra != 0 && ins.arg < 18 && c.internal_ops < b.operations {
                        let yes = w.classic_sensor(ins.arg as u8);
                        c.internal_ops += 1;
                        c.language_instructions += 1;
                        *pc += if yes { 1 } else { usize::from(ins.extra) };
                    } else {
                        let sensor = if STEP || BATCH {
                            ins.arg & !Instruction::DRAIN
                        } else {
                            ins.arg
                        };
                        v.push(read(w, sensor as u8)?);
                    }
                }
                Op::Load => {
                    if v.len() >= b.values {
                        return Err(Fault::Values);
                    }
                    v.push(ins.arg as i32);
                }
                Op::Param => {
                    if v.len() >= b.values {
                        return Err(Fault::Values);
                    }
                    let mut n = v[self.calls.last().unwrap().base as usize + ins.arg as usize];
                    if !STEP && ins.extra != 0 && c.internal_ops < b.operations {
                        c.internal_ops += 1;
                        if ins.extra == Instruction::PARAM_ZERO {
                            n = i32::from(n == 0);
                            if c.internal_ops < b.operations {
                                let next = code.ops[*pc + 1];
                                if next.op == Op::Branch || next.op == Op::Short {
                                    c.internal_ops += 1;
                                    c.language_instructions += 1;
                                    if next.op == Op::Branch {
                                        *pc = if n != 0 { *pc + 2 } else { next.arg as usize };
                                    } else if short_circuits(n, next.extra) {
                                        v.push(n);
                                        *pc = next.arg as usize;
                                    } else {
                                        *pc += 2;
                                    }
                                    continue;
                                }
                            }
                        } else {
                            debug_assert_eq!(ins.extra, Instruction::PARAM_ADD);
                            // Faults belong to Add, not the parameter load.
                            *last = *pc;
                            n = adjust(n, code.ops[*pc].arg as i32)?;
                        }
                        *pc += 1;
                    }
                    v.push(n);
                }
                Op::Not | Op::Zero => {
                    let n = v.last_mut().unwrap();
                    *n = i32::from(*n == 0)
                }
                Op::Infinite => {
                    let n = v.last_mut().unwrap();
                    *n = i32::from(*n == INF)
                }
                Op::Add => {
                    let delta = ins.arg as i32;
                    let n = v.last_mut().unwrap();
                    *n = adjust(*n, delta)?;
                }
                Op::Eq | Op::Less | Op::Le => {
                    let rhs = v.pop().unwrap();
                    let lhs = v.last_mut().unwrap();
                    *lhs = i32::from(match op {
                        Op::Eq => *lhs == rhs,
                        Op::Less => *lhs < rhs,
                        _ => *lhs <= rhs,
                    })
                }
                Op::Short => {
                    let end = ins.arg;
                    c.language_instructions += 1;
                    if short_circuits(*v.last().unwrap(), ins.extra) {
                        *pc = end as usize
                    } else {
                        v.pop();
                    }
                }
                Op::Branch => {
                    let to = ins.arg;
                    c.language_instructions += 1;
                    if v.pop() == Some(0) {
                        *pc = to as usize
                    }
                }
                Op::Jump => {
                    let to = ins.arg;
                    c.language_instructions += 1;
                    *pc = to as usize
                }
                Op::Count => {
                    c.language_instructions += 1;
                    let n = v.last_mut().unwrap();
                    if BATCH && ins.extra >= Instruction::PICK_PUT && *n > 0 && *n != INF {
                        *n -= count_transfers(w, c, b, ins.extra, *n);
                        if *n == 0 {
                            *pc = ins.arg as usize;
                        }
                    } else if *n <= 0
                        || (!STEP
                            && ins.extra != 0
                            && *n != INF
                            && rotate_batch(w, c, b, n, ins.extra, 0)
                            && *n == 0)
                    {
                        *pc = ins.arg as usize
                    }
                }
                Op::Next => {
                    let to = ins.arg;
                    c.language_instructions += 1;
                    let n = v.last_mut().unwrap();
                    if *n != INF {
                        *n -= 1
                    }
                    *pc = to as usize;
                }
                Op::Drop => {
                    v.pop();
                }
                Op::Call => {
                    let id = ins.arg;
                    let target = code.targets[id as usize];
                    let argc = target.argc as usize;
                    c.language_instructions += 1;
                    let memory = self
                        .memory
                        .checked_add(target.memory as usize)
                        .ok_or(Fault::Memory)?;
                    if self.calls.len() + 1 >= b.depth as usize {
                        return Err(Fault::Stack);
                    }
                    if memory >= b.memory as usize {
                        return Err(Fault::Memory);
                    }
                    if argc > b.arguments as usize {
                        return Err(Fault::Arguments);
                    }
                    let base = u32::try_from(v.len() - argc).map_err(|_| Fault::Values)?;
                    // Account for the statement marker, Param, Add and Return.
                    // Leave faults to the scalar path for exact line attribution.
                    if !STEP
                        && let Some(slot) = target.adjusted_param
                        && c.language_instructions < b.instructions
                        && b.operations - c.internal_ops >= 4
                        && v.len() < b.values
                        && let Ok(value) = adjust(
                            v[base as usize + usize::from(slot)],
                            code.ops[target.entry as usize + 1].arg as i32,
                        )
                    {
                        r.max_depth = r.max_depth.max(self.calls.len() + 1);
                        r.max_memory = r.max_memory.max(memory);
                        c.internal_ops += 4;
                        c.pedagogical_steps += 2;
                        // A comparison against a literal immediately after a
                        // pure return has room for its temporary: argc >= 1
                        // and the callee already needed a free value slot.
                        if b.operations - c.internal_ops >= 3
                            && let [lit, cmp, test, ..] = &code.ops[*pc..]
                            && lit.op == Op::Load
                            && cmp.op == Op::Eq
                            && test.op == Op::Branch
                        {
                            c.internal_ops += 3;
                            c.language_instructions += 1;
                            v.truncate(base as usize);
                            *pc = if value == lit.arg as i32 {
                                *pc + 3
                            } else {
                                test.arg as usize
                            };
                        } else {
                            v[base as usize] = value;
                            v.truncate(base as usize + 1);
                        }
                        continue;
                    }
                    self.calls.push(Frame {
                        base,
                        mem_cost: target.memory,
                        return_pc: *pc as u32,
                        id,
                    });
                    self.memory = memory;
                    r.max_depth = r.max_depth.max(self.calls.len());
                    r.max_memory = r.max_memory.max(memory);
                    *pc = target.entry as usize;
                    if STEP {
                        return Ok(());
                    }
                }
                Op::Return => {
                    let Some(frame) = self.calls.pop() else {
                        r.status = Status::Finished;
                        return Ok(());
                    };
                    if STEP
                        && let Some(log) = log.as_deref_mut()
                        && let Some(entry) = log.entries.back_mut()
                    {
                        entry.popped = Some(frame);
                    }
                    let base = frame.base as usize;
                    if ins.arg != 0 {
                        let n = *v.last().unwrap();
                        v[base] = n;
                        v.truncate(base + 1);
                    } else {
                        v.truncate(base)
                    }
                    self.memory -= frame.mem_cost as usize;
                    *pc = frame.return_pc as usize;
                    if STEP {
                        return Ok(());
                    }
                }
            }
        }
    }
}
impl Code {
    pub fn run(&self, world: World, budget: Budget) -> Report {
        let mut state = State::new(world, !self.0.targets.is_empty());
        state.fast(&self.0, &budget);
        state.report
    }
    pub fn session(&self, world: World, budget: Budget, history: usize) -> Debugger {
        let state = State::new(world, !self.0.targets.is_empty());
        Debugger {
            code: self.clone(),
            initial: state.clone(),
            state,
            budget,
            history,
            points: BTreeSet::new(),
            paused: false,
            journal: Journal::default(),
        }
    }
}
#[derive(Debug, Serialize)]
pub struct Call<'a> {
    pub name: &'a str,
    pub params: &'a [String],
    pub values: &'a [i32],
    pub line: u32,
}
pub struct Debugger {
    code: Code,
    initial: State,
    state: State,
    budget: Budget,
    history: usize,
    points: BTreeSet<u32>,
    paused: bool,
    journal: Journal,
}
impl Debugger {
    pub fn report(&self) -> &Report {
        &self.state.report
    }
    pub fn line(&self) -> Option<u32> {
        if self.report().status == Status::Running {
            self.code.line(self.state.pc)
        } else {
            None
        }
    }
    pub fn breakpoints(&mut self) -> &mut BTreeSet<u32> {
        &mut self.points
    }
    pub fn stack_depth(&self) -> usize {
        self.state.calls.len()
    }
    pub fn stack(&self) -> impl DoubleEndedIterator<Item = Call<'_>> {
        self.state.calls.iter().map(|f| {
            let routine = &self.code.0.routines[f.id as usize];
            Call {
                name: &routine.name,
                params: &routine.params,
                values: &self.state.values[f.base as usize..f.base as usize + routine.params.len()],
                line: self.code.0.lines[f.return_pc as usize - 1],
            }
        })
    }
    pub fn reset(&mut self) {
        self.paused = false;
        self.state = self.initial.clone();
        self.journal.clear();
    }
    pub fn replace_world(&mut self, world: World) {
        self.initial = State::new(world, !self.code.0.targets.is_empty());
        self.reset()
    }
    pub fn history_bytes(&self) -> usize {
        self.journal.bytes()
    }
    pub fn history_byte_limit(&self) -> usize {
        self.journal.limit()
    }
    pub fn set_history_byte_limit(&mut self, bytes: usize) {
        self.journal.set_limit(bytes);
    }
    pub fn history_len(&self) -> usize {
        self.journal.entries.len()
    }
    pub fn step_forward(&mut self) -> bool {
        if self.report().status != Status::Running {
            return false;
        }
        self.paused = false;
        let log = if self.history != 0 && self.journal.limit() >= size_of::<Undo>() {
            self.journal.begin(&self.state, self.history);
            Some(&mut self.journal)
        } else {
            None
        };
        self.state
            .drive::<true, false>(&self.code.0, &self.budget, log);
        true
    }
    pub fn step_backward(&mut self) -> bool {
        let restored = self.journal.restore(&mut self.state);
        if restored {
            self.paused = false;
        }
        restored
    }
    // Only a source statement can hit a breakpoint. An implicit return,
    // the continuation of an expression and a second marker on the same
    // instruction are debugger steps, not fresh visits to that statement.
    fn at_breakpoint(&self) -> bool {
        !self.points.is_empty()
            && self.report().status == Status::Running
            && !self.state.after_marker
            && self.code.0.ops[self.state.pc].start
            && self.points.contains(&self.code.0.lines[self.state.pc])
    }
    fn until(&mut self, depth: usize) {
        while self.step_forward() {
            self.paused = self.at_breakpoint();
            if self.state.calls.len() < depth
                || (self.state.calls.len() == depth
                    && self
                        .code
                        .0
                        .ops
                        .get(self.state.pc)
                        .is_some_and(|i| i.boundary()))
                || self.paused
            {
                break;
            }
        }
    }
    pub fn step_over(&mut self) {
        self.until(self.state.calls.len())
    }
    pub fn step_out(&mut self) {
        if !self.state.calls.is_empty() {
            self.until(self.state.calls.len() - 1)
        }
    }
    // At a Count boundary each pure iteration has exactly 1 + k visible
    // steps. Skip only a prefix certain to be evicted from bounded history.
    // Failed budget checks leave every field untouched for scalar execution.
    fn skip_expired_rotations(&mut self) {
        let ins = self.code.0.ops[self.state.pc];
        if ins.op != Op::Count || ins.extra == 0 || ins.extra >= Instruction::PICK_PUT {
            return;
        }
        let n = self.state.values.last_mut().unwrap();
        let keep = self
            .history
            .min(self.journal.limit() / size_of::<Undo>())
            .div_ceil(1 + usize::from(ins.extra));
        if *n <= 0 || *n == INF || *n as usize <= keep {
            return;
        }
        let r = &mut self.state.report;
        if rotate_batch(
            &mut r.world,
            &mut r.counters,
            &self.budget,
            n,
            ins.extra,
            keep,
        ) {
            r.line = self.code.0.lines[self.state.pc];
        }
    }
    /// Run at most this many debugger steps, respecting the same breakpoints
    /// as resume. Zero is a no-op. The caller can yield between batches.
    pub fn run_steps(&mut self, limit: u32) -> u32 {
        self.run_steps_observed(limit, |_| {})
    }
    /// As run_steps, observing the final state of each visible step.
    pub fn run_steps_observed(&mut self, limit: u32, mut observe: impl FnMut(&Self)) -> u32 {
        let mut done = 0;
        while done < limit {
            if !self.paused && self.at_breakpoint() {
                self.paused = true;
                break;
            }
            if !self.step_forward() {
                break;
            }
            observe(self);
            done += 1;
        }
        // Report a breakpoint reached exactly at the end of this batch
        // before the next request can step past it.
        if limit != 0 && done == limit {
            self.paused = self.at_breakpoint();
        }
        done
    }
    pub fn paused_at_breakpoint(&self) -> bool {
        self.paused
    }
    pub fn can_step_backward(&self) -> bool {
        !self.journal.entries.is_empty()
    }

    pub fn resume(&mut self) {
        if (self.history == 0 || self.journal.limit() < size_of::<Undo>()) && self.points.is_empty()
        {
            if self.state.after_marker {
                self.step_forward();
            }
            self.state.fast(&self.code.0, &self.budget);
            return;
        }
        if self.points.is_empty() {
            while self.report().status == Status::Running {
                self.skip_expired_rotations();
                self.step_forward();
            }
            return;
        }
        loop {
            if !self.paused && self.at_breakpoint() {
                self.paused = true;
                return;
            }
            if !self.step_forward() {
                return;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/internal/machine.rs"]
mod acceptance;

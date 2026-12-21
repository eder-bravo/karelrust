use super::*;
use std::collections::{BTreeMap, BTreeSet};
type Result<T> = std::result::Result<T, Diagnostic>;

struct Linker<'a> {
    module: &'a Module,
    symbols: BTreeMap<&'a str, u32>,
    params: &'a [String],
    param_index: BTreeMap<&'a str, u32>,
    image: Image,
    line: u32,
    result: Type,
    loops: Vec<Loop>,
}
#[derive(Default)]
struct Loop {
    breaks: Vec<usize>,
    continues: Vec<usize>,
}

pub(super) fn check_name(name: &str, line: u32) -> Result<()> {
    if name.len() > 256
        || !name.starts_with(|c: char| c == '_' || c.is_alphabetic())
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
        || keyword_id(name).is_some()
        || matches!(
            name,
            "int" | "void" | "bool" | "program" | "class" | "define" | "import"
        )
    {
        return err(line, format!("invalid or reserved identifier {name}"));
    }
    Ok(())
}
pub(super) fn link(module: &Module) -> Result<Image> {
    if module.version != 1 || module.functions.len() > NODES {
        return err(0, "unsupported module version or size");
    }
    // A small initial allocation covers the common single-function programs.
    let capacity = (module.main.len() + module.functions.len())
        .saturating_mul(4)
        .clamp(32, 4096);
    let mut b = Linker {
        module,
        symbols: BTreeMap::new(),
        params: &[],
        param_index: BTreeMap::new(),
        line: 1,
        result: Type::Void,
        loops: vec![],
        image: Image {
            batch_transfers: false,
            ops: Vec::with_capacity(capacity),
            lines: Vec::with_capacity(capacity),
            routines: Vec::with_capacity(module.functions.len()),
            targets: Vec::with_capacity(module.functions.len()),
        },
    };
    for (id, f) in module.functions.iter().enumerate() {
        check_name(&f.name, f.line)?;
        let duplicate = if module.functions.len() <= 16 {
            module.functions[..id]
                .iter()
                .any(|prev| prev.name == f.name)
        } else {
            b.symbols.insert(&f.name, id as u32).is_some()
        };
        if duplicate {
            return err(f.line, "duplicate function");
        }
        if f.params.len() > 255 {
            return err(f.line, "too many parameters");
        }
        let mut seen = BTreeSet::new();
        for (i, param) in f.params.iter().enumerate() {
            check_name(param, f.line)?;
            let duplicate = if f.params.len() <= 16 {
                f.params[..i].contains(param)
            } else {
                !seen.insert(param)
            };
            if duplicate {
                return err(f.line, "duplicate parameter");
            }
        }
    }
    b.block(&module.main, 0)?;
    b.emit(Op::Halt);
    for f in &module.functions {
        let argc = f.params.len() as u8;
        b.image.targets.push(Target {
            entry: b.here(),
            argc,
            memory: argc.max(1),
            adjusted_param: None,
        });
        b.params = &f.params;
        b.param_index.clear();
        if f.params.len() > 16 {
            b.param_index.extend(
                f.params
                    .iter()
                    .enumerate()
                    .map(|(i, n)| (n.as_str(), i as u32)),
            );
        }
        b.result = f.result;
        b.line = f.line;
        let returns = b.block(&f.body, 0)?;
        if !returns && f.result != Type::Void {
            return err(f.line, "missing return on some paths");
        }
        if !returns {
            b.emit(Op::Return);
        }
        // A pure leaf containing just return succ(param) or pred(param).
        // Keep the scalar instructions for faults, limits and debugging.
        let target = b.image.targets.last_mut().unwrap();
        if let [param, add, ret] = &b.image.ops[target.entry as usize..]
            && param.op == Op::Param
            && add.op == Op::Add
            && ret.op == Op::Return
        {
            target.adjusted_param = Some(param.arg as u8);
        }
    }
    Ok(b.image)
}
impl Linker<'_> {
    fn emit(&mut self, op: impl Into<Instruction>) -> usize {
        let i = self.image.ops.len();
        // Unary operators are emitted immediately after their operand.
        // Retain both instructions for scalar stepping and budget boundaries.
        let op = op.into();
        if matches!(op.op, Op::Zero | Op::Add)
            && let Some(prev) = self.image.ops.last_mut()
            && prev.op == Op::Param
        {
            prev.extra = if op.op == Op::Zero {
                Instruction::PARAM_ZERO
            } else {
                Instruction::PARAM_ADD
            };
        }
        self.image.ops.push(op);
        self.image.lines.push(self.line);
        i
    }
    // Only Read uses this hint. Keep Branch in the image so that the
    // debugger and tight operation budgets can still execute it separately.
    fn branch(&mut self, test: usize, target: u32) -> Instruction {
        let move_follows = self
            .image
            .ops
            .get(test + 1)
            .is_some_and(|i| i.op == Op::Move && i.start);
        let prev = &mut self.image.ops[test - 1];
        if prev.op == Op::Read {
            // Offset from Branch. Zero disables fusion for long jumps.
            prev.extra = u16::try_from(target - test as u32).unwrap_or_default();
            if prev.arg == 0 && prev.extra != 0 && move_follows {
                prev.op = Op::FrontMove;
            }
        }
        Op::Branch.arg(target)
    }
    fn here(&self) -> u32 {
        self.image.ops.len() as u32
    }
    #[inline]
    fn check(&self, d: usize) -> Result<()> {
        if d > DEPTH || self.image.ops.len() > NODES * 4 {
            return err(self.line, "program too complex");
        }
        Ok(())
    }
    #[inline]
    fn value(&mut self, e: &Expr, t: Type, d: usize) -> Result<()> {
        let got = self.expr(e, d)?;
        if got != t {
            return err(self.line, format!("expected {t:?}, got {got:?}"));
        }
        Ok(())
    }
    fn expr(&mut self, e: &Expr, d: usize) -> Result<Type> {
        self.check(d)?;
        let (name, args) = match e {
            Expr::Number(n) => {
                if !(0..=MAX).contains(n) {
                    return err(self.line, "invalid literal");
                }
                self.emit(Op::Load.arg(*n as u32));
                return Ok(Type::Int);
            }
            Expr::Name(n) => {
                let slot = if self.params.len() <= 16 {
                    self.params.iter().position(|p| p == n).map(|i| i as u32)
                } else {
                    self.param_index.get(n.as_str()).copied()
                };
                if let Some(slot) = slot {
                    self.emit(Op::Param.arg(slot));
                    return Ok(Type::Int);
                }
                (n.as_str(), &[][..])
            }
            Expr::Apply(n, args) => (n.as_str(), args.as_slice()),
        };
        let id = if self.module.functions.len() <= 16 {
            self.module
                .functions
                .iter()
                .position(|f| f.name == name)
                .map(|i| i as u32)
        } else {
            self.symbols.get(name).copied()
        };
        if let Some(id) = id {
            let f = &self.module.functions[id as usize];
            if args.len() != f.params.len() {
                return err(self.line, "wrong number of arguments");
            }
            let result = f.result;
            for a in args {
                self.value(a, Type::Int, d + 1)?
            }
            self.emit(Op::Call.arg(id));
            return Ok(result);
        }
        if args.is_empty() {
            if let Some(i) = keyword_id(name).filter(|i| *i < 24) {
                if i >= 18 && !self.module.globals {
                    return err(self.line, "missing globals import");
                }
                self.emit(Op::Read.arg(i.into()));
                return Ok(if (18..22).contains(&i) {
                    Type::Int
                } else {
                    Type::Bool
                });
            }
            let op = match name {
                "turnleft" => Op::Left,
                "move" => Op::Move,
                "pickbeeper" => Op::Pick,
                "putbeeper" => Op::Put,
                "turnoff" => Op::Halt,
                "snapshot" if self.module.debug => Op::Snapshot,
                _ => {
                    return err(
                        self.line,
                        format!("unknown name or missing arguments: {name}"),
                    );
                }
            };
            self.emit(op);
            return Ok(Type::Void);
        }
        match (name, args) {
            ("!" | "iszero" | "isinfinite", [a]) => {
                self.value(a, if name == "!" { Type::Bool } else { Type::Int }, d + 1)?;
                self.emit(match name {
                    "!" => Op::Not,
                    "iszero" => Op::Zero,
                    _ => Op::Infinite,
                });
            }
            ("pred" | "succ", [a] | [a, Expr::Number(_)]) => {
                self.value(a, Type::Int, d + 1)?;
                let delta = match args.get(1) {
                    Some(Expr::Number(n)) => *n,
                    _ => 1,
                };
                if !(0..=MAX).contains(&delta) {
                    return err(self.line, "invalid increment");
                }
                self.emit(Op::Add.arg((if name == "pred" { -delta } else { delta }) as u32));
                return Ok(Type::Int);
            }
            ("&&" | "||", [a, b]) => {
                self.value(a, Type::Bool, d + 1)?;
                let i = self.emit(Op::Jump);
                self.value(b, Type::Bool, d + 1)?;
                let prev = &mut self.image.ops[i - 1];
                if prev.op == Op::Read && prev.arg < 18 {
                    prev.op = Op::ReadShort;
                    prev.extra = u16::from(name == "||");
                }
                self.image.ops[i] = Op::Short.arg(self.here()).extra(u16::from(name == "||"));
            }
            ("==" | "<" | "<=", [a, b]) => {
                let t = self.expr(a, d + 1)?;
                if t == Type::Void || t == Type::Bool && name != "==" {
                    return err(self.line, "invalid comparison");
                }
                self.value(b, t, d + 1)?;
                self.emit(match name {
                    "==" => Op::Eq,
                    "<" => Op::Less,
                    _ => Op::Le,
                });
            }
            _ => {
                return err(
                    self.line,
                    format!("unknown operation or wrong arguments: {name}"),
                );
            }
        }
        Ok(Type::Bool)
    }
    fn block(&mut self, body: &[Statement], d: usize) -> Result<bool> {
        self.check(d)?;
        let mut returns = false;
        for s in body {
            self.line = s.line;
            self.check(d)?;
            let start = self.here();
            match &s.kind {
                Kind::Invoke(call) => self.value(call, Type::Void, 0)?,
                Kind::If(cond, yes, _) | Kind::IfEmptyElse(cond, yes) => {
                    let no = s.kind.else_body();
                    self.value(cond, Type::Bool, 0)?;
                    let test = self.emit(Op::Jump);
                    let a = self.block(yes, d + 1)?;
                    let skip = no.map(|_| self.emit(Op::Jump));
                    self.image.ops[test] = self.branch(test, self.here());
                    let b = self.block(no.unwrap_or_default(), d + 1)?;
                    returns |= a && b;
                    if let Some(i) = skip {
                        self.image.ops[i] = Op::Jump.arg(self.here())
                    }
                }
                Kind::While(e, inner) | Kind::Repeat(e, inner) => {
                    let repeat = matches!(s.kind, Kind::Repeat(..));
                    self.value(e, if repeat { Type::Int } else { Type::Bool }, 0)?;
                    let test = self.emit(Op::Jump);
                    self.loops.push(Loop::default());
                    self.block(inner, d + 1)?;
                    self.line = s.line;
                    let next = self.emit(if repeat {
                        Op::Next.arg(test as u32)
                    } else {
                        Op::Jump.arg(start)
                    }) as u32;
                    let end = self.here();
                    let scope = self.loops.pop().unwrap();
                    for i in scope.breaks {
                        self.image.ops[i].arg = end
                    }
                    for i in scope.continues {
                        self.image.ops[i].arg = if repeat { next } else { start }
                    }
                    self.image.ops[test] = if repeat {
                        // A rotation-only body has no intermediate observations in batch mode.
                        let rotations = if inner.iter().all(|s| {
                            matches!(&s.kind,
                                Kind::Invoke(Expr::Name(n)|Expr::Apply(n,_)) if n=="turnleft"
                            )
                        }) {
                            // Long bodies keep scalar semantics and compact instructions.
                            u16::try_from(inner.len()).unwrap_or_default()
                        } else {
                            0
                        };
                        let hint = match &self.image.ops[test + 1..next as usize] {
                            [i] if i.op == Op::Pick => Instruction::PICK_BATCH,
                            [i] if i.op == Op::Put => Instruction::PUT_BATCH,
                            [a, b] if a.op == Op::Pick && b.op == Op::Put => Instruction::PICK_PUT,
                            [a, b] if a.op == Op::Put && b.op == Op::Pick => Instruction::PUT_PICK,
                            _ if rotations < Instruction::PICK_PUT => rotations,
                            _ => 0,
                        };
                        self.image.batch_transfers |= hint >= Instruction::PICK_PUT;
                        Op::Count.arg(end).extra(hint)
                    } else {
                        // A bare sensor and a single matching transfer only.
                        // Keep the branch and body for debugging and fault tails.
                        if test == start as usize + 1 && next as usize == test + 2 {
                            let action = self.image.ops[test + 1].op;
                            let sensor = &mut self.image.ops[test - 1];
                            if sensor.op == Op::Read
                                && matches!((sensor.arg, action), (6, Op::Pick) | (8, Op::Put))
                            {
                                sensor.arg |= Instruction::DRAIN;
                                self.image.batch_transfers = true;
                            }
                        }
                        self.branch(test, end)
                    };
                    if repeat {
                        self.emit(Op::Drop);
                    }
                }
                Kind::Break | Kind::Continue => {
                    let i = self.emit(Op::Jump);
                    let Some(scope) = self.loops.last_mut() else {
                        return err(s.line, "not inside a loop");
                    };
                    if matches!(s.kind, Kind::Break) {
                        scope.breaks.push(i)
                    } else {
                        scope.continues.push(i)
                    }
                }
                Kind::Return(v) => {
                    match v {
                        Some(e) if self.result != Type::Void => self.value(e, self.result, 0)?,
                        None if self.result == Type::Void => (),
                        _ => return err(s.line, "wrong return type"),
                    }
                    self.emit(Op::Return.arg(u32::from(v.is_some())));
                    returns = true
                }
            }
            self.image.ops[start as usize].start = true;
        }
        Ok(returns)
    }
}

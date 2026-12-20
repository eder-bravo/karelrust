//! Direct tree interpreter for small, validated differential cases only.
//! No bytecode, VM stack, batched rotations, cached transfers or wall index.
use karel_core::{
    BeeperCount, Counters, Direction, RuntimeErrorKind as Error, WallEdge, World, language::*,
};

enum Flow {
    Fault(Fault),
    Halt,
    Return(i32),
    Break,
    Continue,
    TooDeep,
}
use Flow::Fault as Fail;
type Eval<T> = Result<T, Flow>;
type Env<'a> = (&'a [String], &'a [i32]);
struct Tree<'a> {
    module: &'a Module,
    b: Budget,
    w: World,
    c: Counters,
    captures: Vec<Capture>,
    depth: usize,
    memory: usize,
    peak: (usize, usize),
}

fn visible(mut c: Counters) -> Counters {
    c.internal_ops = 0;
    c.pedagogical_steps = 0;
    c
}

pub fn check(module: &Module, world: World, b: Budget, actual: &Report) -> Result<(), String> {
    // VM-specific budgets (ops, value stack) are tested separately against stepping.
    if b.instructions > 10_000 {
        return Err("oracle requires a small instruction budget".into());
    }
    let mut t = Tree {
        module,
        b,
        w: world,
        c: Counters::default(),
        captures: vec![],
        depth: 0,
        memory: 0,
        peak: (0, 0),
    };
    let result = t.ready().and_then(|_| t.block(&module.main, (&[], &[])));
    let status = match result {
        Ok(()) | Err(Flow::Halt | Flow::Return(_)) => Status::Finished,
        Err(Fail(e)) => Status::Failed(e),
        Err(Flow::TooDeep) => return Err("oracle nesting guard".into()),
        _ => return Err("invalid loop control".into()),
    };
    let mut got = actual.clone();
    got.line = 0;
    got.counters = visible(got.counters);
    for s in &mut got.captures {
        s.counters = visible(s.counters);
    }
    let expected = Report {
        world: t.w,
        status,
        counters: t.c,
        line: 0,
        max_depth: t.peak.0,
        max_memory: t.peak.1,
        captures: t.captures,
    };
    if got != expected {
        return Err(format!("AST mismatch: expected {expected:?}, got {got:?}"));
    }
    Ok(())
}

impl Tree<'_> {
    fn ready(&self) -> Eval<()> {
        if self.c.language_instructions >= self.b.instructions {
            return Err(Fail(Fault::Instructions));
        }
        if self.b.depth == 0 {
            return Err(Fail(Fault::Stack));
        }
        Ok(())
    }
    fn charge(&mut self) -> Eval<()> {
        self.ready()?;
        self.c.language_instructions += 1;
        Ok(())
    }
    fn block(&mut self, body: &Block, env: Env) -> Eval<()> {
        for s in body {
            self.ready()?;
            match &s.kind {
                Kind::Invoke(e) => {
                    self.expr(e, env)?;
                }
                Kind::If(e, yes, _) | Kind::IfEmptyElse(e, yes) => {
                    let test = self.expr(e, env)?;
                    self.charge()?;
                    if test != 0 {
                        self.block(yes, env)?;
                        if !matches!(&s.kind,Kind::If(_,_,no) if no.is_empty()) {
                            self.charge()?;
                        }
                    } else if let Kind::If(_, _, no) = &s.kind {
                        self.block(no, env)?;
                    }
                }
                Kind::While(e, body) => loop {
                    let test = self.expr(e, env)?;
                    self.charge()?;
                    if test == 0 {
                        break;
                    }
                    match self.block(body, env) {
                        Err(Flow::Continue) => continue,
                        Err(Flow::Break) => break,
                        other => other?,
                    }
                    self.charge()?;
                },
                Kind::Repeat(e, body) => {
                    let mut n = self.expr(e, env)?;
                    loop {
                        self.charge()?;
                        if n <= 0 {
                            break;
                        }
                        match self.block(body, env) {
                            Err(Flow::Continue) => (),
                            Err(Flow::Break) => break,
                            other => other?,
                        }
                        self.charge()?;
                        if n != i32::MAX {
                            n -= 1
                        }
                    }
                }
                Kind::Break | Kind::Continue => {
                    self.charge()?;
                    return Err(if matches!(s.kind, Kind::Break) {
                        Flow::Break
                    } else {
                        Flow::Continue
                    });
                }
                Kind::Return(e) => {
                    let n = match e {
                        Some(e) => self.expr(e, env)?,
                        None => 0,
                    };
                    self.ready()?;
                    return Err(Flow::Return(n));
                }
            }
        }
        self.ready()
    }

    fn expr(&mut self, e: &Expr, env: Env) -> Eval<i32> {
        self.ready()?;
        let (name, args) = match e {
            Expr::Number(n) => return Ok(*n),
            Expr::Name(n) => {
                if let Some(i) = env.0.iter().position(|p| p == n) {
                    return Ok(env.1[i]);
                }
                (n.as_str(), &[][..])
            }
            Expr::Apply(n, a) => (n.as_str(), a.as_slice()),
        };
        if let Some(f) = self.module.functions.iter().find(|f| f.name == name) {
            let values = args
                .iter()
                .map(|a| self.expr(a, env))
                .collect::<Eval<Vec<_>>>()?;
            self.charge()?;
            let cost = values.len().max(1);
            if self.depth + 1 >= self.b.depth as usize {
                return Err(Fail(Fault::Stack));
            }
            if self.memory + cost >= self.b.memory as usize {
                return Err(Fail(Fault::Memory));
            }
            if values.len() > self.b.arguments as usize {
                return Err(Fail(Fault::Arguments));
            }
            if self.depth >= 24 {
                return Err(Flow::TooDeep);
            }
            self.depth += 1;
            self.memory += cost;
            self.peak = (self.peak.0.max(self.depth), self.peak.1.max(self.memory));
            let result = self.block(&f.body, (&f.params, &values));
            self.depth -= 1;
            self.memory -= cost;
            return match result {
                Err(Flow::Return(n)) => Ok(n),
                other => other.map(|_| 0),
            };
        }
        if args.is_empty() {
            return self.primitive(name);
        }
        let a = self.expr(&args[0], env)?;
        self.ready()?;
        Ok(match name {
            "!" | "iszero" => i32::from(a == 0),
            "isinfinite" => i32::from(a == i32::MAX),
            "pred" | "succ" => {
                if a == i32::MAX {
                    return Ok(a);
                }
                let delta = if args.len() == 2 {
                    self.expr(&args[1], env)?
                } else {
                    1
                };
                let n = if name == "pred" { a - delta } else { a + delta };
                if n > MAX {
                    return Err(Fail(Fault::Overflow));
                }
                if n < -MAX {
                    return Err(Fail(Fault::Underflow));
                }
                n
            }
            "&&" | "||" => {
                self.charge()?;
                if (a != 0) == (name == "||") {
                    a
                } else {
                    self.expr(&args[1], env)?
                }
            }
            "==" => i32::from(a == self.expr(&args[1], env)?),
            "<" => i32::from(a < self.expr(&args[1], env)?),
            "<=" => i32::from(a <= self.expr(&args[1], env)?),
            _ => unreachable!("validated operator {name}"),
        })
    }

    fn path(&self, d: Direction) -> Eval<karel_core::Coord> {
        let p = self.w.karel_pos();
        let next = self
            .w
            .neighbor(p, d)
            .ok_or(Fail(Fault::Action(Error::BlockedByBorder)))?;
        let edge = WallEdge::canonical(self.w.width(), self.w.height(), p, d).unwrap();
        if self.w.all_walls().contains(&edge) {
            return Err(Fail(Fault::Action(Error::BlockedByWall)));
        }
        Ok(next)
    }
    fn primitive(&mut self, name: &str) -> Eval<i32> {
        use Direction::*;
        let p = self.w.karel_pos();
        let d = self.w.karel_dir();
        let left = match d {
            North => West,
            West => South,
            South => East,
            East => North,
        };
        let right = match d {
            North => East,
            East => South,
            South => West,
            West => North,
        };
        let bag = self.w.karel_bag();
        let floor = self.w.beepers_at(p).unwrap();
        let number = |v: BeeperCount| match v {
            BeeperCount::Finite(n) if n <= MAX as u32 => n as i32,
            _ => i32::MAX,
        };
        let (count, limit, error) = match name {
            "move" => {
                let next = self.path(d)?;
                self.w.set_karel(next, d).unwrap();
                (&mut self.c.moves, self.b.moves, Fault::Moves)
            }
            "turnleft" => {
                self.w.set_karel(p, left).unwrap();
                (&mut self.c.turns, self.b.turns, Fault::Turns)
            }
            "pickbeeper" => {
                if floor.is_positive() && bag.as_finite().is_some_and(|n| n >= MAX as u32) {
                    return Err(Fail(Fault::Action(Error::BagOverflow)));
                }
                self.w
                    .try_pick_beeper()
                    .map_err(|e| Fail(Fault::Action(e)))?;
                (&mut self.c.picks, self.b.picks, Fault::Picks)
            }
            "putbeeper" => {
                if bag.is_positive() && floor.as_finite().is_some_and(|n| n >= MAX as u32) {
                    return Err(Fail(Fault::Action(Error::BeeperOverflow)));
                }
                self.w
                    .try_put_beeper()
                    .map_err(|e| Fail(Fault::Action(e)))?;
                (&mut self.c.puts, self.b.puts, Fault::Puts)
            }
            "turnoff" => return Err(Flow::Halt),
            "snapshot" => {
                if self.captures.len() >= self.b.snapshots {
                    return Err(Fail(Fault::Snapshots));
                }
                self.captures.push(Capture {
                    position: p,
                    direction: d,
                    bag,
                    counters: self.c,
                });
                return Ok(0);
            }
            "currentColumn" | "currentRow" => {
                let n = if name == "currentColumn" { p.x } else { p.y };
                return if n > MAX as u32 {
                    Err(Fail(Fault::Overflow))
                } else {
                    Ok(n as i32)
                };
            }
            "beepersInBeeperBag" => return Ok(number(bag)),
            "beepersOnFloor" => return Ok(number(floor)),
            _ => {
                return Ok(i32::from(match name {
                    "true" => true,
                    "false" => false,
                    "frontIsClear" => self.path(d).is_ok(),
                    "frontIsBlocked" => self.path(d).is_err(),
                    "leftIsClear" => self.path(left).is_ok(),
                    "leftIsBlocked" => self.path(left).is_err(),
                    "rightIsClear" => self.path(right).is_ok(),
                    "rightIsBlocked" => self.path(right).is_err(),
                    "anyBeepersInBeeperBag" => bag.is_positive(),
                    "noBeepersInBeeperBag" => !bag.is_positive(),
                    "nextToABeeper" => floor.is_positive(),
                    "notNextToABeeper" => !floor.is_positive(),
                    "facingNorth" => d == North,
                    "notFacingNorth" => d != North,
                    "facingSouth" => d == South,
                    "notFacingSouth" => d != South,
                    "facingEast" => d == East,
                    "notFacingEast" => d != East,
                    "facingWest" => d == West,
                    "notFacingWest" => d != West,
                    _ => unreachable!("validated primitive {name}"),
                }));
            }
        };
        *count += 1;
        let exceeded = *count > limit;
        self.charge()?;
        if exceeded {
            return Err(Fail(error));
        }
        Ok(0)
    }
}

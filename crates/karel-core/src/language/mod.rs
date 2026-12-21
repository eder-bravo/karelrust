//! Native language front end and deterministic competition execution.
//! The public, versioned Module is editable. Only checked, linked Code can run.
use serde::{Deserialize, Serialize};
use std::sync::Arc;
mod compile;
mod json;
pub mod judge;
pub mod legacy;
mod machine;
mod parse;
mod print;
pub mod xml;
pub use machine::*;
pub use parse::parse;
pub use print::{CheckedModule, format_source};

/// Maximum finite ReKarel integer. Values outside ±MAX are never silently wrapped.
pub const MAX: i32 = 999_999_999;
const INF: i32 = i32::MAX;
const DEPTH: usize = 48;
const NODES: usize = 100_000;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Dialect {
    Pascal,
    Java,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("line {line}: {message}")]
pub struct Diagnostic {
    pub line: u32,
    pub message: String,
}
#[cold]
#[inline(never)]
fn err<T>(line: u32, msg: impl Into<String>) -> Result<T, Diagnostic> {
    Err(Diagnostic {
        line,
        message: msg.into(),
    })
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Type {
    Void,
    Int,
    Bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    pub version: u8,
    pub globals: bool,
    pub debug: bool,
    pub functions: Vec<Function>,
    pub main: Block,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Function {
    pub name: String,
    pub params: Vec<String>,
    pub result: Type,
    pub body: Block,
    pub line: u32,
}
pub type Block = Vec<Statement>;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Statement {
    pub line: u32,
    pub kind: Kind,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Invoke(Expr),
    If(Expr, Block, Block),
    /// An explicit empty else still emits a jump on the true path. Keep
    /// the v1 meaning of If with an empty third field (no else).
    IfEmptyElse(Expr, Block),
    While(Expr, Block),
    Repeat(Expr, Block),
    Return(Option<Expr>),
    Break,
    Continue,
}
impl Kind {
    fn else_body(&self) -> Option<&[Statement]> {
        match self {
            Self::If(_, _, body) if !body.is_empty() => Some(body),
            Self::IfEmptyElse(..) => Some(&[]),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Expr {
    Number(i32),
    Name(String),
    Apply(String, Vec<Expr>),
}
#[derive(Debug, Clone)]
pub struct Code(Arc<Image>);
#[derive(Debug)]
struct Image {
    batch_transfers: bool,
    ops: Vec<Instruction>,
    targets: Vec<Target>,
    lines: Vec<u32>,
    routines: Vec<Routine>,
}
#[derive(Debug)]
struct Routine {
    name: String,
    params: Vec<String>,
}
#[derive(Debug, Clone, Copy)]
struct Target {
    entry: u32,
    argc: u8,
    memory: u8,
    adjusted_param: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Op {
    Move,
    Left,
    Pick,
    Put,
    Halt,
    Snapshot,
    Load,
    Param,
    Read,
    FrontMove,
    ReadShort,
    Not,
    Zero,
    Infinite,
    Add,
    Eq,
    Less,
    Le,
    Short,
    Branch,
    Jump,
    Count,
    Next,
    Drop,
    Call,
    Return,
}
#[derive(Clone, Copy, Debug)]
struct Instruction {
    op: Op,
    start: bool,
    extra: u16,
    arg: u32,
}
const _: () = assert!(std::mem::size_of::<Instruction>() == 8);
impl Op {
    fn arg(self, arg: u32) -> Instruction {
        Instruction {
            op: self,
            start: false,
            extra: 0,
            arg,
        }
    }
}
impl Instruction {
    // Bit 5 lies outside the 0..24 sensor range. Only a matching
    // while-loop may tag a read. Stepping always strips this hint.
    const DRAIN: u32 = 1 << 5;
    // Count hints above the rotation range identify transfer loops.
    const PICK_PUT: u16 = u16::MAX - 3;
    const PUT_PICK: u16 = u16::MAX - 2;
    const PICK_BATCH: u16 = u16::MAX - 1;
    const PUT_BATCH: u16 = u16::MAX;
    // Param-only hints for the immediately following unary operator.
    const PARAM_ZERO: u16 = 1;
    const PARAM_ADD: u16 = 2;

    fn extra(mut self, v: u16) -> Self {
        self.extra = v;
        self
    }
    fn boundary(self) -> bool {
        self.start || matches!(self.op, Op::Count | Op::Return | Op::Halt)
    }
}
impl From<Op> for Instruction {
    fn from(op: Op) -> Self {
        op.arg(0)
    }
}
pub fn compile(source: &str, language: Dialect) -> Result<Code, Diagnostic> {
    parse(source, language)?.into_code()
}
impl Module {
    pub fn compile(&self) -> Result<Code, Diagnostic> {
        let mut image = compile::link(self)?;
        image
            .routines
            .extend(self.functions.iter().map(|f| Routine {
                name: f.name.clone(),
                params: f.params.clone(),
            }));
        Ok(Code(Arc::new(image)))
    }
    /// Preserve symbols for the debugger without cloning a disposable tree.
    pub fn into_code(self) -> Result<Code, Diagnostic> {
        let mut image = match compile::link(&self) {
            Ok(value) => value,
            Err(error) => {
                crate::discard::rejected_module(self);
                return Err(error);
            }
        };
        image
            .routines
            .extend(self.functions.into_iter().map(|f| Routine {
                name: f.name,
                params: f.params,
            }));
        Ok(Code(Arc::new(image)))
    }
}
impl Code {
    pub fn op_count(&self) -> usize {
        self.0.ops.len()
    }
    pub fn line(&self, pc: usize) -> Option<u32> {
        self.0.lines.get(pc).copied()
    }
}
// Paired spellings. The first 18 indexes are the classic sensors, followed by globals.
macro_rules! spellings {
    ($($index:literal => ($java:literal, $pas:literal)),* $(,)?) => {
        fn keyword_id(name:&str)->Option<u8>{match name { $($java=>Some($index),)* _=>None }}
        fn to_pascal(name:&str)->Option<&'static str>{match name { $($java=>Some($pas),)* _=>None }}
        fn from_pascal(name:&str)->Option<&'static str>{match name { $($pas=>Some($java),)* _=>None }}
    };
}
spellings! {
    0 => ("frontIsClear", "frente-libre"),
    1 => ("frontIsBlocked", "frente-bloqueado"),
    2 => ("leftIsClear", "izquierda-libre"),
    3 => ("leftIsBlocked", "izquierda-bloqueada"),
    4 => ("rightIsClear", "derecha-libre"),
    5 => ("rightIsBlocked", "derecha-bloqueada"),
    6 => ("nextToABeeper", "junto-a-zumbador"),
    7 => ("notNextToABeeper", "no-junto-a-zumbador"),
    8 => ("anyBeepersInBeeperBag", "algun-zumbador-en-la-mochila"),
    9 => ("noBeepersInBeeperBag", "ningun-zumbador-en-la-mochila"),
    10 => ("facingNorth", "orientado-al-norte"),
    11 => ("facingSouth", "orientado-al-sur"),
    12 => ("facingEast", "orientado-al-este"),
    13 => ("facingWest", "orientado-al-oeste"),
    14 => ("notFacingNorth", "no-orientado-al-norte"),
    15 => ("notFacingSouth", "no-orientado-al-sur"),
    16 => ("notFacingEast", "no-orientado-al-este"),
    17 => ("notFacingWest", "no-orientado-al-oeste"),
    18 => ("beepersInBeeperBag", "zumbadores-en-la-mochila"),
    19 => ("beepersOnFloor", "zumbadores-del-piso"),
    20 => ("currentRow", "fila-actual"),
    21 => ("currentColumn", "columna-actual"),
    22 => ("true", "verdadero"),
    23 => ("false", "falso"),
    24 => ("turnoff", "apagate"),
    25 => ("turnleft", "gira-izquierda"),
    26 => ("move", "avanza"),
    27 => ("pickbeeper", "coge-zumbador"),
    28 => ("putbeeper", "deja-zumbador"),
    29 => ("snapshot", "captura-estado"),
    30 => ("succ", "sucede"),
    31 => ("pred", "precede"),
    32 => ("iszero", "es-cero"),
    33 => ("isinfinite", "es-infinito"),
    34 => ("if", "si"),
    35 => ("else", "sino"),
    36 => ("while", "mientras"),
    37 => ("iterate", "repetir"),
    38 => ("break", "rompe"),
    39 => ("continue", "continua"),
    40 => ("return", "regresa"),
    41 => ("!", "no"),
    42 => ("&&", "y"),
    43 => ("||", "o"),
}

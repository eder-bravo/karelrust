//! Validation borrows trees before it knows their depth. On early return,
//! Rust's default recursive drop glue could exhaust the thread stack.
use crate::{
    Cond, Program, Stmt,
    language::{Expr, Kind, Module},
};

#[derive(Debug)]
pub(crate) struct OwnedProgram(pub Program);

impl Drop for OwnedProgram {
    fn drop(&mut self) {
        let pending = &mut self.0.body;
        let mut conditions = Vec::new();
        while let Some(s) = pending.pop() {
            match s {
                Stmt::Sequence { mut body, .. } => pending.append(&mut body),
                Stmt::Repeat { body, .. } => pending.push(*body),
                Stmt::While { cond, body, .. }
                | Stmt::If {
                    cond,
                    then_branch: body,
                    ..
                } => {
                    conditions.push(cond);
                    pending.push(*body);
                }
                Stmt::IfElse {
                    cond,
                    then_branch,
                    else_branch,
                    ..
                } => {
                    conditions.push(cond);
                    pending.push(*then_branch);
                    pending.push(*else_branch);
                }
                Stmt::Move { .. }
                | Stmt::TurnLeft { .. }
                | Stmt::TurnOff { .. }
                | Stmt::PickBeeper { .. }
                | Stmt::PutBeeper { .. } => continue,
            }
            while let Some(c) = conditions.pop() {
                match c {
                    Cond::Not(inner) => conditions.push(*inner),
                    Cond::And(a, b) | Cond::Or(a, b) => {
                        conditions.push(*a);
                        conditions.push(*b);
                    }
                    _ => {}
                }
            }
        }
    }
}

#[cold]
pub(crate) fn rejected_module(mut m: Module) {
    let mut expressions = Vec::new();
    for block in std::iter::once(&mut m.main).chain(m.functions.iter_mut().map(|f| &mut f.body)) {
        while let Some(stmt) = block.pop() {
            match stmt.kind {
                Kind::If(e, mut yes, mut no) => {
                    block.append(&mut yes);
                    block.append(&mut no);
                    expressions.push(e);
                }
                Kind::While(e, mut body)
                | Kind::Repeat(e, mut body)
                | Kind::IfEmptyElse(e, mut body) => {
                    block.append(&mut body);
                    expressions.push(e);
                }
                Kind::Invoke(e) | Kind::Return(Some(e)) => expressions.push(e),
                Kind::Break | Kind::Continue | Kind::Return(None) => continue,
            }
            while let Some(e) = expressions.pop() {
                if let Expr::Apply(_, mut args) = e {
                    expressions.append(&mut args);
                }
            }
        }
    }
}

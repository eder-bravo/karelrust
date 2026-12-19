//! Structured Karel AST: programs, statements, and sensor conditions.
//!
//! Designed so visual UIs and fixtures can construct programs directly without
//! requiring a text parser.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Optional stable identifier linking an AST node back to a UI block or fixture entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub u32);

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// Top-level structured Karel program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program {
    pub body: Vec<Stmt>,
}

impl Program {
    /// Creates a program from a list of top-level statements.
    pub fn new(body: Vec<Stmt>) -> Self {
        Self { body }
    }
}

/// Structured Karel statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stmt {
    Move {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_id: Option<NodeId>,
    },
    TurnLeft {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_id: Option<NodeId>,
    },
    PickBeeper {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_id: Option<NodeId>,
    },
    PutBeeper {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_id: Option<NodeId>,
    },
    TurnOff {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_id: Option<NodeId>,
    },
    Sequence {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_id: Option<NodeId>,
        body: Vec<Stmt>,
    },
    If {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_id: Option<NodeId>,
        cond: Cond,
        then_branch: Box<Stmt>,
    },
    IfElse {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_id: Option<NodeId>,
        cond: Cond,
        then_branch: Box<Stmt>,
        else_branch: Box<Stmt>,
    },
    Repeat {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_id: Option<NodeId>,
        count: u32,
        body: Box<Stmt>,
    },
    While {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        node_id: Option<NodeId>,
        cond: Cond,
        body: Box<Stmt>,
    },
}

impl Stmt {
    /// Returns the optional [`NodeId`] attached to this statement.
    pub fn node_id(&self) -> Option<NodeId> {
        match self {
            Stmt::Move { node_id }
            | Stmt::TurnLeft { node_id }
            | Stmt::PickBeeper { node_id }
            | Stmt::PutBeeper { node_id }
            | Stmt::TurnOff { node_id }
            | Stmt::Sequence { node_id, .. }
            | Stmt::If { node_id, .. }
            | Stmt::IfElse { node_id, .. }
            | Stmt::Repeat { node_id, .. }
            | Stmt::While { node_id, .. } => *node_id,
        }
    }

    pub const fn mv() -> Self {
        Stmt::Move { node_id: None }
    }

    pub const fn turn_left() -> Self {
        Stmt::TurnLeft { node_id: None }
    }

    pub const fn pick_beeper() -> Self {
        Stmt::PickBeeper { node_id: None }
    }

    pub const fn put_beeper() -> Self {
        Stmt::PutBeeper { node_id: None }
    }

    pub const fn turn_off() -> Self {
        Stmt::TurnOff { node_id: None }
    }

    pub fn sequence(body: Vec<Stmt>) -> Self {
        Stmt::Sequence {
            node_id: None,
            body,
        }
    }

    pub fn if_then(cond: Cond, then_branch: Stmt) -> Self {
        Stmt::If {
            node_id: None,
            cond,
            then_branch: Box::new(then_branch),
        }
    }

    pub fn if_else(cond: Cond, then_branch: Stmt, else_branch: Stmt) -> Self {
        Stmt::IfElse {
            node_id: None,
            cond,
            then_branch: Box::new(then_branch),
            else_branch: Box::new(else_branch),
        }
    }

    pub fn repeat(count: u32, body: Stmt) -> Self {
        Stmt::Repeat {
            node_id: None,
            count,
            body: Box::new(body),
        }
    }

    pub fn while_do(cond: Cond, body: Stmt) -> Self {
        Stmt::While {
            node_id: None,
            cond,
            body: Box::new(body),
        }
    }
}

/// Classic Karel boolean sensors plus compositional boolean combinators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cond {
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
    Not(Box<Cond>),
    And(Box<Cond>, Box<Cond>),
    Or(Box<Cond>, Box<Cond>),
}

impl std::ops::Not for Cond {
    type Output = Self;

    fn not(self) -> Self::Output {
        Cond::Not(Box::new(self))
    }
}

impl Cond {
    pub fn and(left: Cond, right: Cond) -> Self {
        Cond::And(Box::new(left), Box::new(right))
    }

    pub fn or(left: Cond, right: Cond) -> Self {
        Cond::Or(Box::new(left), Box::new(right))
    }
}

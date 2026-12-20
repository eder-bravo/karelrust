use super::*;
use crate::{Program, Stmt};
#[test]
fn exact_rotation_costs() {
    for (body, expected) in [
        (Stmt::turn_left(), Some((7, 14, 2))),
        (
            Stmt::sequence(vec![Stmt::turn_left(); 3]),
            Some((21, 63, 3)),
        ),
        (Stmt::sequence(vec![]), None),
        (
            Stmt::sequence(vec![Stmt::turn_left(), Stmt::turn_off()]),
            None,
        ),
    ] {
        let p = ValidatedProgram::new(Program::new(vec![body])).unwrap();
        assert_eq!(turn_cost(&p, p.arena().root_children[0], 7), expected);
    }
}

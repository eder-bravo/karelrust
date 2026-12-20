use super::*;
#[test]
fn independent_rotation_budget_model() {
    for k in 1..=4u16 {
        for available in 0..35 {
            for keep in 0..5 {
                for (ops, turns, instructions) in [
                    (available, 100, 100),
                    (100, available, 100),
                    (100, 100, available),
                ] {
                    let mut w = World::new(
                        1,
                        1,
                        Coord::new(1, 1),
                        Direction::East,
                        BeeperCount::Infinite,
                    )
                    .unwrap();
                    let mut c = Counters {
                        internal_ops: 7,
                        turns: 2,
                        language_instructions: 4,
                        ..Default::default()
                    };
                    let b = Budget {
                        operations: 7 + ops,
                        turns: turns + 2,
                        instructions: instructions + 4,
                        ..Default::default()
                    };
                    let mut n = 6;
                    let changed = rotate_batch(&mut w, &mut c, &b, &mut n, k, keep);
                    let cost = u64::from(k);
                    let mut expected = 0u64;
                    for steps in 1..=6 {
                        if steps * (cost + 2) <= instructions
                            && steps * cost <= turns
                            && steps * (2 + 2 * cost) <= ops
                        {
                            expected = steps;
                        }
                    }
                    let done = expected.saturating_sub(keep as u64);
                    assert_eq!(changed, done != 0);
                    assert_eq!(n, 6 - done as i32);
                    assert_eq!(c.internal_ops, 7 + done * (2 + 2 * cost));
                    assert_eq!(c.turns, 2 + done * cost);
                    assert_eq!(c.language_instructions, 4 + done * (cost + 2));
                    assert_eq!(c.pedagogical_steps, done * (cost + 1));
                    assert_eq!(
                        w.karel_dir(),
                        [
                            Direction::East,
                            Direction::North,
                            Direction::West,
                            Direction::South
                        ][(done * cost % 4) as usize]
                    );
                }
            }
        }
    }
}
#[test]
fn exact_integer_domain() {
    assert_eq!(adjust(MAX - 1, 1), Ok(MAX));
    assert_eq!(adjust(-MAX + 1, -1), Ok(-MAX));
    assert_eq!(adjust(MAX, 1), Err(Fault::Overflow));
    assert_eq!(adjust(-MAX, -1), Err(Fault::Underflow));
    assert_eq!(adjust(INF, -1), Ok(INF));
    let m = MAX as u32;
    let mut w = World::new_with_bounds(
        m,
        m,
        Coord::new(m, m),
        Direction::North,
        BeeperCount::Finite(m),
        crate::WorldBounds {
            max_width: m,
            max_height: m,
        },
    )
    .unwrap();
    w.set_beepers(w.karel_pos(), BeeperCount::Finite(987))
        .unwrap();
    assert_eq!(read(&w, 18), Ok(MAX));
    assert_eq!(read(&w, 19), Ok(987));
    assert_eq!(read(&w, 20), Ok(MAX));
    assert_eq!(read(&w, 21), Ok(MAX));
    assert_eq!(number(BeeperCount::Finite(m + 1)), INF);
}

#[test]
fn branch_hints_preserve_step_targets() {
    let c=compile("class program{ void f(n){if(iszero(n))return;f(pred(n));}program(){if(frontIsClear())move();if(frontIsClear() && facingNorth())turnleft();turnoff();}}",Dialect::Java).unwrap();
    let ops = &c.0.ops;
    let index = ops.iter().position(|i| i.op == Op::FrontMove).unwrap();
    assert_eq!(ops[index].arg, 0);
    assert!(ops[index + 1].op == Op::Branch);
    assert!(ops[index + 2].op == Op::Move);
    assert_eq!(
        ops[index + 1].arg as usize,
        index + 1 + usize::from(ops[index].extra)
    );
    assert!(ops.iter().any(|i| i.op == Op::ReadShort));
    let hints: Vec<_> = ops
        .iter()
        .filter(|i| i.op == Op::Param)
        .map(|i| i.extra)
        .collect();
    assert_eq!(hints, [Instruction::PARAM_ZERO, Instruction::PARAM_ADD]);
}

#[test]
fn only_simple_adjusted_returns_are_marked() {
    let code = compile(
        "class program{
        int first(a,b){return succ(a);}
        int second(a,b){return pred(b,3);}
        int identity(n){return n;}
        int constant(n){return succ(3);}
        int nested(n){return succ(succ(n));}
        bool check(n){return iszero(n);}
        void action(n){turnleft();}
        program(){turnoff();}
    }",
        Dialect::Java,
    )
    .unwrap();
    let slots: Vec<_> = code.0.targets.iter().map(|t| t.adjusted_param).collect();
    assert_eq!(slots, [Some(0), Some(1), None, None, None, None, None]);
}

//! Search the 3x3 mazes by increasing wall count. Read an optional Java file.
//! The specification is independent of how the candidate chooses its route.
use karel_core::{
    BeeperCount::Finite,
    Coord,
    Direction::{self, East, North},
    World,
    language::{Budget, Dialect, Status, compile},
};
use std::collections::{BTreeMap, VecDeque};
const START: Coord = Coord::new(1, 1);
const GOAL: Coord = Coord::new(3, 3);

fn shortest_path(w: &World) -> Option<Vec<Coord>> {
    let mut queue = VecDeque::from([START]);
    let mut prev = BTreeMap::from([(START, START)]);
    while let Some(p) = queue.pop_front() {
        if p == GOAL {
            let mut path = vec![p];
            let mut at = p;
            while at != START {
                at = prev[&at];
                path.push(at);
            }
            path.reverse();
            return Some(path);
        }
        for d in Direction::all() {
            if let Some(q) = w.neighbor(p, d)
                && !prev.contains_key(&q)
                && !w.has_internal_wall(p, d).unwrap()
            {
                prev.insert(q, p);
                queue.push_back(q);
            }
        }
    }
    None
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source=match std::env::args_os().nth(1){
        Some(path)=>std::fs::read_to_string(path)?,
        None=>"class program {program(){while(notNextToABeeper()){if(frontIsClear())move();else turnleft();}turnoff();}}".into(),
    };
    let code = compile(&source, Dialect::Java)?;
    let mut base = World::new(3, 3, START, East, Finite(0))?;
    base.set_beepers(GOAL, Finite(1))?;
    let mut edges = Vec::new();
    for x in 1..=3 {
        for y in 1..=3 {
            let p = Coord::new(x, y);
            for d in [East, North] {
                if base.neighbor(p, d).is_some() {
                    edges.push((p, d));
                }
            }
        }
    }
    let budget = Budget {
        instructions: 256,
        ..Default::default()
    };
    let mut tested = 0;
    for count in 0..=edges.len() {
        for mask in 0..(1usize << edges.len()) {
            if mask.count_ones() as usize != count {
                continue;
            }
            let mut w = base.clone();
            for (i, &(p, d)) in edges.iter().enumerate() {
                if mask & (1 << i) != 0 {
                    w.add_wall(p, d)?;
                }
            }
            let Some(path) = shortest_path(&w) else {
                continue;
            };
            tested += 1;
            let r = code.run(w.clone(), budget);
            if r.status != Status::Finished || r.world.karel_pos() != GOAL {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "tested":tested,"source":source,"budget":budget,"initial":w,
                        "wall_count":count,"path":path,"status":r.status,"final_position":r.world.karel_pos(),
                        "instructions":r.counters.language_instructions
                    }))?
                );
                return Ok(());
            }
        }
    }
    println!("Sin fallos en los {tested} laberintos alcanzables de 3 × 3.");
    Ok(())
}

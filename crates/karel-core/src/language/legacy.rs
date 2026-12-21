//! Binary Karel OMI worlds, evaluation rules and explicit XML projection.
//! Format reference: https://github.com/omegaup/karel.js/blob/main/js/karel.js
use super::{Budget, Code, Status, xml::Case};
use crate::{BeeperCount, Coord, Direction, Direction::*, World, WorldBounds};
use serde::{Deserialize, Serialize};

const WORLD_BOUNDS: WorldBounds = WorldBounds {
    max_width: 1000,
    max_height: 1000,
};

fn words(bytes: &[u8], header: usize) -> Result<Vec<u16>, String> {
    // Each count is a 16-bit word. Check size before allocating.
    if !bytes.len().is_multiple_of(2)
        || bytes.len() / 2 < header
        || bytes.len() / 2 > header + 6 * usize::from(u16::MAX)
    {
        return Err("invalid legacy file length".into());
    }
    Ok(bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|w| u16::from_le_bytes([w[0], w[1]]))
        .collect())
}
fn count(n: u16) -> BeeperCount {
    if n == u16::MAX {
        BeeperCount::Infinite
    } else {
        BeeperCount::Finite(n.into())
    }
}
fn point(row: &[u16]) -> Coord {
    Coord::new(row[0].into(), row[1].into())
}

pub fn read_world(mdo: &[u8]) -> Result<World, String> {
    if !mdo.starts_with(b"KAREL OMI.") {
        return Err("invalid MDO signature".into());
    }
    let m = words(mdo, 15)?;
    if !(1..=4).contains(&m[11]) {
        return Err("invalid MDO heading".into());
    }
    let walls = usize::from(m[12]);
    let piles = usize::from(m[13]);
    if m.len() != 15 + 3 * (walls + piles) {
        return Err("invalid MDO record count".into());
    }
    let mut world = World::new_with_bounds(
        m[6].into(),
        m[7].into(),
        point(&m[9..]),
        [West, North, East, South][usize::from(m[11] % 4)],
        count(m[8]),
        WORLD_BOUNDS,
    )
    .map_err(|e| e.to_string())?;
    let (edges, beepers) = m[15..].split_at(3 * walls);
    for row in edges.as_chunks::<3>().0 {
        let p = point(row);
        if !world.contains(p) || row[2] > 15 {
            return Err("invalid MDO wall".into());
        }
        for (bit, dir) in [North, East, South, West].into_iter().enumerate() {
            // Perimeter walls are explicit in MDO and implicit in World.
            if row[2] & (1 << bit) != 0 && world.neighbor(p, dir).is_some() {
                world.add_wall(p, dir).map_err(|e| e.to_string())?;
            }
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for row in beepers.as_chunks::<3>().0 {
        if !seen.insert(point(row)) {
            return Err("duplicate MDO pile".into());
        }
        world
            .set_beepers(point(row), count(row[2]))
            .map_err(|e| e.to_string())?;
    }
    Ok(world)
}

/// KEC uses zero-based N/E/S/W for its goal, MDO uses 1 through 4.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Rules {
    pub instructions: Option<u16>,
    pub moves: Option<u16>,
    pub turns: Option<u16>,
    pub picks: Option<u16>,
    pub puts: Option<u16>,
    pub max_bag: Option<u16>,
    pub max_cell: Option<u16>,
    pub position: Option<Coord>,
    pub direction: Option<Direction>,
    pub cells: Vec<(Coord, BeeperCount)>,
}
fn amount(n: BeeperCount) -> Result<u16, String> {
    match n {
        BeeperCount::Infinite => Ok(u16::MAX),
        BeeperCount::Finite(v) if v < 65535 => Ok(v as u16),
        _ => Err("legacy 65535 is reserved for infinity".into()),
    }
}
fn heading(d: Direction) -> u16 {
    match d {
        North => 0,
        East => 1,
        South => 2,
        West => 3,
    }
}
fn pack(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|n| n.to_le_bytes()).collect()
}

pub fn write_world(w: &World) -> Result<Vec<u8>, String> {
    w.validate_with_bounds(WORLD_BOUNDS)
        .map_err(|e| e.to_string())?;
    let mut data = b"KAREL OMI.".to_vec();
    let mut edges = std::collections::BTreeMap::<Coord, u16>::new();
    // Legacy editors may draw only the indicated side of a wall.
    for edge in w.all_walls() {
        let p = edge.coord;
        let (q, here, there) = match edge.side {
            crate::WallSide::North => (Coord::new(p.x, p.y + 1), 1, 4),
            crate::WallSide::East => (Coord::new(p.x + 1, p.y), 2, 8),
        };
        *edges.entry(p).or_default() |= here;
        *edges.entry(q).or_default() |= there;
    }
    for x in 1..=w.width() {
        *edges.entry(Coord::new(x, 1)).or_default() |= 4;
        *edges.entry(Coord::new(x, w.height())).or_default() |= 1;
    }
    for y in 1..=w.height() {
        *edges.entry(Coord::new(1, y)).or_default() |= 8;
        *edges.entry(Coord::new(w.width(), y)).or_default() |= 2;
    }
    let p = w.karel_pos();
    data.extend(pack(&[
        1,
        w.width() as u16,
        w.height() as u16,
        amount(w.karel_bag())?,
        p.x as u16,
        p.y as u16,
        heading(w.karel_dir()) + 1,
        edges
            .len()
            .try_into()
            .map_err(|_| "too many MDO wall records")?,
        w.all_beepers()
            .len()
            .try_into()
            .map_err(|_| "too many MDO piles")?,
        0,
    ]));
    for (p, bits) in edges {
        data.extend(pack(&[p.x as u16, p.y as u16, bits]));
    }
    for (&p, &n) in w.all_beepers() {
        data.extend(pack(&[p.x as u16, p.y as u16, amount(n)?]));
    }
    Ok(data)
}
impl Rules {
    pub fn decode(w: &World, bytes: &[u8]) -> Result<Self, String> {
        let k = words(bytes, 30)?;
        if k[..30].iter().step_by(3).any(|&flag| flag > 1) {
            return Err("invalid KEC flag".into());
        }
        let n = if k[27] != 0 { usize::from(k[28]) } else { 0 };
        if k.len() != 30 + 3 * n {
            return Err("invalid KEC record count".into());
        }
        let field = |i: usize| (k[i] != 0).then_some(k[i + 1]);
        let direction = field(24)
            .map(|id| {
                [North, East, South, West]
                    .get(id as usize)
                    .copied()
                    .ok_or("invalid KEC heading")
            })
            .transpose()?;
        let rules = Self {
            instructions: field(0),
            moves: field(3),
            turns: field(6),
            picks: field(9),
            puts: field(12),
            max_bag: field(15),
            max_cell: field(18),
            position: field(21).map(|_| point(&k[22..])),
            direction,
            cells: k[30..]
                .as_chunks::<3>()
                .0
                .iter()
                .map(|row| (point(row), count(row[2])))
                .collect(),
        };
        rules.validate(w)?;
        Ok(rules)
    }
    fn validate(&self, w: &World) -> Result<(), String> {
        if self.position.is_some_and(|p| !w.contains(p)) {
            return Err("invalid KEC position".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        for &(p, n) in &self.cells {
            if !w.contains(p) || !seen.insert(p) {
                return Err("invalid or duplicate KEC cell".into());
            }
            amount(n)?;
        }
        Ok(())
    }
    pub fn encode(&self, w: &World) -> Result<Vec<u8>, String> {
        w.validate_with_bounds(WORLD_BOUNDS)
            .map_err(|e| e.to_string())?;
        self.validate(w)?;
        let mut k = vec![0u16; 30];
        for (row, opt) in [
            self.instructions,
            self.moves,
            self.turns,
            self.picks,
            self.puts,
            self.max_bag,
            self.max_cell,
        ]
        .into_iter()
        .enumerate()
        {
            if let Some(n) = opt {
                k[row * 3] = 1;
                k[row * 3 + 1] = n;
            }
        }
        if let Some(p) = self.position {
            k[21..24].copy_from_slice(&[1, p.x as u16, p.y as u16]);
        }
        if let Some(d) = self.direction {
            k[24] = 1;
            k[25] = heading(d);
        }
        if !self.cells.is_empty() {
            k[27] = 1;
            k[28] = self
                .cells
                .len()
                .try_into()
                .map_err(|_| "too many KEC cells")?;
        }
        for &(p, n) in &self.cells {
            k.extend([p.x as u16, p.y as u16, amount(n)?]);
        }
        Ok(pack(&k))
    }
    fn budget(&self) -> Budget {
        let mut b = Budget::default();
        for (limit, opt) in [
            (&mut b.instructions, self.instructions),
            (&mut b.moves, self.moves),
            (&mut b.turns, self.turns),
            (&mut b.picks, self.picks),
            (&mut b.puts, self.puts),
        ] {
            if let Some(v) = opt {
                *limit = v.into()
            }
        }
        b
    }
    /// Check initial and intermediate maxima, then all selected final goals.
    pub fn matches(&self, code: &Code, w: World) -> Result<bool, String> {
        self.validate(&w)?;
        let over = |n: BeeperCount, cap: Option<u16>| {
            cap.is_some_and(|m| m != u16::MAX && n.as_finite().is_none_or(|v| v > u32::from(m)))
        };
        if over(w.karel_bag(), self.max_bag)
            || w.all_beepers().values().any(|&n| over(n, self.max_cell))
        {
            return Ok(false);
        }
        let success = |r: &super::Report| {
            r.status == Status::Finished
                && self.position.is_none_or(|p| p == r.world.karel_pos())
                && self.direction.is_none_or(|d| d == r.world.karel_dir())
                && self
                    .cells
                    .iter()
                    .all(|&(p, n)| r.world.beepers_at(p) == Ok(n))
        };
        if self.max_bag.is_none() && self.max_cell.is_none() {
            return Ok(success(&code.run(w, self.budget())));
        }
        let mut session = code.session(w, self.budget(), 0);
        while session.step_forward() {
            let w = &session.report().world;
            if over(w.karel_bag(), self.max_bag) || over(w.beepers_at_karel(), self.max_cell) {
                return Ok(false);
            }
        }
        Ok(success(session.report()))
    }
}

/// XML projection for existing editors. Use Rules for grading, since XML
/// input selectors describe where to look, not the expected answers.
pub fn import(mdo: &[u8], kec: Option<&[u8]>) -> Result<Case, String> {
    let world = read_world(mdo)?;
    let rules = kec
        .map(|k| Rules::decode(&world, k))
        .transpose()?
        .unwrap_or_default();
    if rules.max_bag.is_some() || rules.max_cell.is_some() {
        return Err("KEC beeper limits require binary grading".into());
    }
    let mut case = Case {
        world,
        budget: rules.budget(),
        world_name: "mundo_0".into(),
        program_name: "p1".into(),
        version: "1.0".into(),
        dumps: Default::default(),
        cells: rules.cells.into_iter().map(|(p, _)| p).collect(),
    };
    for (enabled, key) in [
        (rules.position.is_some(), "POSICION"),
        (rules.direction.is_some(), "ORIENTACION"),
        (!case.cells.is_empty(), "MUNDO"),
    ] {
        if enabled {
            case.dumps.insert(key.into());
        }
    }
    Ok(case)
}

#[cfg(test)]
mod bounds_tests {
    use super::words;

    #[test]
    fn binary_headers_and_maximum_record_counts() {
        for header in [15, 30] {
            let limit = header + 6 * usize::from(u16::MAX);
            for n in [0, header - 1, header, limit, limit + 1, limit + 2] {
                assert_eq!(
                    words(&vec![0; n * 2], header).is_ok(),
                    (header..=limit).contains(&n)
                );
            }
            assert!(words(&vec![0; header * 2 + 1], header).is_err());
        }
    }
}

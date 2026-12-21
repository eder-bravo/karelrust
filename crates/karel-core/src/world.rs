//! Karel world representation: 1-based grid, directions, bilateral walls, and beepers.
//!
//! Coordinates use 1-based `(x, y)` indexing with `(1, 1)` at the bottom-left corner:
//! `x` grows east (right) and `y` grows north (up).
//!
//! All collections use ordered containers (`BTreeMap`, `BTreeSet`) and canonical
//! representations:
//! - Zero-beeper cells are never stored in `beepers`.
//! - Internal walls are normalized to `(coord, East | North)` so every wall is
//!   bilateral by construction.
//! - Outer perimeter borders are implicitly blocked and cannot be stored as internal walls.
//!
//! Every mutating operation validates preconditions and uses checked arithmetic so
//! errors leave the world strictly unmodified.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, RuntimeErrorKind};
use crate::limits::WorldBounds;

/// 1-based grid coordinate where `(1, 1)` is the bottom-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Coord {
    pub x: u32,
    pub y: u32,
}

impl Coord {
    /// Creates a new coordinate.
    pub const fn new(x: u32, y: u32) -> Self {
        Self { x, y }
    }
}

impl Ord for Coord {
    #[inline]
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let a = ((self.x as u64) << 32) | (self.y as u64);
        let b = ((other.x as u64) << 32) | (other.y as u64);
        a.cmp(&b)
    }
}

impl PartialOrd for Coord {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Coord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

/// Cardinal compass direction Karel can face.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Direction {
    North,
    East,
    South,
    West,
}

impl Direction {
    /// All four cardinal directions in clockwise order starting at North.
    pub const fn all() -> [Direction; 4] {
        [
            Direction::North,
            Direction::East,
            Direction::South,
            Direction::West,
        ]
    }

    /// Rotates 90 degrees counter-clockwise.
    pub const fn turn_left(self) -> Self {
        match self {
            Direction::North => Direction::West,
            Direction::West => Direction::South,
            Direction::South => Direction::East,
            Direction::East => Direction::North,
        }
    }

    /// Rotates 90 degrees clockwise.
    pub const fn turn_right(self) -> Self {
        match self {
            Direction::North => Direction::East,
            Direction::East => Direction::South,
            Direction::South => Direction::West,
            Direction::West => Direction::North,
        }
    }

    /// Returns the opposite cardinal direction.
    pub const fn opposite(self) -> Self {
        match self {
            Direction::North => Direction::South,
            Direction::East => Direction::West,
            Direction::South => Direction::North,
            Direction::West => Direction::East,
        }
    }
}

/// Canonical orientation for a normalized internal [`WallEdge`].
///
/// An edge stored as `(coord, East)` separates `coord` from `(coord.x + 1, coord.y)`.
/// An edge stored as `(coord, North)` separates `coord` from `(coord.x, coord.y + 1)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WallSide {
    North,
    East,
}

/// Canonical bilateral internal wall between two adjacent cells inside a [`World`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct WallEdge {
    pub coord: Coord,
    pub side: WallSide,
}

impl WallEdge {
    /// Creates a canonical wall edge from any in-bounds cell and direction.
    ///
    /// Returns `None` if `coord` is out of bounds or if the edge lies on the
    /// implicit outer perimeter border.
    pub fn canonical(width: u32, height: u32, coord: Coord, dir: Direction) -> Option<Self> {
        if coord.x == 0 || coord.y == 0 || coord.x > width || coord.y > height {
            return None;
        }
        match dir {
            Direction::East => (coord.x < width).then_some(Self {
                coord,
                side: WallSide::East,
            }),
            Direction::North => (coord.y < height).then_some(Self {
                coord,
                side: WallSide::North,
            }),
            Direction::West => (coord.x > 1).then_some(Self {
                coord: Coord::new(coord.x - 1, coord.y),
                side: WallSide::East,
            }),
            Direction::South => (coord.y > 1).then_some(Self {
                coord: Coord::new(coord.x, coord.y - 1),
                side: WallSide::North,
            }),
        }
    }
}

/// Beeper quantity on a cell or inside Karel's bag.
///
/// Extensible to [`BeeperCount::Infinite`] without changing the VM or world API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeeperCount {
    Finite(u32),
    Infinite,
}

impl Default for BeeperCount {
    fn default() -> Self {
        BeeperCount::Finite(0)
    }
}

impl BeeperCount {
    /// Returns `true` if there are zero beepers.
    pub const fn is_zero(self) -> bool {
        matches!(self, BeeperCount::Finite(0))
    }

    /// Returns `true` if there is at least one beeper (including infinite).
    pub const fn is_positive(self) -> bool {
        !self.is_zero()
    }

    /// Returns `Some(n)` for finite counts, or `None` for infinite.
    pub const fn as_finite(self) -> Option<u32> {
        match self {
            BeeperCount::Finite(n) => Some(n),
            BeeperCount::Infinite => None,
        }
    }

    /// Checked increment by 1; infinite stays infinite.
    pub const fn checked_inc(self) -> Option<Self> {
        match self {
            BeeperCount::Finite(n) => match n.checked_add(1) {
                Some(next) => Some(BeeperCount::Finite(next)),
                None => None,
            },
            BeeperCount::Infinite => Some(BeeperCount::Infinite),
        }
    }

    /// Checked decrement by 1; infinite stays infinite, zero returns `None`.
    pub const fn checked_dec(self) -> Option<Self> {
        match self {
            BeeperCount::Finite(0) => None,
            BeeperCount::Finite(n) => Some(BeeperCount::Finite(n - 1)),
            BeeperCount::Infinite => Some(BeeperCount::Infinite),
        }
    }
}

/// Shared empty wall set returned by [`World::all_walls`] for wall-less worlds.
static EMPTY_WALLS: BTreeSet<WallEdge> = BTreeSet::new();

// The ordered set remains authoritative for editing and serialization.
// Two bits per cell, shared by clones. Only validated edges reach the index.
#[derive(Clone, Debug)]
struct Walls {
    edges: BTreeSet<WallEdge>,
    bits: Option<Box<[u64]>>,
}

impl PartialEq for Walls {
    fn eq(&self, other: &Self) -> bool {
        self.edges == other.edges
    }
}
impl Eq for Walls {}

impl Walls {
    fn new(edges: BTreeSet<WallEdge>) -> Self {
        Self { edges, bits: None }
    }

    fn bit(width: u32, e: WallEdge) -> (usize, u64) {
        let cell = (e.coord.y - 1) * width + e.coord.x - 1;
        let i = cell * 2 + u32::from(e.side == WallSide::North);
        ((i / 64) as usize, 1u64 << (i % 64))
    }

    // Retain an allocated index until the last wall is removed to avoid
    // rebuilding it when the editor toggles a wall at the threshold.
    fn index_if_needed(&mut self, width: u32, height: u32) {
        let cells = u64::from(width) * u64::from(height);
        // Keep the small-world policy. Above it cap the index at 2 MiB
        // and amortize at most 32 bytes per edge (one edge per 128 cells).
        if self.edges.len() < 8
            || cells > 8_388_608
            || (cells > 10_000 && self.edges.len() as u64 * 128 < cells)
        {
            return;
        }
        let mut bits = vec![0; cells.div_ceil(32) as usize].into_boxed_slice();
        for &e in &self.edges {
            let (i, mask) = Self::bit(width, e);
            bits[i] |= mask;
        }
        self.bits = Some(bits);
    }

    #[inline]
    fn contains(&self, width: u32, e: WallEdge) -> bool {
        if let Some(bits) = &self.bits {
            let (i, mask) = Self::bit(width, e);
            bits[i] & mask != 0
        } else {
            self.edges.contains(&e)
        }
    }
}

/// Complete deterministic state of a Karel world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "WorldInput")]
pub struct World {
    width: u32,
    height: u32,
    karel_pos: Coord,
    karel_dir: Direction,
    karel_bag: BeeperCount,
    #[serde(with = "beepers_serde")]
    beepers: BTreeMap<Coord, BeeperCount>,
    // `None` when empty so wall-less worlds never allocate or refcount an `Arc`.
    #[serde(serialize_with = "walls_serde::serialize")]
    walls: Option<Arc<Walls>>,
    // Private write-back slot. Both VMs flush before exposing the world.
    #[serde(skip)]
    pending: Option<BeeperCount>,
}

#[derive(Deserialize)]
struct WorldInput {
    width: u32,
    height: u32,
    karel_pos: Coord,
    karel_dir: Direction,
    karel_bag: BeeperCount,
    #[serde(with = "beepers_serde")]
    beepers: BTreeMap<Coord, BeeperCount>,
    walls: BTreeSet<WallEdge>,
}

impl TryFrom<WorldInput> for World {
    type Error = CoreError;
    fn try_from(input: WorldInput) -> Result<Self, Self::Error> {
        Self::from_input(input, WorldBounds::default())
    }
}

impl World {
    /// Import a competition world with explicit bounds. The classroom
    /// Deserialize contract still enforces the default 100 by 100 limit.
    pub fn from_json_with_bounds(json: &str, bounds: WorldBounds) -> Result<Self, String> {
        Self::from_input(
            serde_json::from_str(json).map_err(|e| e.to_string())?,
            bounds,
        )
        .map_err(|e| e.to_string())
    }

    fn from_input(input: WorldInput, bounds: WorldBounds) -> Result<Self, CoreError> {
        let WorldInput {
            width,
            height,
            karel_pos,
            karel_dir,
            karel_bag,
            beepers,
            walls,
        } = input;
        let mut world = Self {
            width,
            height,
            karel_pos,
            karel_dir,
            karel_bag,
            beepers,
            walls: (!walls.is_empty()).then(|| Arc::new(Walls::new(walls))),
            pending: None,
        };
        world.validate_with_bounds(bounds)?;
        if let Some(w) = &mut world.walls {
            Arc::make_mut(w).index_if_needed(width, height);
        }
        Ok(world)
    }
}

mod beepers_serde {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::{BeeperCount, Coord};

    #[derive(Serialize, Deserialize)]
    struct Entry {
        coord: Coord,
        count: BeeperCount,
    }

    pub fn serialize<S>(
        map: &BTreeMap<Coord, BeeperCount>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let entries: Vec<Entry> = map
            .iter()
            .filter(|(_, count)| count.is_positive())
            .map(|(&coord, &count)| Entry { coord, count })
            .collect();
        entries.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<BTreeMap<Coord, BeeperCount>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let entries = Vec::<Entry>::deserialize(deserializer)?;
        // Serialized worlds are already sorted. Bulk construction avoids
        // a tree search per cell and keeps the last positive duplicate.
        Ok(entries
            .into_iter()
            .filter(|e| e.count.is_positive())
            .map(|e| (e.coord, e.count))
            .collect())
    }
}

mod walls_serde {
    use std::sync::Arc;

    use serde::{Serialize, Serializer};

    use super::{EMPTY_WALLS, Walls};

    pub fn serialize<S>(walls: &Option<Arc<Walls>>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match walls {
            Some(walls) => walls.edges.serialize(serializer),
            None => EMPTY_WALLS.serialize(serializer),
        }
    }
}

impl World {
    /// Creates a new world validated against [`WorldBounds::default`].
    pub fn new(
        width: u32,
        height: u32,
        karel_pos: Coord,
        karel_dir: Direction,
        karel_bag: BeeperCount,
    ) -> Result<Self, CoreError> {
        Self::new_with_bounds(
            width,
            height,
            karel_pos,
            karel_dir,
            karel_bag,
            WorldBounds::default(),
        )
    }

    /// Creates a new world validated against explicit [`WorldBounds`].
    pub fn new_with_bounds(
        width: u32,
        height: u32,
        karel_pos: Coord,
        karel_dir: Direction,
        karel_bag: BeeperCount,
        bounds: WorldBounds,
    ) -> Result<Self, CoreError> {
        if width == 0 || height == 0 || width > bounds.max_width || height > bounds.max_height {
            return Err(CoreError::InvalidWorldDimensions {
                width,
                height,
                max_width: bounds.max_width,
                max_height: bounds.max_height,
            });
        }
        let world = Self {
            width,
            height,
            karel_pos,
            karel_dir,
            karel_bag,
            beepers: BTreeMap::new(),
            walls: None,
            pending: None,
        };
        world.ensure_valid_coord(karel_pos)?;
        Ok(world)
    }

    pub const fn width(&self) -> u32 {
        self.width
    }

    pub const fn height(&self) -> u32 {
        self.height
    }

    pub const fn karel_pos(&self) -> Coord {
        self.karel_pos
    }

    pub const fn karel_dir(&self) -> Direction {
        self.karel_dir
    }

    pub const fn karel_bag(&self) -> BeeperCount {
        self.karel_bag
    }

    /// Returns `true` if `coord` lies within `1..=width` and `1..=height`.
    pub const fn contains(&self, coord: Coord) -> bool {
        coord.x >= 1 && coord.y >= 1 && coord.x <= self.width && coord.y <= self.height
    }

    /// Returns `Err(CoreError::InvalidCoordinate)` if `coord` is outside the world.
    pub const fn ensure_valid_coord(&self, coord: Coord) -> Result<(), CoreError> {
        if self.contains(coord) {
            Ok(())
        } else {
            Err(CoreError::InvalidCoordinate {
                coord,
                width: self.width,
                height: self.height,
            })
        }
    }

    /// Validates all internal invariants of this world against [`WorldBounds::default`].
    ///
    /// Deserialization applies these bounds before returning a world.
    pub fn validate(&self) -> Result<(), CoreError> {
        self.validate_with_bounds(WorldBounds::default())
    }

    /// Validates all internal invariants of this world against explicit [`WorldBounds`].
    pub fn validate_with_bounds(&self, bounds: WorldBounds) -> Result<(), CoreError> {
        if self.width == 0
            || self.height == 0
            || self.width > bounds.max_width
            || self.height > bounds.max_height
        {
            return Err(CoreError::InvalidWorldDimensions {
                width: self.width,
                height: self.height,
                max_width: bounds.max_width,
                max_height: bounds.max_height,
            });
        }
        self.ensure_valid_coord(self.karel_pos)?;
        for &coord in self.beepers.keys() {
            self.ensure_valid_coord(coord)?;
        }
        if let Some(walls) = &self.walls {
            for &edge in &walls.edges {
                let dir = match edge.side {
                    WallSide::North => Direction::North,
                    WallSide::East => Direction::East,
                };
                if WallEdge::canonical(self.width, self.height, edge.coord, dir) != Some(edge) {
                    return Err(CoreError::InvalidWall {
                        from: edge.coord,
                        direction: dir,
                    });
                }
            }
        }
        Ok(())
    }

    /// Returns the adjacent coordinate in `dir`, or `None` if blocked by the outer border.
    pub fn neighbor(&self, coord: Coord, dir: Direction) -> Option<Coord> {
        if !self.contains(coord) {
            return None;
        }
        match dir {
            Direction::North => (coord.y < self.height).then(|| Coord::new(coord.x, coord.y + 1)),
            Direction::East => (coord.x < self.width).then(|| Coord::new(coord.x + 1, coord.y)),
            Direction::South => (coord.y > 1).then(|| Coord::new(coord.x, coord.y - 1)),
            Direction::West => (coord.x > 1).then(|| Coord::new(coord.x - 1, coord.y)),
        }
    }

    /// Checks whether moving from `coord` in `dir` is blocked by either the
    /// implicit outer border or a bilateral internal wall.
    #[inline]
    pub fn is_blocked(&self, coord: Coord, dir: Direction) -> bool {
        if !self.contains(coord) {
            return true;
        }
        self.destination_valid(coord, dir).is_err()
    }

    #[inline(always)]
    fn destination_valid(&self, c: Coord, dir: Direction) -> Result<Coord, RuntimeErrorKind> {
        debug_assert!(self.contains(c));
        let (next, origin, side) = match dir {
            Direction::North if c.y < self.height => (Coord::new(c.x, c.y + 1), c, WallSide::North),
            Direction::East if c.x < self.width => (Coord::new(c.x + 1, c.y), c, WallSide::East),
            Direction::West if c.x > 1 => {
                let n = Coord::new(c.x - 1, c.y);
                (n, n, WallSide::East)
            }
            Direction::South if c.y > 1 => {
                let n = Coord::new(c.x, c.y - 1);
                (n, n, WallSide::North)
            }
            _ => return Err(RuntimeErrorKind::BlockedByBorder),
        };
        if let Some(walls) = &self.walls
            && walls.contains(
                self.width,
                WallEdge {
                    coord: origin,
                    side,
                },
            )
        {
            return Err(RuntimeErrorKind::BlockedByWall);
        }
        Ok(next)
    }

    /// Checks whether an internal wall exists between `from` and its neighbor in `dir`.
    pub fn has_internal_wall(&self, from: Coord, dir: Direction) -> Result<bool, CoreError> {
        self.ensure_valid_coord(from)?;
        let Some(walls) = &self.walls else {
            return Ok(false);
        };
        Ok(WallEdge::canonical(self.width, self.height, from, dir)
            .is_some_and(|edge| walls.contains(self.width, edge)))
    }

    /// Adds a bilateral internal wall between `from` and its neighbor in `dir`.
    ///
    /// Returns `Err(CoreError::InvalidWall)` without modifying the world if `from`
    /// is out of bounds or the edge lies on the implicit outer perimeter.
    pub fn add_wall(&mut self, from: Coord, dir: Direction) -> Result<(), CoreError> {
        let edge = WallEdge::canonical(self.width, self.height, from, dir).ok_or(
            CoreError::InvalidWall {
                from,
                direction: dir,
            },
        )?;
        match &mut self.walls {
            Some(walls) => {
                let walls = match Arc::get_mut(walls) {
                    Some(unique) => unique,
                    None => {
                        if walls.contains(self.width, edge) {
                            return Ok(());
                        }
                        Arc::make_mut(walls)
                    }
                };
                if walls.edges.insert(edge) {
                    if let Some(bits) = &mut walls.bits {
                        let (i, mask) = Walls::bit(self.width, edge);
                        bits[i] |= mask;
                    } else {
                        walls.index_if_needed(self.width, self.height);
                    }
                }
            }
            None => {
                let mut walls = BTreeSet::new();
                walls.insert(edge);
                self.walls = Some(Arc::new(Walls::new(walls)));
            }
        }
        Ok(())
    }

    /// Removes a bilateral internal wall between `from` and its neighbor in `dir`.
    ///
    /// Returns `Ok(true)` if the wall existed and was removed, `Ok(false)` if it did
    /// not exist, or `Err(CoreError::InvalidWall)` if out of bounds or on the perimeter.
    pub fn remove_wall(&mut self, from: Coord, dir: Direction) -> Result<bool, CoreError> {
        let edge = WallEdge::canonical(self.width, self.height, from, dir).ok_or(
            CoreError::InvalidWall {
                from,
                direction: dir,
            },
        )?;
        let Some(walls) = &mut self.walls else {
            return Ok(false);
        };
        if !walls.contains(self.width, edge) {
            return Ok(false);
        }
        let walls = Arc::make_mut(walls);
        let removed = walls.edges.remove(&edge);
        if let Some(bits) = &mut walls.bits {
            let (i, mask) = Walls::bit(self.width, edge);
            bits[i] &= !mask;
        }
        if walls.edges.is_empty() {
            self.walls = None;
        }
        Ok(removed)
    }

    #[inline]
    fn clear_from_karel(&self, dir: Direction) -> bool {
        // Karel's position is checked on construction and on every edit.
        // A sensor in an open world only needs the border comparison.
        if self.walls.is_none() {
            let p = self.karel_pos;
            return match dir {
                Direction::North => p.y < self.height,
                Direction::South => p.y > 1,
                Direction::East => p.x < self.width,
                Direction::West => p.x > 1,
            };
        }
        self.destination_valid(self.karel_pos, dir).is_ok()
    }

    /// Shared classic sensor numbers follow the spelling table in language.
    #[inline(always)]
    pub(crate) fn classic_sensor(&self, id: u8) -> bool {
        let yes = match id {
            0 | 1 => self.is_front_clear(),
            2 | 3 => self.is_left_clear(),
            4 | 5 => self.is_right_clear(),
            6 | 7 => self.beepers_at_karel().is_positive(),
            8 | 9 => self.karel_bag().is_positive(),
            10..=17 => {
                return (self.karel_dir()
                    == [
                        Direction::North,
                        Direction::South,
                        Direction::East,
                        Direction::West,
                    ][(id as usize - 10) % 4])
                    ^ (id >= 14);
            }
            _ => unreachable!("invalid validated sensor"),
        };
        yes ^ (id % 2 == 1)
    }

    pub fn is_front_clear(&self) -> bool {
        self.clear_from_karel(self.karel_dir)
    }

    pub fn is_left_clear(&self) -> bool {
        self.clear_from_karel(self.karel_dir.turn_left())
    }

    pub fn is_right_clear(&self) -> bool {
        self.clear_from_karel(self.karel_dir.turn_right())
    }

    /// Returns the beeper count at `coord`, validating bounds.
    pub fn beepers_at(&self, coord: Coord) -> Result<BeeperCount, CoreError> {
        self.ensure_valid_coord(coord)?;
        Ok(self.beepers.get(&coord).copied().unwrap_or_default())
    }

    /// Returns the beeper count at Karel's current cell.
    #[inline]
    pub fn beepers_at_karel(&self) -> BeeperCount {
        if let Some(n) = self.pending {
            return n;
        }
        self.stored_beepers_at_karel()
    }

    // Keep the tree traversal out of the VM's repeated transfer path.
    #[inline(never)]
    fn stored_beepers_at_karel(&self) -> BeeperCount {
        self.beepers
            .get(&self.karel_pos)
            .copied()
            .unwrap_or_default()
    }

    /// Sets the exact beeper count at `coord`, removing zero entries canonically.
    pub fn set_beepers(&mut self, coord: Coord, count: BeeperCount) -> Result<(), CoreError> {
        self.ensure_valid_coord(coord)?;
        if count.is_zero() {
            self.beepers.remove(&coord);
        } else {
            self.beepers.insert(coord, count);
        }
        Ok(())
    }

    /// Adds `delta` finite beepers at `coord` using checked arithmetic.
    ///
    /// Leaves the world unmodified if `coord` is out of bounds or addition overflows.
    pub fn add_beepers(&mut self, coord: Coord, delta: u32) -> Result<(), CoreError> {
        self.ensure_valid_coord(coord)?;
        if delta == 0 {
            return Ok(());
        }
        let current = self.beepers.get(&coord).copied().unwrap_or_default();
        let next = match current {
            BeeperCount::Infinite => BeeperCount::Infinite,
            BeeperCount::Finite(n) => {
                let sum = n
                    .checked_add(delta)
                    .ok_or(CoreError::BeeperOverflow { coord })?;
                BeeperCount::Finite(sum)
            }
        };
        self.beepers.insert(coord, next);
        Ok(())
    }

    /// Repositions and reorients Karel, validating bounds without mutating on error.
    pub fn set_karel(&mut self, pos: Coord, dir: Direction) -> Result<(), CoreError> {
        self.ensure_valid_coord(pos)?;
        self.karel_pos = pos;
        self.karel_dir = dir;
        Ok(())
    }

    /// Sets Karel's beeper bag count.
    pub fn set_bag(&mut self, bag: BeeperCount) {
        self.karel_bag = bag;
    }

    /// Returns all non-empty beeper cells in canonical coordinate order.
    pub const fn all_beepers(&self) -> &BTreeMap<Coord, BeeperCount> {
        &self.beepers
    }

    /// Returns all canonical internal walls in deterministic order.
    pub fn all_walls(&self) -> &BTreeSet<WallEdge> {
        match &self.walls {
            Some(walls) => &walls.edges,
            None => &EMPTY_WALLS,
        }
    }

    /// Returns the total number of beepers on the ground if all cells are finite.
    pub fn total_ground_beepers_finite(&self) -> Option<u64> {
        let mut total: u64 = 0;
        for count in self.beepers.values() {
            let n = count.as_finite()?;
            total = total.checked_add(u64::from(n))?;
        }
        Some(total)
    }

    /// Attempts to advance Karel one cell forward.
    ///
    /// Leaves the world unmodified if blocked by the perimeter border or an internal wall.
    pub fn try_move(&mut self) -> Result<(), RuntimeErrorKind> {
        let next = self.destination_valid(self.karel_pos, self.karel_dir)?;
        self.flush_cell();
        self.karel_pos = next;
        Ok(())
    }

    #[inline]
    pub(crate) fn flush_cell(&mut self) {
        if let Some(n) = self.pending {
            self.pending = None;
            if n.is_zero() {
                self.beepers.remove(&self.karel_pos);
            } else {
                self.beepers.insert(self.karel_pos, n);
            }
        }
    }
    // Move only complete successful iterations. The scalar path handles
    // the first failure, including empty-source precedence over overflow.
    pub(crate) fn transfer_prefix(&mut self, pick: bool, limit: u32, requested: u64) -> u64 {
        use BeeperCount::{Finite, Infinite};
        let cell = self.beepers_at_karel();
        let (src, dst) = if pick {
            (cell, self.karel_bag)
        } else {
            (self.karel_bag, cell)
        };
        let mut n = requested;
        if let Finite(v) = src {
            n = n.min(u64::from(v));
        }
        if let Finite(v) = dst {
            n = n.min(u64::from(limit.saturating_sub(v)));
        }
        if n == 0 {
            return 0;
        }
        let rest = match src {
            Finite(v) => Finite(v - n as u32),
            Infinite => Infinite,
        };
        let total = match dst {
            Finite(v) => Finite(v + n as u32),
            Infinite => Infinite,
        };
        self.pending = Some(if pick { rest } else { total });
        self.karel_bag = if pick { total } else { rest };
        n
    }
    // The only cell a primitive can change is the one Karel currently occupies.
    #[inline(always)]
    pub(crate) fn transfer(&mut self, pick: bool, limit: u32) -> Result<(), RuntimeErrorKind> {
        let cell = self.beepers_at_karel();
        let (src, dst, empty, full) = if pick {
            (
                cell,
                self.karel_bag,
                RuntimeErrorKind::EmptyBeeperCell,
                RuntimeErrorKind::BagOverflow,
            )
        } else {
            (
                self.karel_bag,
                cell,
                RuntimeErrorKind::EmptyBeeperBag,
                RuntimeErrorKind::BeeperOverflow,
            )
        };
        let src = src.checked_dec().ok_or(empty)?;
        let dst = dst.checked_inc().ok_or(full)?;
        if dst.as_finite().is_some_and(|n| n > limit) {
            return Err(full);
        }
        self.pending = Some(if pick { src } else { dst });
        self.karel_bag = if pick { dst } else { src };
        Ok(())
    }

    /// Rotates Karel 90 degrees counter-clockwise.
    pub fn turn_left(&mut self) {
        self.karel_dir = self.karel_dir.turn_left();
    }

    /// Attempts to pick up one beeper from Karel's current cell into Karel's bag.
    ///
    /// Validates both cell availability and bag capacity before mutating state.
    #[inline]
    pub fn try_pick_beeper(&mut self) -> Result<(), RuntimeErrorKind> {
        debug_assert!(self.contains(self.karel_pos));
        let Some(cell) = self.beepers.get_mut(&self.karel_pos) else {
            return Err(RuntimeErrorKind::EmptyBeeperCell);
        };
        match *cell {
            BeeperCount::Finite(0) => return Err(RuntimeErrorKind::EmptyBeeperCell),
            BeeperCount::Finite(ref mut n) => {
                if let BeeperCount::Finite(ref mut bag) = self.karel_bag {
                    *bag = bag.checked_add(1).ok_or(RuntimeErrorKind::BagOverflow)?;
                }
                if *n == 1 {
                    self.beepers.remove(&self.karel_pos);
                } else {
                    *n -= 1;
                }
            }
            BeeperCount::Infinite => {
                if let BeeperCount::Finite(ref mut bag) = self.karel_bag {
                    *bag = bag.checked_add(1).ok_or(RuntimeErrorKind::BagOverflow)?;
                }
            }
        }
        Ok(())
    }

    /// Attempts to put down one beeper from Karel's bag onto Karel's current cell.
    ///
    /// Validates both bag availability and cell capacity before mutating state.
    #[inline]
    pub fn try_put_beeper(&mut self) -> Result<(), RuntimeErrorKind> {
        debug_assert!(self.contains(self.karel_pos));
        let next_bag = match self.karel_bag {
            BeeperCount::Finite(0) => return Err(RuntimeErrorKind::EmptyBeeperBag),
            BeeperCount::Finite(n) => Some(n - 1),
            BeeperCount::Infinite => None,
        };
        if !self.beepers.is_empty()
            && let Some(cell) = self.beepers.get_mut(&self.karel_pos)
        {
            if let BeeperCount::Finite(ref mut n) = *cell {
                *n = n.checked_add(1).ok_or(RuntimeErrorKind::BeeperOverflow)?;
            }
            if let Some(bag) = next_bag {
                self.karel_bag = BeeperCount::Finite(bag);
            }
            return Ok(());
        }
        if let Some(bag) = next_bag {
            self.karel_bag = BeeperCount::Finite(bag);
        }
        self.beepers.insert(self.karel_pos, BeeperCount::Finite(1));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coord_ord_matches_lexicographic_tuple_order() {
        let vals = [0, 1, 2, 100, u32::MAX / 2, u32::MAX - 1, u32::MAX];
        let coords: Vec<Coord> = vals
            .iter()
            .flat_map(|&x| vals.iter().map(move |&y| Coord::new(x, y)))
            .collect();
        for &a in &coords {
            for &b in &coords {
                let expected = (a.x, a.y).cmp(&(b.x, b.y));
                assert_eq!(a.cmp(&b), expected, "{a:?} vs {b:?}");
                assert_eq!(a.partial_cmp(&b), Some(expected));
                assert_eq!(a == b, expected.is_eq());
            }
        }
    }

    #[test]
    fn option_arc_walls_canonical_equality_serde_and_cow() {
        let empty = World::new(
            4,
            4,
            Coord::new(1, 1),
            Direction::East,
            BeeperCount::Finite(0),
        )
        .unwrap();
        assert!(empty.walls.is_none());
        assert!(empty.all_walls().is_empty());

        let mut edited = empty.clone();
        assert!(
            !edited
                .remove_wall(Coord::new(1, 1), Direction::East)
                .unwrap()
        );
        assert!(edited.walls.is_none());

        edited.add_wall(Coord::new(1, 1), Direction::East).unwrap();
        let shared = edited.clone();
        assert!(Arc::ptr_eq(
            edited.walls.as_ref().unwrap(),
            shared.walls.as_ref().unwrap()
        ));

        // No-op duplicate add / absent remove preserve shared Arc without cloning.
        edited.add_wall(Coord::new(2, 1), Direction::West).unwrap();
        assert!(
            !edited
                .remove_wall(Coord::new(2, 2), Direction::North)
                .unwrap()
        );
        assert!(Arc::ptr_eq(
            edited.walls.as_ref().unwrap(),
            shared.walls.as_ref().unwrap()
        ));

        // Removing the last wall restores canonical None, equality, and JSON format.
        assert!(
            edited
                .remove_wall(Coord::new(1, 1), Direction::East)
                .unwrap()
        );
        assert!(edited.walls.is_none());
        assert_eq!(edited, empty);
        assert_eq!(shared.all_walls().len(), 1);
        assert_eq!(
            serde_json::to_string(&edited).unwrap(),
            serde_json::to_string(&empty).unwrap()
        );
        let roundtrip: World =
            serde_json::from_str(&serde_json::to_string(&empty).unwrap()).unwrap();
        assert!(roundtrip.walls.is_none());
        assert_eq!(roundtrip, empty);
    }

    #[test]
    fn pick_put_error_precedence_and_atomicity() {
        let mut w = World::new(
            3,
            3,
            Coord::new(1, 1),
            Direction::East,
            BeeperCount::Finite(u32::MAX),
        )
        .unwrap();

        // Empty cell takes precedence over full bag.
        let snap = w.clone();
        assert_eq!(w.try_pick_beeper(), Err(RuntimeErrorKind::EmptyBeeperCell));
        assert_eq!(w, snap);

        // Full bag fails atomically without removing a count-1 cell.
        w.set_beepers(Coord::new(1, 1), BeeperCount::Finite(1))
            .unwrap();
        let snap = w.clone();
        assert_eq!(w.try_pick_beeper(), Err(RuntimeErrorKind::BagOverflow));
        assert_eq!(w, snap);

        // Empty bag takes precedence over full cell.
        w.set_bag(BeeperCount::Finite(0));
        w.set_beepers(Coord::new(1, 1), BeeperCount::Finite(u32::MAX))
            .unwrap();
        let snap = w.clone();
        assert_eq!(w.try_put_beeper(), Err(RuntimeErrorKind::EmptyBeeperBag));
        assert_eq!(w, snap);

        // Infinite cell with full bag errors without mutating; finite bag updates cleanly.
        w.set_beepers(Coord::new(1, 1), BeeperCount::Infinite)
            .unwrap();
        w.set_bag(BeeperCount::Finite(u32::MAX));
        let snap = w.clone();
        assert_eq!(w.try_pick_beeper(), Err(RuntimeErrorKind::BagOverflow));
        assert_eq!(w, snap);

        w.set_bag(BeeperCount::Finite(5));
        w.try_pick_beeper().unwrap();
        assert_eq!(w.karel_bag(), BeeperCount::Finite(6));
        assert_eq!(w.beepers_at_karel(), BeeperCount::Infinite);
        w.try_put_beeper().unwrap();
        assert_eq!(w.karel_bag(), BeeperCount::Finite(5));
        assert_eq!(w.beepers_at_karel(), BeeperCount::Infinite);

        // Infinite bag decrements count-2 to 1 and removes count-1 canonically.
        w.set_bag(BeeperCount::Infinite);
        w.set_beepers(Coord::new(1, 1), BeeperCount::Finite(2))
            .unwrap();
        w.try_pick_beeper().unwrap();
        assert_eq!(w.beepers_at_karel(), BeeperCount::Finite(1));
        assert_eq!(w.karel_bag(), BeeperCount::Infinite);
        w.try_pick_beeper().unwrap();
        assert!(w.all_beepers().is_empty());
        assert_eq!(w.karel_bag(), BeeperCount::Infinite);
        w.try_put_beeper().unwrap();
        assert_eq!(w.beepers_at_karel(), BeeperCount::Finite(1));
        assert_eq!(w.karel_bag(), BeeperCount::Infinite);
    }

    #[test]
    fn transfer_limit_boundaries() {
        let mut w = World::new(
            2,
            2,
            Coord::new(1, 1),
            Direction::East,
            BeeperCount::Finite(10),
        )
        .unwrap();
        w.set_beepers(Coord::new(1, 1), BeeperCount::Finite(9))
            .unwrap();
        // limit == 0 rejects any finite increment.
        assert_eq!(w.transfer(false, 0), Err(RuntimeErrorKind::BeeperOverflow));
        assert_eq!(w.transfer(true, 10), Err(RuntimeErrorKind::BagOverflow));
        // Exact limit succeeds at limit - 1, rejects at limit.
        w.transfer(false, 10).unwrap();
        assert_eq!(w.beepers_at_karel(), BeeperCount::Finite(10));
        assert_eq!(w.karel_bag(), BeeperCount::Finite(9));
        assert_eq!(w.transfer(false, 10), Err(RuntimeErrorKind::BeeperOverflow));
        w.flush_cell();
        assert_eq!(
            w.beepers_at(Coord::new(1, 1)).unwrap(),
            BeeperCount::Finite(10)
        );
    }
}

#[cfg(test)]
#[path = "../tests/internal/world.rs"]
mod acceptance;

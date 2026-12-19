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

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, RuntimeErrorKind};
use crate::limits::WorldBounds;

/// 1-based grid coordinate where `(1, 1)` is the bottom-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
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
    walls: BTreeSet<WallEdge>,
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
        let WorldInput {
            width,
            height,
            karel_pos,
            karel_dir,
            karel_bag,
            beepers,
            walls,
        } = input;
        let world = Self {
            width,
            height,
            karel_pos,
            karel_dir,
            karel_bag,
            beepers,
            walls,
        };
        world.validate()?;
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
        let mut map = BTreeMap::new();
        for entry in entries {
            if entry.count.is_positive() {
                map.insert(entry.coord, entry.count);
            }
        }
        Ok(map)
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
            walls: BTreeSet::new(),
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
        for &edge in &self.walls {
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
    pub fn is_blocked(&self, coord: Coord, dir: Direction) -> bool {
        if !self.contains(coord) {
            return true;
        }
        match WallEdge::canonical(self.width, self.height, coord, dir) {
            None => true, // Implicit perimeter border.
            Some(edge) => self.walls.contains(&edge),
        }
    }

    /// Checks whether an internal wall exists between `from` and its neighbor in `dir`.
    pub fn has_internal_wall(&self, from: Coord, dir: Direction) -> Result<bool, CoreError> {
        self.ensure_valid_coord(from)?;
        Ok(WallEdge::canonical(self.width, self.height, from, dir)
            .is_some_and(|edge| self.walls.contains(&edge)))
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
        self.walls.insert(edge);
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
        Ok(self.walls.remove(&edge))
    }

    pub fn is_front_clear(&self) -> bool {
        !self.is_blocked(self.karel_pos, self.karel_dir)
    }

    pub fn is_left_clear(&self) -> bool {
        !self.is_blocked(self.karel_pos, self.karel_dir.turn_left())
    }

    pub fn is_right_clear(&self) -> bool {
        !self.is_blocked(self.karel_pos, self.karel_dir.turn_right())
    }

    /// Returns the beeper count at `coord`, validating bounds.
    pub fn beepers_at(&self, coord: Coord) -> Result<BeeperCount, CoreError> {
        self.ensure_valid_coord(coord)?;
        Ok(self.beepers.get(&coord).copied().unwrap_or_default())
    }

    /// Returns the beeper count at Karel's current cell.
    pub fn beepers_at_karel(&self) -> BeeperCount {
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
    pub const fn all_walls(&self) -> &BTreeSet<WallEdge> {
        &self.walls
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
        if !self.contains(self.karel_pos) {
            return Err(RuntimeErrorKind::InvalidCoordinate);
        }
        let edge =
            match WallEdge::canonical(self.width, self.height, self.karel_pos, self.karel_dir) {
                Some(e) => e,
                None => return Err(RuntimeErrorKind::BlockedByBorder),
            };
        if self.walls.contains(&edge) {
            return Err(RuntimeErrorKind::BlockedByWall);
        }
        let next = self
            .neighbor(self.karel_pos, self.karel_dir)
            .ok_or(RuntimeErrorKind::BlockedByBorder)?;
        self.karel_pos = next;
        Ok(())
    }

    /// Rotates Karel 90 degrees counter-clockwise.
    pub fn turn_left(&mut self) {
        self.karel_dir = self.karel_dir.turn_left();
    }

    /// Attempts to pick up one beeper from Karel's current cell into Karel's bag.
    ///
    /// Validates both cell availability and bag capacity before mutating state.
    pub fn try_pick_beeper(&mut self) -> Result<(), RuntimeErrorKind> {
        if !self.contains(self.karel_pos) {
            return Err(RuntimeErrorKind::InvalidCoordinate);
        }
        let cell = self
            .beepers
            .get(&self.karel_pos)
            .copied()
            .unwrap_or_default();
        let next_cell = cell
            .checked_dec()
            .ok_or(RuntimeErrorKind::EmptyBeeperCell)?;
        let next_bag = self
            .karel_bag
            .checked_inc()
            .ok_or(RuntimeErrorKind::BagOverflow)?;
        if next_cell.is_zero() {
            self.beepers.remove(&self.karel_pos);
        } else {
            self.beepers.insert(self.karel_pos, next_cell);
        }
        self.karel_bag = next_bag;
        Ok(())
    }

    /// Attempts to put down one beeper from Karel's bag onto Karel's current cell.
    ///
    /// Validates both bag availability and cell capacity before mutating state.
    pub fn try_put_beeper(&mut self) -> Result<(), RuntimeErrorKind> {
        if !self.contains(self.karel_pos) {
            return Err(RuntimeErrorKind::InvalidCoordinate);
        }
        let next_bag = self
            .karel_bag
            .checked_dec()
            .ok_or(RuntimeErrorKind::EmptyBeeperBag)?;
        let cell = self
            .beepers
            .get(&self.karel_pos)
            .copied()
            .unwrap_or_default();
        let next_cell = cell.checked_inc().ok_or(RuntimeErrorKind::BeeperOverflow)?;
        self.karel_bag = next_bag;
        self.beepers.insert(self.karel_pos, next_cell);
        Ok(())
    }
}

use super::*;
use Direction::*;
#[test]
fn wall_layout_index_and_shape_boundaries() {
    for (width, height, index) in [(100, 99, true), (100, 100, true), (101, 100, false)] {
        let mut w = World::new_with_bounds(
            width,
            height,
            Coord::new(1, 1),
            East,
            BeeperCount::Infinite,
            crate::language::xml::WORLD_BOUNDS,
        )
        .unwrap();
        for count in 1..=9 {
            w.add_wall(Coord::new(count, 2), North).unwrap();
            assert_eq!(
                w.walls.as_ref().unwrap().bits.is_some(),
                index && count >= 8
            );
        }
    }
    for i in 0..10000 {
        let p = Coord::new(i % 100 + 1, i / 100 + 1);
        for (side, offset) in [(WallSide::East, 0), (WallSide::North, 1)] {
            let (word, mask) = Walls::bit(100, WallEdge { coord: p, side });
            assert_eq!(word, (i / 32) as usize);
            assert_eq!(mask, 1u64 << (2 * (i % 32) + offset));
        }
    }
    for (x, y) in [(0, 2), (2, 0), (101, 1), (1, 101)] {
        assert!(World::new(x, y, Coord::new(1, 1), North, BeeperCount::default()).is_err());
        let mut w = World::new(1, 1, Coord::new(1, 1), North, BeeperCount::default()).unwrap();
        w.width = x;
        w.height = y;
        assert!(matches!(
            w.validate(),
            Err(CoreError::InvalidWorldDimensions { .. })
        ));
    }
}
#[test]
fn sensor_truth_table_without_using_the_shared_evaluator_as_oracle() {
    for (facing, idx) in [(North, 0), (South, 1), (East, 2), (West, 3)] {
        for mask in 0..32 {
            let p = Coord::new(2, 2);
            let mut w = World::new(3, 3, p, facing, BeeperCount::Finite((mask >> 4) & 1)).unwrap();
            w.set_beepers(p, BeeperCount::Finite((mask >> 3) & 1))
                .unwrap();
            for (bit, dir) in [facing, facing.turn_left(), facing.turn_right()]
                .into_iter()
                .enumerate()
            {
                if mask & (1 << bit) == 0 {
                    w.add_wall(p, dir).unwrap();
                }
            }
            for bit in 0..5 {
                assert_eq!(w.classic_sensor(2 * bit), mask & (1 << bit) != 0);
                assert_eq!(w.classic_sensor(2 * bit + 1), mask & (1 << bit) == 0);
            }
            for k in 0..4 {
                assert_eq!(w.classic_sensor(10 + k), idx == k);
                assert_eq!(w.classic_sensor(14 + k), idx != k);
            }
        }
    }
}

use karel_ffi::{FfiCoord, KarelFfiError, faro_replay};

#[test]
fn mobile_replay_keeps_position_counts_and_verdict_in_sync() {
    for (id, bag, defect) in [
        ("if_pick_one", 4, Some(FfiCoord { x: 4, y: 1 })),
        ("while_pick_all", 5, None),
        ("clear_all_except_last", 4, Some(FfiCoord { x: 1, y: 3 })),
    ] {
        let replay = faro_replay(id.into(), None).unwrap();
        assert_eq!(replay.path.len(), 9);
        assert_eq!(replay.frames[0].bag, 0);
        let last = replay.frames.last().unwrap();
        assert_eq!(last.bag, bag);
        assert_eq!(last.position, FfiCoord { x: 1, y: 3 });
        assert_eq!(replay.defect, defect);
        assert!(!replay.inconclusive);
        for frame in replay.frames {
            assert_eq!(frame.cells.iter().sum::<u32>() + frame.bag, 5);
        }
    }
}

#[test]
fn mobile_minimal_counterexample_and_invalid_worlds() {
    let run = |cells| faro_replay("if_pick_one".into(), Some(cells));
    let replay = run(vec![0, 0, 0, 2, 0, 0, 0, 0, 0]).unwrap();
    assert!(replay.minimal);
    assert_eq!(replay.defect, Some(FfiCoord { x: 4, y: 1 }));
    assert_eq!(replay.frames.last().unwrap().bag, 1);
    for bad in [vec![0; 9], vec![1; 10], vec![u32::MAX; 9]] {
        assert!(matches!(run(bad), Err(KarelFfiError::InvalidChallenge)));
    }
}

#[test]
fn extended_route_uses_real_moves_and_the_three_rules() {
    use karel_ffi::route_replay;
    for rule in ["if_pick_one", "while_pick_all", "clear_all_except_last"] {
        let replay = route_replay(rule.into(), None, true).unwrap();
        assert_eq!((replay.width, replay.height, replay.path.len()), (7, 7, 25));
        let mut trail = replay.frames.iter().map(|f| f.position).collect::<Vec<_>>();
        trail.dedup();
        assert_eq!(trail, replay.path);
        assert_eq!(
            replay.frames.last().unwrap().position,
            FfiCoord { x: 1, y: 7 }
        );
        assert!(!replay.inconclusive);
        assert_eq!(
            replay.defect,
            if rule == "if_pick_one" {
                Some(FfiCoord { x: 3, y: 3 })
            } else {
                None
            }
        );
        for frame in replay.frames {
            assert_eq!(frame.cells.iter().sum::<u32>() + frame.bag, 8);
        }
    }
    let mut map = vec![0; 25];
    map[24] = 1;
    let result = route_replay("clear_all_except_last".into(), Some(map), true).unwrap();
    assert!(result.minimal);
    assert_eq!(result.defect, Some(FfiCoord { x: 1, y: 7 }));
}

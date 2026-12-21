# `karel-ffi` — UniFFI Contract (v0.1)

This document specifies the foreign-function interface between the Rust Karel engine (`karel-core`) and mobile clients (Kotlin / Android, Swift / iOS) via **UniFFI 0.33**.

## 1. Crate Boundaries & Safety Guarantees

- **Crate:** `crates/karel-ffi` (`lib` name: `karel_ffi`)
- **Crate types:** `rlib`, `cdylib`, `staticlib`
- **Dependencies:** `karel-core`, `serde_json`, `thiserror`, `uniffi` (`uniffi/cli` is gated behind the optional `bindgen-cli` feature).
- The generic session wraps `karel-core`. A separate route adapter calls `karel-lessons`. Mission goal evaluation stays separate from execution errors and stop reasons.
- **Memory safety:** `#![forbid(unsafe_code)]` is enabled at the crate root; there is zero hand-written `unsafe` code.
- **Thread safety:** `KarelSession` stores `karel_core::Session` inside `std::sync::Mutex`.
  - Fallible methods return `Err(KarelFfiError::InternalStatePoisoned)` if the mutex were ever poisoned, instead of panicking across the FFI boundary.
  - Infallible methods (`reset`, `snapshot`) never panic inside the lock and recover via `into_inner()` defensively.
- **Fixed-width ABI types:** No `usize` or recursive enums cross the FFI boundary (`max_stack_depth`, `max_history_entries`, and `history_len` use `u32`).
- **Privacy:** The FFI layer performs zero network access, disk I/O, or student telemetry storage.

---

## 2. Exported Free Function

| Rust signature | Description |
| --- | --- |
| `default_limits() -> FfiLimits` | Returns `karel_core::Limits::default()` mapped to `FfiLimits`. |

---

## 3. Exported Object: `KarelSession`

| Method | Signature | Semantics |
| --- | --- | --- |
| `new` | `new(world: FfiWorldConfig, program_json: String, limits: Option<FfiLimits>) -> Result<Arc<KarelSession>, KarelFfiError>` | Validates `world`, deserializes `program_json` into `karel_core::Program`, runs iterative static validation (`ValidatorConfig::default()`), and constructs a fresh session (`world_revision = 0`, `history_len = 0`). Uses `default_limits()` when `limits` is `None`. |
| `step_forward` | `step_forward(&self) -> Result<Option<FfiStepEvent>, KarelFfiError>` | Executes one visible pedagogical step via `Session::step_forward`. Returns `Ok(Some(event))` for each step **including** the terminal `FfiStepEvent::Halted { reason, .. }` (`HaltedNormally`, `RuntimeError`, or `BudgetExceeded`). Returns `Ok(None)` if the session had **already** finished before this call. |
| `step_backward` | `step_backward(&self) -> Result<bool, KarelFfiError>` | Restores the exact previous snapshot (world, explicit VM stack, counters, status, `last_event`). Returns `Ok(true)` if a snapshot was restored, or `Ok(false)` if history is empty. |
| `run_to_end` | `run_to_end(&self) -> Result<FfiSnapshot, KarelFfiError>` | Drives `Session::step_forward` until termination and returns the final `FfiSnapshot`. Idempotent if already finished. Retains up to `max_history_entries` recent snapshots so callers can step backward after a crash or budget hit. |
| `reset` | `reset(&self)` | Resets execution to the current starting world (preserving any prior valid `edit_world` changes) and clears execution history. Does **not** reset `world_revision`. |
| `snapshot` | `snapshot(&self) -> FfiSnapshot` | Returns an immutable point-in-time snapshot of the world, counters, VM status, `last_event`, `world_revision`, `can_step_backward`, and `history_len`. |
| `edit_world` | `edit_world(&self, edit: FfiWorldEdit) -> Result<FfiSnapshot, KarelFfiError>` | Validates and applies an edit to the starting world (see §6). On success, returns the post-reset snapshot. |

### Wall-Error Replay Guarantee

When a step triggers a runtime error (e.g., `BlockedByWall`) or budget exhaustion:

1. The world state remains strictly unmodified.
2. The pre-step snapshot is saved in the session's bounded history buffer.
3. Calling `step_backward()` restores the exact pre-error world, stack frames, and counters.
4. Calling `step_forward()` again reproduces the exact same `FfiStepEvent::Halted` event and identical counters with **no duplicated counter increments**.

---

## 4. Exported Data Types

### Geometry, World & Edits

| Type | Kind | Fields / Variants |
| --- | --- | --- |
| `FfiCoord` | Record | `x: u32`, `y: u32` — 1-based, `(1, 1)` is bottom-left (`x` east, `y` north). |
| `FfiDirection` | Enum | `North`, `East`, `South`, `West` |
| `FfiWallSide` | Enum | `North`, `East` — canonical orientation for bilateral internal walls. `(coord, East)` separates `coord` from `(coord.x + 1, coord.y)`; `(coord, North)` separates `coord` from `(coord.x, coord.y + 1)`. |
| `FfiWallEdge` | Record | `coord: FfiCoord`, `side: FfiWallSide` |
| `FfiBeeperCount` | Enum | `Finite { count: u32 }`, `Infinite` |
| `FfiCellBeepers` | Record | `coord: FfiCoord`, `count: FfiBeeperCount` |
| `FfiWorldConfig` | Record | `width: u32`, `height: u32`, `karel_pos: FfiCoord`, `karel_dir: FfiDirection`, `karel_bag: FfiBeeperCount`, `beepers: Vec<FfiCellBeepers>`, `walls: Vec<FfiWallEdge>` |
| `FfiWorldEdit` | Enum | `SetBeepers { coord, count }`, `AddWall { from, direction }`, `RemoveWall { from, direction }`, `SetKarel { pos, direction }`, `SetBag { bag }`, `ReplaceWorld { world }` |

Notes on `FfiWorldConfig`:
- Zero-beeper entries are omitted canonically in snapshots. Duplicate entries in input `beepers` follow last-wins semantics (matching `karel_core`'s `set_beepers`).
- Outer perimeter edges are implicitly blocked and cannot be listed as internal walls (`InvalidWall`).
- Returned `beepers` and `walls` vectors are deterministically sorted (`BTreeMap` / `BTreeSet` order).

### Limits, Counters & Status

| Type | Kind | Fields / Variants |
| --- | --- | --- |
| `FfiLimits` | Record | `max_internal_ops: u64`, `max_language_instructions: u64`, `max_pedagogical_steps: u64`, `max_moves: u64`, `max_turns: u64`, `max_picks: u64`, `max_puts: u64`, `max_stack_depth: u32`, `max_history_entries: u32` |
| `FfiCounters` | Record | `internal_ops: u64`, `language_instructions: u64`, `pedagogical_steps: u64`, `moves: u64`, `turns: u64`, `picks: u64`, `puts: u64` |
| `FfiActionKind` | Enum | `Moved`, `TurnedLeft`, `PickedBeeper`, `PutBeeper`, `TurnedOff` |
| `FfiRuntimeErrorKind` | Enum | `BlockedByBorder`, `BlockedByWall`, `EmptyBeeperCell`, `EmptyBeeperBag`, `BeeperOverflow`, `BagOverflow`, `InvalidCoordinate` |
| `FfiRuntimeError` | Record | `kind: FfiRuntimeErrorKind`, `position: FfiCoord`, `direction: FfiDirection`, `node_id: Option<u32>` |
| `FfiBudgetKind` | Enum | `InternalOps`, `LanguageInstructions`, `PedagogicalSteps`, `Moves`, `Turns`, `Picks`, `Puts`, `StackDepth` |
| `FfiBudgetExceeded` | Record | `kind: FfiBudgetKind`, `limit: u64`, `used: u64`, `position: FfiCoord`, `node_id: Option<u32>` |
| `FfiValidationErrorKind` | Enum | `NestingDepthExceeded`, `ConditionDepthExceeded`, `ProgramTooLarge`, `InvalidRepeatCount`, `DuplicateNodeId` |
| `FfiStopReason` | Enum | `HaltedNormally`, `RuntimeError { error: FfiRuntimeError }`, `BudgetExceeded { error: FfiBudgetExceeded }` |
| `FfiStepEvent` | Enum | `Action { kind, node_id, position, direction }`, `Branch { cond_summary, result, node_id, position, direction }`, `RepeatStep { remaining_after, node_id, position, direction }`, `Halted { reason, node_id, position, direction }` |
| `FfiVmStatus` | Enum | `Running`, `Finished { reason: FfiStopReason }` |
| `FfiSnapshot` | Record | `width: u32`, `height: u32`, `karel_pos: FfiCoord`, `karel_dir: FfiDirection`, `karel_bag: FfiBeeperCount`, `beepers: Vec<FfiCellBeepers>`, `walls: Vec<FfiWallEdge>`, `counters: FfiCounters`, `status: FfiVmStatus`, `last_event: Option<FfiStepEvent>`, `world_revision: u64`, `can_step_backward: bool`, `history_len: u32` |

`FfiStepEvent::Branch.cond_summary` formats boolean sensor expressions iteratively (e.g. `"And(FrontIsClear, Not(NextToBeeper))"`) so mobile clients do not need a recursive condition enum.

---

## 5. Error Mapping (`KarelFfiError`)

`KarelFfiError` is a structured `uniffi::Error` enum (non-flat: Kotlin sealed subclasses / Swift enum cases with associated values).

| `KarelFfiError` variant | Source |
| --- | --- |
| `InvalidChallenge` | Unknown rule, invalid route, invalid cell count or placement |
| `InvalidProgramJson { detail }` | `serde_json::Error` while decoding `program_json` |
| `InvalidWorldDimensions { width, height, max_width, max_height }` | `CoreError::InvalidWorldDimensions` |
| `InvalidCoordinate { x, y, width, height }` | `CoreError::InvalidCoordinate` |
| `InvalidWall { from_x, from_y, direction }` | `CoreError::InvalidWall` |
| `BeeperOverflow { x, y }` | `CoreError::BeeperOverflow` |
| `BagOverflow` | `CoreError::BagOverflow` |
| `Validation { kind, detail, node_id }` | `CoreError::Validation(ValidationError)` |
| `Runtime { kind, position, direction, node_id }` | `karel_core::RuntimeError` |
| `BudgetExceeded { kind, limit, used, position, node_id }` | `karel_core::BudgetExceeded` |
| `SessionFinished { stop_reason }` | `CoreError::SessionFinished` |
| `NoHistoryToStepBack` | `CoreError::NoHistoryToStepBack` |
| `InternalStatePoisoned` | Poisoned `std::sync::Mutex` guard |

> Note: During interactive stepping, `RuntimeError` and `BudgetExceeded` are delivered inside `FfiStepEvent::Halted { reason }` (and reflected in `FfiSnapshot.status`), **not** as thrown exceptions from `step_forward` or `run_to_end`. Their matching variants exist on `KarelFfiError` for complete error-surface parity with `karel-core`.

---

## 6. History Invalidation Guarantee on `edit_world`

`KarelSession::edit_world(edit)` provides strict transactional semantics:

1. **Invalid edit:** If `build_world_edit` or `Session::edit_world` fails (e.g., out-of-bounds coordinate, perimeter wall, invalid dimensions in `ReplaceWorld`), an error is returned and the session's world, counters, VM status, `last_event`, `world_revision`, and execution history remain **completely unmodified**.
2. **Valid edit:**
   - The session's starting world (`initial_world`) is updated.
   - `world_revision` is incremented monotonically (`saturating_add(1)`).
   - Execution resets to the edited starting world (`status = Running`, all counters `0`, `last_event = None`).
   - All prior execution history is **cleared** (`history_len = 0`, `can_step_backward = false`). Subsequent `step_backward()` returns `Ok(false)`.
   - Subsequent `reset()` returns to this edited starting world, preserving `world_revision`.

---

## 7. `program_json` Input Format

`program_json` uses standard `serde_json` externally-tagged serialization of `karel_core::Program`:

- Root object: `{ "body": [ <Stmt>, ... ] }`
- `Stmt` variants:
  - `Move`, `TurnLeft`, `PickBeeper`, `PutBeeper`, `TurnOff`: `{ "Move": {} }` (optional `"node_id": <u32>`)
  - `Sequence`: `{ "Sequence": { "body": [ <Stmt>, ... ] } }`
  - `If`: `{ "If": { "cond": <Cond>, "then_branch": <Stmt> } }`
  - `IfElse`: `{ "IfElse": { "cond": <Cond>, "then_branch": <Stmt>, "else_branch": <Stmt> } }`
  - `Repeat`: `{ "Repeat": { "count": <u32>, "body": <Stmt> } }`
  - `While`: `{ "While": { "cond": <Cond>, "body": <Stmt> } }`
- `Cond` variants:
  - Nullary sensors as strings: `"FrontIsClear"`, `"FrontIsBlocked"`, `"LeftIsClear"`, `"LeftIsBlocked"`, `"RightIsClear"`, `"RightIsBlocked"`, `"NextToBeeper"`, `"NotNextToBeeper"`, `"AnyBeepersInBeeperBag"`, `"NoBeepersInBeeperBag"`, `"FacingNorth"`, `"FacingEast"`, `"FacingSouth"`, `"FacingWest"`, `"NotFacingNorth"`, `"NotFacingEast"`, `"NotFacingSouth"`, `"NotFacingWest"`
  - Combinators: `{ "Not": <Cond> }`, `{ "And": [ <Cond>, <Cond> ] }`, `{ "Or": [ <Cond>, <Cond> ] }`

Example:

```json
{
  "body": [
    {
      "While": {
        "node_id": 1,
        "cond": { "And": ["FrontIsClear", { "Not": "NextToBeeper" }] },
        "body": { "Move": { "node_id": 2 } }
      }
    },
    {
      "If": {
        "cond": "NextToBeeper",
        "then_branch": { "PickBeeper": { "node_id": 3 } }
      }
    },
    { "TurnOff": {} }
  ]
}
```

---

## 8. Reproducible Binding Generation (Kotlin & Swift)

`crates/karel-ffi` ships an optional `uniffi-bindgen` binary target behind the `bindgen-cli` feature so bindings can be generated without installing global CLI tools. Never commit generated bindings or compiled native libraries.

```bash
# 1. Build the cdylib and bundled uniffi-bindgen tool
cargo build -p karel-ffi --features bindgen-cli

# 2. Generate Kotlin bindings (macOS dylib shown; use .so on Linux, .dll on Windows)
#    Add `--no-format` if `ktlint` is not installed.
#    If behind a proxy TLS CA, prefix with `CARGO_HTTP_CAINFO="$SSL_CERT_FILE"`.
cargo run -p karel-ffi --features bindgen-cli --bin uniffi-bindgen -- \
  generate \
  --library target/debug/libkarel_ffi.dylib \
  --language kotlin \
  --out-dir target/ffi-bindings/kotlin

# 3. Generate Swift bindings
cargo run -p karel-ffi --features bindgen-cli --bin uniffi-bindgen -- \
  generate \
  --library target/debug/libkarel_ffi.dylib \
  --language swift \
  --out-dir target/ffi-bindings/swift
```

Generated outputs:
- Kotlin: `target/ffi-bindings/kotlin/uniffi/karel_ffi/karel_ffi.kt`
- Swift: `target/ffi-bindings/swift/karel_ffi.swift`, `karel_ffiFFI.h`, `karel_ffiFFI.modulemap`

For production mobile builds, add the target triple (`--target aarch64-apple-ios`, `--target aarch64-linux-android`, etc.) and build with `--release` (without `--features bindgen-cli`).


## Classroom route adapter

`route_replay(rule, cells, large)` returns a bounded `FaroReplay` containing the grid dimensions, path, ordered frames, first defect, minimality and inconclusive flag. `large` selects the 7 × 7 map with 25 route cells. Setting it to false selects the classic 4 × 3 map with nine route cells. `faro_replay(rule, cells)` is the classic shortcut.

The rule IDs are `if_pick_one`, `while_pick_all` and `clear_all_except_last`. Omit the optional cells to use the base map. Otherwise pass one count per path coordinate, in order. Each count must be 0, 1 or 2 and at least one cell must be nonempty. Each frame includes coordinates, orientation, remaining counts, bag and a short Spanish action label. The apps advance and rewind by indexing this immutable replay. The generic session remains available for arbitrary programs.

## Incremental competition debugging

A single synchronized client of `KarelDebugger` can use `advance_update(limit)` and
`rewind_update()` for playback. Start with the original world and an empty call
stack. Serialize calls and apply every returned `DebugUpdate` in order.

- Replace the robot position, direction, bag, line and status. Use `steps` to
  distinguish a stop from a successful step and `paused` to detect breakpoints.
- Apply the final count of each listed cell. A finite zero clears the cell.
  Keep infinity as a distinct value. Unlisted cells and walls stay unchanged.
- Store calls from root to tip. Keep the first `retained_frames` and append
  `frames` in order. The diagnostic `stack_json` lists the tip first.
- After a reset or a world replacement, rebuild the local state. Mixing movement
  through another API or discarding an update invalidates the local copy.
  Reading `report_json` or `stack_json` for comparison does not move the debugger.

The [integration tests](../crates/karel-ffi/tests/source.rs) compare incremental
playback with complete reports. [Host measurements](transferencias.md) cover Swift.

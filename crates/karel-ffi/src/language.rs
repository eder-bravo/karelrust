//! Versioned source/structured-program API. No compiler or JS runtime on the client.
use crate::{FfiCoord, FfiWorldConfig, convert::build_bounded_world};
use karel_core::language::legacy;
use karel_core::language::{Budget, CheckedModule, Debugger, Dialect, Module, parse, xml};
use std::sync::{Arc, Mutex, MutexGuard};
#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum SourceFormat {
    Pascal,
    Java,
    ModuleJson,
}
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum SourceError {
    #[error("{detail}")]
    Invalid { detail: String },
    #[error("unavailable debugger")]
    Poisoned,
}
fn invalid(e: impl std::fmt::Display) -> SourceError {
    SourceError::Invalid {
        detail: e.to_string(),
    }
}
fn decode(source: &str, format: SourceFormat) -> Result<Module, SourceError> {
    match format {
        SourceFormat::ModuleJson => Module::from_json(source).map_err(invalid),
        SourceFormat::Pascal => parse(source, Dialect::Pascal).map_err(invalid),
        SourceFormat::Java => parse(source, Dialect::Java).map_err(invalid),
    }
}
#[derive(uniffi::Object)]
pub struct KarelCode {
    checked: CheckedModule,
}
#[uniffi::export]
impl KarelCode {
    #[uniffi::constructor]
    pub fn new(source: String, format: SourceFormat) -> Result<Arc<Self>, SourceError> {
        let module = decode(&source, format)?;
        let checked = CheckedModule::new(module).map_err(invalid)?;
        Ok(Arc::new(Self { checked }))
    }
    pub fn render(&self, format: SourceFormat) -> Result<String, SourceError> {
        match format {
            SourceFormat::ModuleJson => {
                serde_json::to_string(self.checked.module()).map_err(invalid)
            }
            SourceFormat::Pascal => self.checked.try_render(Dialect::Pascal).map_err(invalid),
            SourceFormat::Java => self.checked.try_render(Dialect::Java).map_err(invalid),
        }
    }
    pub fn matches_legacy(&self, file: LegacyDocument) -> Result<bool, SourceError> {
        let rules: legacy::Rules = serde_json::from_str(&file.rules_json).map_err(invalid)?;
        rules
            .matches(self.checked.code(), source_world(file.world)?)
            .map_err(invalid)
    }
    pub fn matches_xml(&self, input: String, expected: String) -> Result<bool, SourceError> {
        let case = xml::input_strict(&input).map_err(invalid)?;
        let report = self.checked.code().run(case.world.clone(), case.budget);
        case.matches(&report, &expected).map_err(invalid)
    }
    pub fn run_xml(&self, input: String) -> Result<String, SourceError> {
        let case = xml::input(&input).map_err(invalid)?;
        let report = self.checked.code().run(case.world.clone(), case.budget);
        case.output(&report).map_err(invalid)
    }
    pub fn run_world(
        &self,
        world: FfiWorldConfig,
        budget_json: Option<String>,
    ) -> Result<String, SourceError> {
        let budget = budget_json
            .map(|v| serde_json::from_str::<Budget>(&v))
            .transpose()
            .map_err(invalid)?
            .unwrap_or_default();
        let report = self.checked.code().run(source_world(world)?, budget);
        serde_json::to_string(&report).map_err(invalid)
    }
    pub fn debug_xml(
        &self,
        input: String,
        history: u32,
    ) -> Result<Arc<KarelDebugger>, SourceError> {
        let case = xml::input(&input).map_err(invalid)?;
        Ok(Arc::new(KarelDebugger(Mutex::new(
            self.checked
                .code()
                .session(case.world, case.budget, history as usize),
        ))))
    }
    pub fn debug_world(
        &self,
        world: FfiWorldConfig,
        budget_json: Option<String>,
        history: u32,
    ) -> Result<Arc<KarelDebugger>, SourceError> {
        let budget = budget_json
            .map(|v| serde_json::from_str::<Budget>(&v))
            .transpose()
            .map_err(invalid)?
            .unwrap_or_default();
        Ok(Arc::new(KarelDebugger(Mutex::new(
            self.checked
                .code()
                .session(source_world(world)?, budget, history as usize),
        ))))
    }
}
/// Incremental update for one synchronized client. Start from the original
/// world and empty stack. Keep the first retained_frames calls (root first)
/// and append frames. A zero count erases a pile. Reset the client's state
/// on reset/replace_world. Do not mix with movement via the legacy API.
#[derive(Debug, uniffi::Record)]
pub struct DebugUpdate {
    pub steps: u32,
    pub position: FfiCoord,
    pub direction: crate::FfiDirection,
    pub bag: crate::FfiBeeperCount,
    pub cells: Vec<crate::FfiCellBeepers>,
    pub retained_frames: u32,
    pub frames: Vec<DebugCall>,
    pub line: u32,
    pub finished: bool,
    pub fault: Option<String>,
    pub can_back: bool,
    pub paused: bool,
}

#[derive(Debug, uniffi::Record)]
pub struct DebugCall {
    pub name: String,
    pub params: Vec<String>,
    pub values: Vec<i32>,
    pub line: u32,
}

struct Changes {
    retained: usize,
    transfers: (u64, u64),
    cells: std::collections::BTreeMap<karel_core::Coord, karel_core::BeeperCount>,
}
impl Changes {
    fn new(d: &Debugger) -> Self {
        let c = &d.report().counters;
        Self {
            retained: d.stack_depth(),
            transfers: (c.picks, c.puts),
            cells: Default::default(),
        }
    }

    fn observe(&mut self, d: &Debugger) {
        self.retained = self.retained.min(d.stack_depth());
        let r = d.report();
        let transfers = (r.counters.picks, r.counters.puts);
        // Pick and put each occupy their own visible statement. They never
        // move Karel. Comparing counters also catches reverse and failed limits.
        if self.transfers != transfers {
            self.cells
                .insert(r.world.karel_pos(), r.world.beepers_at_karel());
            self.transfers = transfers;
        }
    }

    fn finish(self, d: &Debugger, steps: u32) -> DebugUpdate {
        use karel_core::language::{Fault, Status};
        let r = d.report();
        let fault = match r.status {
            Status::Failed(Fault::Action(reason)) => Some(format!("{reason:?}")),
            Status::Failed(reason) => Some(format!("{reason:?}")),
            _ => None,
        };
        let mut frames: Vec<_> = d
            .stack()
            .rev()
            .take(d.stack_depth() - self.retained)
            .map(|call| DebugCall {
                name: call.name.into(),
                params: call.params.to_vec(),
                values: call.values.to_vec(),
                line: call.line,
            })
            .collect();
        frames.reverse();
        DebugUpdate {
            steps,
            position: r.world.karel_pos().into(),
            direction: r.world.karel_dir().into(),
            bag: r.world.karel_bag().into(),
            cells: self
                .cells
                .into_iter()
                .map(|(coord, count)| crate::FfiCellBeepers {
                    coord: coord.into(),
                    count: count.into(),
                })
                .collect(),
            retained_frames: self.retained as u32,
            frames,
            line: r.line,
            finished: r.status != Status::Running,
            fault,
            can_back: d.can_step_backward(),
            paused: d.paused_at_breakpoint(),
        }
    }
}

#[derive(uniffi::Object)]
pub struct KarelDebugger(Mutex<Debugger>);
impl KarelDebugger {
    fn lock(&self) -> Result<MutexGuard<'_, Debugger>, SourceError> {
        self.0.lock().map_err(|_| SourceError::Poisoned)
    }
}
#[uniffi::export]
impl KarelDebugger {
    pub fn history_bytes(&self) -> Result<u64, SourceError> {
        Ok(self.lock()?.history_bytes() as u64)
    }
    pub fn history_byte_limit(&self) -> Result<u64, SourceError> {
        Ok(self.lock()?.history_byte_limit() as u64)
    }
    pub fn set_history_byte_limit(&self, bytes: u32) -> Result<(), SourceError> {
        self.lock()?.set_history_byte_limit(bytes as usize);
        Ok(())
    }

    /// Advance up to limit steps, honoring the same breakpoints as run_steps.
    pub fn advance_update(&self, limit: u32) -> Result<DebugUpdate, SourceError> {
        let mut d = self.lock()?;
        let mut changes = Changes::new(&d);
        let steps = d.run_steps_observed(limit, |d| changes.observe(d));
        Ok(changes.finish(&d, steps))
    }
    /// Undo one visible step, or return the unchanged state with zero steps.
    pub fn rewind_update(&self) -> Result<DebugUpdate, SourceError> {
        let mut d = self.lock()?;
        let mut changes = Changes::new(&d);
        let steps = u32::from(d.step_backward());
        changes.observe(&d);
        Ok(changes.finish(&d, steps))
    }
    pub fn step_forward(&self) -> Result<bool, SourceError> {
        Ok(self.lock()?.step_forward())
    }
    pub fn step_backward(&self) -> Result<bool, SourceError> {
        Ok(self.lock()?.step_backward())
    }
    pub fn step_over(&self) -> Result<(), SourceError> {
        self.lock()?.step_over();
        Ok(())
    }
    pub fn step_out(&self) -> Result<(), SourceError> {
        self.lock()?.step_out();
        Ok(())
    }
    pub fn run_steps(&self, limit: u32) -> Result<u32, SourceError> {
        Ok(self.lock()?.run_steps(limit))
    }
    pub fn paused_at_breakpoint(&self) -> Result<bool, SourceError> {
        Ok(self.lock()?.paused_at_breakpoint())
    }
    pub fn can_step_backward(&self) -> Result<bool, SourceError> {
        Ok(self.lock()?.can_step_backward())
    }
    pub fn replace_world(&self, world: FfiWorldConfig) -> Result<(), SourceError> {
        let world = source_world(world)?;
        self.lock()?.replace_world(world);
        Ok(())
    }
    pub fn resume(&self) -> Result<(), SourceError> {
        self.lock()?.resume();
        Ok(())
    }
    pub fn reset(&self) -> Result<(), SourceError> {
        self.lock()?.reset();
        Ok(())
    }
    pub fn set_breakpoints(&self, lines: Vec<u32>) -> Result<(), SourceError> {
        *self.lock()?.breakpoints() = lines.into_iter().collect();
        Ok(())
    }
    pub fn next_line(&self) -> Result<Option<u32>, SourceError> {
        Ok(self.lock()?.line())
    }
    pub fn report_json(&self) -> Result<String, SourceError> {
        serde_json::to_string(self.lock()?.report()).map_err(invalid)
    }
    pub fn stack_json(&self, max_frames: u32) -> Result<String, SourceError> {
        let d = self.lock()?;
        let frames: Vec<_> = d.stack().rev().take(max_frames as usize).collect();
        serde_json::to_string(&frames).map_err(invalid)
    }
}

fn source_world(config: FfiWorldConfig) -> Result<karel_core::World, SourceError> {
    let max = karel_core::language::MAX as u32;
    let invalid_count =
        |n: crate::FfiBeeperCount| matches!(n,crate::FfiBeeperCount::Finite{count} if count>max);
    if invalid_count(config.karel_bag) || config.beepers.iter().any(|c| invalid_count(c.count)) {
        return Err(invalid("finite beeper count exceeds language maximum"));
    }
    build_bounded_world(config, xml::WORLD_BOUNDS).map_err(invalid)
}

/// An editable OMI document. Source text is saved separately.
#[derive(Clone, Debug, uniffi::Record)]
pub struct KarelWorldFile {
    pub world: FfiWorldConfig,
    pub world_name: String,
    pub program_name: String,
    pub version: String,
    pub budget_json: String,
    pub dumps: Vec<String>,
    pub cells: Vec<FfiCoord>,
}
impl TryFrom<xml::Case> for KarelWorldFile {
    type Error = SourceError;
    fn try_from(case: xml::Case) -> Result<Self, SourceError> {
        Ok(Self {
            world: (&case.world).into(),
            world_name: case.world_name,
            program_name: case.program_name,
            version: case.version,
            budget_json: serde_json::to_string(&case.budget).map_err(invalid)?,
            dumps: case.dumps.into_iter().collect(),
            cells: case.cells.into_iter().map(Into::into).collect(),
        })
    }
}

#[uniffi::export]
pub fn open_world_xml(input: String) -> Result<KarelWorldFile, SourceError> {
    xml::input_strict(&input).map_err(invalid)?.try_into()
}
#[uniffi::export]
pub fn import_world_mdo(mdo: Vec<u8>, kec: Option<Vec<u8>>) -> Result<KarelWorldFile, SourceError> {
    karel_core::language::legacy::import(&mdo, kec.as_deref())
        .map_err(invalid)?
        .try_into()
}
#[uniffi::export]
pub fn save_world_xml(file: KarelWorldFile) -> Result<String, SourceError> {
    let case = xml::Case {
        world: source_world(file.world)?,
        world_name: file.world_name,
        program_name: file.program_name,
        version: file.version,
        budget: serde_json::from_str(&file.budget_json).map_err(invalid)?,
        dumps: file.dumps.into_iter().collect(),
        cells: file.cells.into_iter().map(Into::into).collect(),
    };
    let text = case.to_xml();
    if xml::input_strict(&text).map_err(invalid)? != case {
        return Err(invalid(
            "XML cannot preserve these settings, check local budgets and selectors",
        ));
    }
    Ok(text)
}

/// A native world plus the KEC rules, including targets missing from XML input.
#[derive(Clone, Debug, uniffi::Record)]
pub struct LegacyDocument {
    pub world: FfiWorldConfig,
    pub rules_json: String,
}
#[derive(Clone, Debug, uniffi::Record)]
pub struct LegacyFiles {
    pub mdo: Vec<u8>,
    pub kec: Vec<u8>,
}
#[uniffi::export]
pub fn open_legacy(mdo: Vec<u8>, kec: Option<Vec<u8>>) -> Result<LegacyDocument, SourceError> {
    let world = legacy::read_world(&mdo).map_err(invalid)?;
    let rules = kec
        .map(|v| legacy::Rules::decode(&world, &v))
        .transpose()
        .map_err(invalid)?
        .unwrap_or_default();
    Ok(LegacyDocument {
        world: (&world).into(),
        rules_json: serde_json::to_string(&rules).map_err(invalid)?,
    })
}
#[uniffi::export]
pub fn save_legacy(file: LegacyDocument) -> Result<LegacyFiles, SourceError> {
    let w = source_world(file.world)?;
    let rules: legacy::Rules = serde_json::from_str(&file.rules_json).map_err(invalid)?;
    Ok(LegacyFiles {
        mdo: legacy::write_world(&w).map_err(invalid)?,
        kec: rules.encode(&w).map_err(invalid)?,
    })
}
